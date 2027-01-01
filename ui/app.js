const {
  invoke,
  listen,
  Support,
  Reading,
  EditState,
  RequestState,
  PlatformCapabilities,
  createRequestCoordinator,
  createRouteCoordinator,
  resolveRouteMeta,
  diffDpiStages,
} = window.DeviceHubCore;

const CONTROL_CENTER_ENABLED =
  typeof window.__DEVICEHUB_CONTROL_CENTER__ === "boolean"
    ? window.__DEVICEHUB_CONTROL_CENTER__
    : true;

const reqCoord = createRequestCoordinator();
const routeCoord = createRouteCoordinator("overview");

async function safeInvoke(cmd, args = undefined, fallback = null) {
  try {
    return await invoke(cmd, args);
  } catch (_) {
    return fallback;
  }
}

function syncShellMode() {
  const isCc = Boolean(CONTROL_CENTER_ENABLED);
  document.body.dataset.shell = isCc ? "control-center" : "legacy";
  const topbar = document.querySelector(".topbar");
  const sidebar = document.getElementById("ccSidebar");
  if (topbar) {
    topbar.setAttribute("aria-hidden", isCc ? "true" : "false");
    topbar.inert = isCc;
  }
  if (sidebar) {
    sidebar.setAttribute("aria-hidden", isCc ? "false" : "true");
    sidebar.inert = !isCc;
  }
}

// Minimal embedded English fallback used only if fetching ./i18n/<lang>.json fails
const FALLBACK_I18N = {
  app_title: "DeviceHUB — RGB & Peripheral Control",
  refresh_btn: "↻ Refresh",
  preferred_headset_auto: "Auto",
  hotkey_active: "Active",
  hotkey_conflict: "Busy / Conflict",
  mouse_from_cache: "Cached",
  dpi_stage_active: "Active stage",
  dpi_stage_active_aria: "Set DPI stage {stage} as active",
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
  const loadedDict = await loadTranslations(normalized);
  if (activeLang !== normalized) return;
  activeDict = loadedDict;
  applyStaticTranslations();

  if (rerenderDynamic) {
    updateAccentUI();
    renderTufApplyBar();
    renderPresets();
    renderHotkeyStatus(state.hotkeyStatus);
    syncSettingsUpdateBadge();
    syncPresenceUI(state.presence);
    if (state.systemModel) renderSystemModel(state.systemModel);
    if (state.winMouse && !state.winMouseDirty) renderWindowsMouseUI(state.winMouse);
    if (state.mouse) renderMouseUI(state.mouse, { preserveDirtyDraft: true });
    if (state.mouseButtons.length) renderMouseButtons(state.mouseButtons, { preserveDirty: true });
    if (state.mouseBattery) renderMouseBattery(state.mouseBattery);
    if (state.headsetBattery) renderHeadsetBattery(state.headsetBattery);
    if (state.bloodyStatus) renderBloodyUI(state.bloodyStatus, { preserveDirty: true });
    renderNativeMouseUI();
    if (state.motospeedStatus) renderMotospeedUI(state.motospeedStatus);
    updateMotospeedLabels();
    if (state.peripheralsLoaded) renderConnectedPeripherals(state.peripherals);
    if (state.nativeRgbLoaded) {
      renderNativeRgbDevices(state.nativeRgbDevices);
    } else {
      updateNativeRgbCountBadge(0);
    }
    if (Array.isArray(state.audioDevices) && state.audioDevices.length) {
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
    updateInputTesterCaptureUI();
    updateKbTesterCounters();
    renderGameModeUI();
    renderGameProfilesList();
    renderActiveGameProfileBanner();
    populateGameRuleAudioOutputs();
    updateGameRuleEditorButtons();
    updateDuplicateRuleWarning();
    updateSidebarHotkeysUI();
    renderOverview();
    renderUnifiedDevicesInventory();
    renderSectionHeader();
    refreshSyncDialogTextIfOpen();
    refreshImportPreviewIfOpen();
  }
  applyPlatformUI();
}

function applyPlatformUI() {
  const platform = state.platform || "unknown";
  document.body.dataset.platform = platform;
  const caps = PlatformCapabilities(platform, {
    tufConnected: Boolean(state.presence?.tuf_connected),
  });
  state.capabilities = caps;

  const isMac = platform === "macos";
  const isLinux = platform === "linux";
  const isNonWin = isMac || isLinux || platform === "unknown";

  const toggleHidden = (id, hide) => {
    const el = $(id);
    if (el) el.classList.toggle("hidden", Boolean(hide));
  };

  toggleHidden("powerStatesCard", caps.tufPowerStates.kind !== "writable");
  renderAsusChargeLimitUI();

  toggleHidden("prefTaskbarStripRow", isNonWin);
  toggleHidden("prefTaskbarStripBgRow", isNonWin);
  toggleHidden("prefTaskbarStripBtRow", isNonWin);
  toggleHidden("prefTaskbarStripLaptopRow", isNonWin);
  toggleHidden("prefTaskbarStripMicMuteRow", isNonWin);
  toggleHidden("telemetryOverlaySection", isNonWin);
  toggleHidden("prefShowWidgetRow", caps.trayBatteryWidget.kind !== "writable");
  toggleHidden("stickyKeysRow", caps.stickyKeys.kind !== "writable");

  toggleHidden("btnCycleAudioOutput", caps.audioOutputSwitch.kind !== "writable");
  toggleHidden("appAudioMixerCard", caps.perAppMixer.kind !== "writable");
  toggleHidden("audioAppsMacosNote", !isMac);
  toggleHidden("gamesMacosUnsupportedNote", !isMac);
  toggleHidden("btnGpLinkMonitors", caps.monitorsDdc.kind !== "writable");
  if (Array.isArray(state.audioDevices) && state.audioDevices.length) {
    renderAudioDevices(state.audioDevices);
  }

  toggleHidden("gpEmulationCard", caps.gamepadEmulation.kind !== "writable");
  toggleHidden("gpEmulationGroup", caps.gamepadEmulation.kind !== "writable");
  renderGamepadEmulationUI();

  const canWinPointer = caps.pointerSettings.kind === "writable";
  toggleHidden("btnOpenWinPointerFromMouse", !canWinPointer);
  toggleHidden("btnOpenWinPointerFromBloody", !canWinPointer);
  toggleHidden("btnOpenWinPointerFromNativeMouse", !canWinPointer);
  if (CONTROL_CENTER_ENABLED) {
    toggleHidden("cardWinMouse", !canWinPointer);
  }

  const ovAudioGroup = $("ovAudioOutputGroup");
  if (ovAudioGroup) {
    ovAudioGroup.classList.toggle("hidden", caps.audioOutputSwitch.kind !== "writable");
  }
}

function applyTheme(theme) {
  document.body.dataset.theme = theme || "fusion";
}

const state = {
  platform: "unknown",
  capabilities: PlatformCapabilities("unknown"),
  overviewInitialLoading: true,
  overviewErrors: { overview: null, peripherals: null, audio: null },
  devicesFilter: "all",
  devicesSearch: "",
  syncDialogContext: null,
  tufEdit: EditState.clean({
    color: { r: 255, g: 100, b: 0 },
    color2: { r: 0, g: 229, b: 255 },
    effect: "static",
    speed: "normal",
    brightness: 100,
  }),
  tufLastApplyFeedback: null,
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
  winMouseDirty: false,
  mouse: null,
  mouseConfirmed: null,
  mouseLoadedOnce: false,
  mouseButtons: [],
  mouseButtonsConfirmed: [],
  mousePollingDraft: null,
  mouseDpiDirty: false,
  mouseLightDirty: false,
  mouseButtonsDirty: false,
  mouseLastModel: null,
  mouseBattery: null,
  headsetBattery: null,
  bloodyStatus: null,
  bloodyDraft: {
    stages: [800, 1200, 1600, 2400, 3200],
    activeStage: 0,
    pollingHz: null,
    dpiDirty: false,
    pollingDirty: false,
    initialized: false,
  },
  configurableMice: [],
  selectedNativeMouseId: null,
  nativeMouseDraft: null,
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
  inputTesterCapturing: false,
  inputTesterEnabled: false,
  inputTesterLast: null,
  gameMode: { power_plan: "balanced", sticky_keys_hotkey: false, filter_keys_hotkey: false },
  gameProfiles: [],
  editingGameRuleId: null,
  runningApps: [],
  activeGameProfile: { active: false, rule_id: null, rule_name: null, exe_name: null },
  config: null,
  pendingImportConfig: null,
  isApplyingImportedConfig: false,
  updateAvailable: false,
  latestVersion: "",
  latestReleaseUrl: "https://github.com/FafuckTuf/DeviceHUB/releases",
  latestDownloadUrl: null,
  openrgb: { host: "127.0.0.1", port: 6742, connected: false, devices: [], stale: false, lastScannedHostPort: "" },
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

function showAlert(msg) {
  const el = $("alertBanner");
  if (!el) return;
  el.textContent = msg;
  el.classList.remove("hidden");
  clearTimeout(showAlert._t);
  showAlert._t = setTimeout(() => el.classList.add("hidden"), 4800);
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

function cloneRgb(c) {
  return {
    r: Math.max(0, Math.min(255, Number(c?.r ?? 255) || 0)),
    g: Math.max(0, Math.min(255, Number(c?.g ?? 100) || 0)),
    b: Math.max(0, Math.min(255, Number(c?.b ?? 0) || 0)),
  };
}

function rgbEqual(a, b) {
  return Boolean(a && b && a.r === b.r && a.g === b.g && a.b === b.b);
}

function createTufSnapshot(kb) {
  return {
    color: cloneRgb(kb?.color),
    color2: cloneRgb(kb?.color2 || kb?.color),
    effect: String(kb?.effect || "static"),
    speed: String(kb?.speed || "normal"),
    brightness: Math.max(0, Math.min(100, Number(kb?.brightness ?? 100))),
  };
}

function computeTufDirtyFields(base, draft) {
  const fields = [];
  if (!rgbEqual(base.color, draft.color) || !rgbEqual(base.color2, draft.color2)) {
    fields.push("color");
  }
  if (base.effect !== draft.effect) fields.push("effect");
  if (base.speed !== draft.speed) fields.push("speed");
  if (base.brightness !== draft.brightness) fields.push("brightness");
  return fields;
}

function getTufStudioKb() {
  if (
    CONTROL_CENTER_ENABLED &&
    (state.tufEdit.kind === "dirty" || state.tufEdit.kind === "conflict") &&
    state.tufEdit.draft
  ) {
    return state.tufEdit.draft;
  }
  return state.kb;
}

function isTufDraftDirty() {
  return (
    CONTROL_CENTER_ENABLED &&
    (state.tufEdit.kind === "dirty" || state.tufEdit.kind === "conflict")
  );
}

function renderTufApplyBar() {
  const bar = $("tufApplyBar");
  if (!bar) return;
  const conflictBanner = $("tufConflictBanner");
  const conflictText = $("tufConflictText");
  const statusEl = $("tufApplyStatus");
  const resetBtn = $("btnTufResetDraft");
  const applyBtn = $("btnTufApplyDraft");

  const isConflict = state.tufEdit.kind === "conflict";
  const isDirty = state.tufEdit.kind === "dirty" || isConflict;
  const isPending = reqCoord.isPending("tuf") || reqCoord.isPending("rgb-global");
  const tufOn = Boolean(state.presence?.tuf_connected);

  if (conflictBanner && conflictText) {
    conflictBanner.classList.toggle("hidden", !isConflict);
    if (isConflict) {
      conflictText.textContent = t("tuf_conflict_brightness", {
        current: state.tufEdit.current?.brightness ?? state.kb.brightness,
        draft: state.tufEdit.draft?.brightness ?? state.kb.brightness,
      });
    }
  }

  if (statusEl) {
    statusEl.classList.remove("is-error", "is-ok");
    if (state.tufLastApplyFeedback?.kind === "error") {
      statusEl.textContent = state.tufLastApplyFeedback.text;
      statusEl.classList.add("is-error");
    } else if (isDirty) {
      const labelMap = {
        color: t("tuf_field_color"),
        effect: t("tuf_field_effect"),
        speed: t("tuf_field_speed"),
        brightness: t("tuf_field_brightness"),
      };
      const names = (state.tufEdit.dirtyFields || []).map((k) => labelMap[k] || k);
      const summary = names.length
        ? t("tuf_unsaved_fields", { fields: names.join(", ") })
        : t("tuf_no_pending");
      statusEl.textContent = tufOn ? summary : `${summary} · ${t("tuf_status_disconnected")}`;
    } else if (state.tufLastApplyFeedback) {
      statusEl.textContent = state.tufLastApplyFeedback.text;
      if (state.tufLastApplyFeedback.kind === "ok") statusEl.classList.add("is-ok");
    } else {
      statusEl.textContent = t("tuf_no_pending");
    }
  }

  if (resetBtn) resetBtn.disabled = !isDirty || isPending;
  if (applyBtn) {
    applyBtn.disabled = !isDirty || isPending || !tufOn;
    if (!reqCoord.isPending("tuf")) {
      applyBtn.textContent = t("tuf_apply_btn");
    }
  }
}

function syncTufEditFromConfirmed() {
  state.tufEdit = EditState.clean(createTufSnapshot(state.kb));
  state.tufLastApplyFeedback = null;
  renderTufApplyBar();
}

function updateTufDraft(mutator) {
  const base = state.tufEdit.base || createTufSnapshot(state.kb);
  const draft = createTufSnapshot(
    state.tufEdit.kind === "dirty" || state.tufEdit.kind === "conflict"
      ? state.tufEdit.draft
      : base
  );
  mutator(draft);
  const dirtyFields = computeTufDirtyFields(base, draft);
  state.tufLastApplyFeedback = null;

  if (dirtyFields.length === 0) {
    if (state.tufEdit.kind === "conflict") {
      state.tufEdit = EditState.clean(createTufSnapshot(state.kb));
    } else {
      state.tufEdit = EditState.clean(base);
    }
  } else if (state.tufEdit.kind === "conflict") {
    state.tufEdit = EditState.conflict(base, draft, state.tufEdit.current, dirtyFields);
  } else {
    state.tufEdit = EditState.dirty(base, draft, dirtyFields);
  }

  const activeKb = getTufStudioKb();
  setActiveInGroup("kbEffectGroup", activeKb.brightness === 0 ? "off" : activeKb.effect);
  setActiveInGroup("kbSpeedGroup", activeKb.speed);
  updateAccentUI();
  renderTufApplyBar();
}

function resetTufDraft() {
  state.tufEdit = EditState.clean(createTufSnapshot(state.kb));
  state.tufLastApplyFeedback = null;
  setActiveInGroup("kbEffectGroup", state.kb.brightness === 0 ? "off" : state.kb.effect);
  setActiveInGroup("kbSpeedGroup", state.kb.speed);
  updateAccentUI();
  renderTufApplyBar();
}

function activeColor() {
  const kb = getTufStudioKb();
  return state.activeSlot === 2 ? kb.color2 : kb.color;
}

function setActiveColor(rgb) {
  const next = cloneRgb(rgb);
  if (CONTROL_CENTER_ENABLED) {
    updateTufDraft((d) => {
      if (state.activeSlot === 2) d.color2 = next;
      else d.color = next;
    });
    return;
  }
  if (state.activeSlot === 2) state.kb.color2 = next;
  else state.kb.color = next;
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
  if (CONTROL_CENTER_ENABLED) {
    return;
  }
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
function resolveKbEffectContextKey(effect, isOff) {
  const eff = isOff ? "off" : String(effect || "static");
  if (eff === "strobe") return "kb_ctx_strobe";
  if (eff === "audio-reactive") return "kb_ctx_audio";
  if (eff === "screen-sync") return "kb_ctx_screen";
  if (eff === "battery-level") return "kb_ctx_battery";
  if (eff === "dual-fade" || eff === "dual-pulse") return "kb_ctx_dual";
  return "kb_ctx_hardware";
}

function updateAccentUI() {
  const kb = getTufStudioKb();
  const c1 = rgbToHex(kb.color);
  const c2 = rgbToHex(kb.color2);
  const cur = activeColor();
  const curHex = rgbToHex(cur);

  $("swatch1").style.background = c1;
  $("swatch2").style.background = c2;
  $("inR").value = cur.r;
  $("inG").value = cur.g;
  $("inB").value = cur.b;
  if (document.activeElement !== $("kbHexInput")) {
    $("kbHexInput").value = curHex;
  }
  updateWheelCursor(cur);

  const isDual =
    kb.effect === "dual-fade" ||
    kb.effect === "dual-pulse" ||
    kb.effect === "audio-reactive";
  const pct = Math.max(0, Math.min(100, Number(kb.brightness) || 0));
  const off = pct === 0;
  const norm = pct / 100;

  function resolveLedStopColor(isZero, dual, hex1, hex2) {
    if (isZero) return "#222";
    return dual ? hex2 : hex1;
  }

  $("gradStop1").setAttribute("stop-color", off ? "#222" : c1);
  $("gradStop2").setAttribute("stop-color", resolveLedStopColor(off, isDual, c1, c2));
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
  const mbC2 = resolveLedStopColor(off, isDual, c1, c2);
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
    : `${kb.effect.toUpperCase()} · ${kb.speed.toUpperCase()} · ${pct}%`;

  const ctxNote = $("kbEffectContextNote");
  if (ctxNote) {
    ctxNote.textContent = t(resolveKbEffectContextKey(kb.effect, off));
  }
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

  if (nextSub !== "tester") {
    stopInputTesterCapture({ silentSync: true });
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
  if (!panel) return;
  if (!btn && target !== "overview" && target !== "native-mouse") return;

  if (target !== "settings") {
    state.lastNonSettingsTab = target;
    if (state.recordingHotkeyAction) {
      state.recordingHotkeyAction = null;
      renderHotkeyStatus(state.hotkeyStatus);
    }
  }
  if (target !== "hub") {
    stopInputTesterCapture({ silentSync: true });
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

  if (options.focusTab && btn) {
    btn.focus();
  }

  if (CONTROL_CENTER_ENABLED && !options.fromRouter) {
    const derivedRoute =
      target === "overview"
        ? routeCoord.getSnapshot().compactMode
          ? "overview/compact"
          : "overview"
        : target === "hub"
          ? requestedHubSub === "devices"
            ? "devices"
            : requestedHubSub === "monitors"
              ? "devices/monitors"
              : requestedHubSub === "tester"
                ? "lab/mouse"
                : requestedHubSub === "games"
                  ? "profiles"
                  : requestedHubSub === "openrgb"
                    ? "rgb/openrgb"
                    : requestedHubSub === "gamepad"
                      ? "lab/gamepad"
                      : "devices"
          : target === "keyboard"
            ? "rgb/tuf"
            : target === "motospeed"
              ? "rgb/motospeed"
              : target === "mouse"
                ? "devices/mouse"
                : target === "bloody"
                  ? "devices/bloody"
                  : target === "native-mouse"
                    ? "devices/native-mouse"
                    : target === "audio"
                    ? "audio/outputs"
                    : target === "settings"
                      ? "settings/general"
                      : "overview";
    routeCoord.navigate(derivedRoute, { pushHistory: false });
    syncControlCenterNavChrome();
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
    if (!state.winMouseLoadedOnce && state.capabilities?.pointerSettings?.kind === "writable") {
      tasks.push(loadWindowsMouseSettings());
    }
    if (state.presence.mouse_connected && !state.mouseLoadedOnce) {
      tasks.push(loadAttackSharkStatus(false));
    }
    if (tasks.length) Promise.allSettled(tasks);
  } else if (target === "bloody") {
    const tasks = [loadBloodyStatus({ preserveDirty: true })];
    if (!state.winMouseLoadedOnce && state.capabilities?.pointerSettings?.kind === "writable") {
      tasks.push(loadWindowsMouseSettings());
    }
    Promise.allSettled(tasks);
  } else if (target === "native-mouse") {
    loadConfigurableMice({ silent: true });
  } else if (target === "audio") {
    const audioTasks = [
      loadAudioDevices(),
      refreshMicMuteStatus(),
      refreshHeadsetBatterySilent(),
    ];
    if (state.capabilities?.perAppMixer?.kind === "writable") {
      audioTasks.push(loadAppAudioSessions());
    }
    Promise.allSettled(audioTasks);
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

// Layered Escape handling: hotkey recording -> modal dialog -> nav drawer -> settings -> back
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape") return;
  const confirmDlg = $("modalConfirmAction");
  if (confirmDlg && confirmDlg.open) {
    e.preventDefault();
    closeConfirmActionDialog();
    return;
  }
  const importDlg = $("modalImportPreview");
  if (importDlg && importDlg.open) {
    e.preventDefault();
    closeImportPreviewDialog();
    return;
  }
  if (state.inputTesterCapturing && !state.recordingHotkeyAction) {
    e.preventDefault();
    stopInputTesterCapture();
    return;
  }
  if (CONTROL_CENTER_ENABLED) {
    const draftDlg = $("modalDraftGuard");
    if (draftDlg && draftDlg.open) {
      e.preventDefault();
      closeDraftGuardDialog();
      return;
    }
    const dialog = $("modalSyncAll");
    const layerRes = routeCoord.handleEscape({
      recordingHotkey: Boolean(state.recordingHotkeyAction),
    });
    if (layerRes.layer === "hotkey") {
      e.preventDefault();
      e.stopPropagation();
      state.recordingHotkeyAction = null;
      renderHotkeyStatus(state.hotkeyStatus);
      return;
    }
    if (layerRes.layer === "dialog" || (dialog && dialog.open)) {
      e.preventDefault();
      closeSyncDialog();
      return;
    }
    if (layerRes.layer === "drawer") {
      e.preventDefault();
      closeNavDrawer({ restoreFocus: true });
      return;
    }
    if (layerRes.layer === "settings") {
      e.preventDefault();
      performCcBackNavigation();
      return;
    }
    return;
  }
  if (state.recordingHotkeyAction) {
    e.preventDefault();
    e.stopPropagation();
    state.recordingHotkeyAction = null;
    renderHotkeyStatus(state.hotkeyStatus);
    return;
  }
  if (state.activeTab === "settings") {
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
async function applyTufDraft() {
  if (!state.presence?.tuf_connected) {
    state.tufLastApplyFeedback = { kind: "error", text: t("tuf_status_disconnected") };
    renderTufApplyBar();
    return false;
  }
  if (reqCoord.isPending("rgb-global")) {
    state.tufLastApplyFeedback = { kind: "warn", text: t("tuf_status_sync_blocked") };
    renderTufApplyBar();
    return false;
  }
  const guard = reqCoord.begin("tuf", "set_tuf_rgb", "tuf");
  if (!guard.allowed) return false;

  const applyBtn = $("btnTufApplyDraft");
  if (applyBtn) {
    applyBtn.disabled = true;
    applyBtn.textContent = t("tuf_applying_btn");
  }
  renderTufApplyBar();

  const draft = createTufSnapshot(getTufStudioKb());
  const confirmed = createTufSnapshot(state.kb);
  const needRgb =
    !rgbEqual(draft.color, confirmed.color) ||
    !rgbEqual(draft.color2, confirmed.color2) ||
    draft.effect !== confirmed.effect ||
    draft.speed !== confirmed.speed;
  const needBright = draft.brightness !== confirmed.brightness;

  try {
    if (needRgb) {
      await invoke("set_tuf_rgb", {
        color: draft.color,
        color2: draft.color2,
        effect: draft.effect,
        speed: draft.speed,
      });
    }
    let appliedBright = draft.brightness;
    if (needBright) {
      const resBright = await invoke("set_tuf_brightness", { level: draft.brightness });
      if (typeof resBright === "number") appliedBright = resBright;
    }
    if (!reqCoord.isCurrent("tuf", guard.opSeq, "tuf", guard.generation)) {
      return false;
    }
    reqCoord.complete(
      "tuf",
      guard.opSeq,
      "tuf",
      guard.generation,
      RequestState.accepted("set_tuf_rgb", "tuf", guard.opSeq)
    );
    state.kb.color = cloneRgb(draft.color);
    state.kb.color2 = cloneRgb(draft.color2);
    state.kb.effect = draft.effect;
    state.kb.speed = draft.speed;
    state.kb.brightness = appliedBright;
    if (appliedBright > 0) state.lastNonzeroBrightness = appliedBright;
    state.tufEdit = EditState.clean(createTufSnapshot(state.kb));
    state.tufLastApplyFeedback = { kind: "ok", text: t("tuf_status_accepted") };
    setActiveInGroup("kbEffectGroup", state.kb.brightness === 0 ? "off" : state.kb.effect);
    setActiveInGroup("kbSpeedGroup", state.kb.speed);
    updateAccentUI();
    renderTufApplyBar();
    renderOverview();
    return true;
  } catch (err) {
    reqCoord.complete(
      "tuf",
      guard.opSeq,
      "tuf",
      guard.generation,
      RequestState.failed("set_tuf_rgb", "tuf", guard.opSeq, String(err))
    );
    state.tufLastApplyFeedback = { kind: "error", text: t("tuf_status_error", { err }) };
    renderTufApplyBar();
    return false;
  }
}

const btnTufResetDraft = $("btnTufResetDraft");
if (btnTufResetDraft) {
  btnTufResetDraft.addEventListener("click", resetTufDraft);
}
const btnTufApplyDraft = $("btnTufApplyDraft");
if (btnTufApplyDraft) {
  btnTufApplyDraft.addEventListener("click", () => {
    applyTufDraft();
  });
}
const btnTufUseCurrent = $("btnTufUseCurrent");
if (btnTufUseCurrent) {
  btnTufUseCurrent.addEventListener("click", () => {
    if (state.tufEdit.kind !== "conflict") return;
    const confirmed = createTufSnapshot(state.kb);
    const nextDraft = createTufSnapshot(state.tufEdit.draft);
    nextDraft.brightness = confirmed.brightness;
    const dirtyFields = computeTufDirtyFields(confirmed, nextDraft);
    state.tufLastApplyFeedback = null;
    state.tufEdit = dirtyFields.length
      ? EditState.dirty(confirmed, nextDraft, dirtyFields)
      : EditState.clean(confirmed);
    setActiveInGroup("kbEffectGroup", nextDraft.brightness === 0 ? "off" : nextDraft.effect);
    setActiveInGroup("kbSpeedGroup", nextDraft.speed);
    updateAccentUI();
    renderTufApplyBar();
  });
}

async function applyKeyboardRgb(notify = false) {
  updateAccentUI();
  if (reqCoord.isPending("rgb-global")) {
    if (notify) showToast(t("sync_dialog_applying"));
    return;
  }
  const guard = reqCoord.begin("tuf", "set_tuf_rgb", "tuf");
  if (!guard.allowed) return;
  try {
    await invoke("set_tuf_rgb", {
      color: state.kb.color,
      color2: state.kb.color2,
      effect: state.kb.effect,
      speed: state.kb.speed,
    });
    reqCoord.complete("tuf", guard.opSeq, "tuf", guard.generation, RequestState.accepted("set_tuf_rgb", "tuf", guard.opSeq));
    if (notify) showToast(t("toast_color_applied"));
    renderOverview();
  } catch (err) {
    reqCoord.complete("tuf", guard.opSeq, "tuf", guard.generation, RequestState.failed("set_tuf_rgb", "tuf", guard.opSeq, String(err)));
    showToast(t("toast_tuf_error", { err }));
  }
}

$("btnApplyKbColor").addEventListener("click", () => {
  const rgb = hexToRgb($("kbHexInput").value);
  if (!rgb) return showToast(t("toast_invalid_hex"));
  setActiveColor(rgb);
  if (!CONTROL_CENTER_ENABLED) applyKeyboardRgb(true);
});

$("kbHexInput").addEventListener("input", () => {
  if (!CONTROL_CENTER_ENABLED) return;
  const clean = $("kbHexInput").value.trim().replace(/^#/, "");
  if (clean.length === 6) {
    const rgb = hexToRgb(clean);
    if (rgb) setActiveColor(rgb);
  }
});

$("kbHexInput").addEventListener("change", () => {
  if (!CONTROL_CENTER_ENABLED) return;
  const rgb = hexToRgb($("kbHexInput").value);
  if (rgb) {
    setActiveColor(rgb);
  } else {
    $("kbHexInput").value = rgbToHex(activeColor());
  }
});

["inR", "inG", "inB"].forEach((id) => {
  $(id).addEventListener("change", () => {
    const rgb = {
      r: Math.max(0, Math.min(255, Number($("inR").value) || 0)),
      g: Math.max(0, Math.min(255, Number($("inG").value) || 0)),
      b: Math.max(0, Math.min(255, Number($("inB").value) || 0)),
    };
    setActiveColor(rgb);
    if (!CONTROL_CENTER_ENABLED) applyKeyboardRgb(false);
  });
});

document.querySelectorAll("#quickSwatches .swatch").forEach((btn) => {
  btn.addEventListener("click", () => {
    const rgb = hexToRgb(btn.dataset.hex);
    if (rgb) {
      setActiveColor(rgb);
      if (!CONTROL_CENTER_ENABLED) applyKeyboardRgb(false);
    }
  });
});

function restoreBrightnessLevel() {
  return Math.max(10, Math.min(100, Number(state.lastNonzeroBrightness) || 100));
}

let brightDebounce = null;
function applyBrightnessSmooth(level) {
  const clamped = Math.max(0, Math.min(100, Number(level) || 0));
  if (CONTROL_CENTER_ENABLED) {
    updateTufDraft((d) => {
      d.brightness = clamped;
    });
    return;
  }
  state.kb.brightness = clamped;
  if (clamped > 0) state.lastNonzeroBrightness = clamped;
  setActiveInGroup("kbEffectGroup", clamped === 0 ? "off" : state.kb.effect);
  updateAccentUI();
  if (reqCoord.isPending("rgb-global")) return;
  clearTimeout(brightDebounce);
  brightDebounce = setTimeout(async () => {
    const guard = reqCoord.begin("tuf-bright", "set_tuf_brightness", "tuf");
    if (!guard.allowed) return;
    try {
      const applied = await invoke("set_tuf_brightness", { level: clamped });
      if (typeof applied === "number" && reqCoord.isCurrent("tuf-bright", guard.opSeq, "tuf", guard.generation)) {
        reqCoord.complete("tuf-bright", guard.opSeq, "tuf", guard.generation, RequestState.verified("set_tuf_brightness", "tuf", guard.opSeq, applied));
        state.kb.brightness = applied;
        if (applied > 0) state.lastNonzeroBrightness = applied;
        updateAccentUI();
        renderOverview();
      }
    } catch (err) {
      reqCoord.complete("tuf-bright", guard.opSeq, "tuf", guard.generation, RequestState.failed("set_tuf_brightness", "tuf", guard.opSeq, String(err)));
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
    const curBright = getTufStudioKb().brightness;
    if (val === 0 && curBright === 0) {
      applyBrightnessSmooth(restoreBrightnessLevel());
    } else {
      applyBrightnessSmooth(val);
    }
  });
});

document.querySelectorAll("#kbEffectGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const val = btn.dataset.val;
    if (CONTROL_CENTER_ENABLED) {
      if (val === "off") {
        const curBright = getTufStudioKb().brightness;
        updateTufDraft((d) => {
          d.brightness = curBright === 0 ? restoreBrightnessLevel() : 0;
        });
        return;
      }
      updateTufDraft((d) => {
        if (d.brightness === 0) d.brightness = restoreBrightnessLevel();
        d.effect = val;
      });
      return;
    }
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
      clearTimeout(brightDebounce);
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
    if (CONTROL_CENTER_ENABLED) {
      updateTufDraft((d) => {
        d.speed = btn.dataset.val;
      });
      return;
    }
    state.kb.speed = btn.dataset.val;
    setActiveInGroup("kbSpeedGroup", state.kb.speed);
    applyKeyboardRgb(false);
  });
});

// --- Profiles P1 / P2 / P3 ---
async function selectProfileBank(idx) {
  if (!Number.isInteger(idx) || idx < 0 || idx > 2) return false;
  try {
    const kb = await invoke("select_profile", { index: idx });
    state.activeProfile = idx;
    state.kb = kb;
    if (kb.brightness > 0) state.lastNonzeroBrightness = kb.brightness;
    document.querySelectorAll("#profilePills .prof-btn").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.profile) === idx);
    });
    syncTufEditFromConfirmed();
    setActiveInGroup("kbEffectGroup", kb.brightness === 0 ? "off" : kb.effect);
    setActiveInGroup("kbSpeedGroup", kb.speed);
    updateAccentUI();
    renderOverview();
    showToast(t("toast_profile_activated", { num: idx + 1 }));
    return true;
  } catch (err) {
    showToast(t("toast_profile_error", { err }));
    return false;
  }
}

document.querySelectorAll("#profilePills .prof-btn").forEach((btn) => {
  btn.addEventListener("click", () => {
    selectProfileBank(Number(btn.dataset.profile));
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
      if (CONTROL_CENTER_ENABLED) {
        updateTufDraft((d) => {
          d.color = cloneRgb(p.color);
          d.color2 = cloneRgb(p.color2 || p.color);
          d.effect = p.effect;
          if (d.brightness === 0) d.brightness = restoreBrightnessLevel();
        });
        return;
      }
      state.kb.color = p.color;
      state.kb.color2 = p.color2 || p.color;
      state.kb.effect = p.effect;
      if (state.kb.brightness === 0) {
        clearTimeout(brightDebounce);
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

// --- Reusable Safety Confirmation Dialog (#modalConfirmAction) ---
let confirmActionContext = null;

function closeConfirmActionDialog() {
  const dlg = $("modalConfirmAction");
  const triggerId = confirmActionContext?.triggerId || null;
  if (dlg && dlg.open) dlg.close();
  confirmActionContext = null;
  if (triggerId) {
    const el = $(triggerId);
    if (el && !el.classList.contains("hidden")) requestAnimationFrame(() => el.focus());
  }
}

function openConfirmActionDialog(opts) {
  const dlg = $("modalConfirmAction");
  if (!dlg) return;
  confirmActionContext = {
    triggerId: opts.triggerId || document.activeElement?.id || null,
    onProceed: opts.onProceed || null,
    onSecondary: opts.onSecondary || null,
  };
  $("confirmActionTitle").textContent = opts.title || "";
  $("confirmActionDesc").textContent = opts.desc || "";

  const listEl = $("confirmActionList");
  if (listEl) {
    const items = Array.isArray(opts.items) ? opts.items : [];
    listEl.classList.toggle("hidden", items.length === 0);
    const frag = document.createDocumentFragment();
    items.forEach((txt) => {
      const li = document.createElement("li");
      li.textContent = txt;
      frag.appendChild(li);
    });
    listEl.replaceChildren(frag);
  }

  const secBtn = $("btnConfirmActionSecondary");
  if (secBtn) {
    if (opts.secondaryLabel) {
      secBtn.textContent = opts.secondaryLabel;
      secBtn.classList.remove("hidden");
    } else {
      secBtn.classList.add("hidden");
    }
  }
  const procBtn = $("btnConfirmActionProceed");
  if (procBtn) {
    procBtn.textContent = opts.proceedLabel || t("apply_btn");
    procBtn.disabled = false;
  }

  if (!dlg.open && typeof dlg.showModal === "function") {
    dlg.showModal();
  }
  const cancelBtn = $("btnConfirmActionCancel");
  if (cancelBtn) {
    cancelBtn.focus();
    requestAnimationFrame(() => cancelBtn.focus());
  }
}

// --- Universal Windows Mouse Settings (Works for ANY mouse brand!) ---
function readWinMouseForm() {
  return {
    pointerSpeed: Math.max(1, Math.min(20, Number($("winMousePointerSpeed")?.value) || 10)),
    enhancePointerPrecision: Boolean($("winMouseDisableAccel")?.checked),
    wheelScrollLines: Math.max(1, Math.min(20, Number($("winMouseScrollLines")?.value) || 3)),
    doubleClickMs: Math.max(200, Math.min(900, Number($("winMouseDblClick")?.value) || 500)),
  };
}

function getWinMouseDiffs() {
  if (!state.winMouse) return [];
  const cur = readWinMouseForm();
  const prev = state.winMouse;
  const diffs = [];
  const prevSpeed = Math.max(1, Math.min(20, Number(prev.pointer_speed) || 10));
  const prevAccel = Boolean(prev.enhance_pointer_precision);
  const prevScroll = Math.max(1, Math.min(20, Number(prev.wheel_scroll_lines) || 3));
  const prevDbl = Math.max(200, Math.min(900, Number(prev.double_click_ms) || 500));

  if (cur.pointerSpeed !== prevSpeed) {
    diffs.push(t("win_mouse_diff_speed", { from: prevSpeed, to: cur.pointerSpeed }));
  }
  if (cur.enhancePointerPrecision !== prevAccel) {
    diffs.push(
      t("win_mouse_diff_accel", {
        from: prevAccel ? t("win_mouse_accel_pos_on") : t("win_mouse_accel_pos_off"),
        to: cur.enhancePointerPrecision ? t("win_mouse_accel_pos_on") : t("win_mouse_accel_pos_off"),
      })
    );
  }
  if (cur.wheelScrollLines !== prevScroll) {
    diffs.push(t("win_mouse_diff_scroll", { from: prevScroll, to: cur.wheelScrollLines }));
  }
  if (cur.doubleClickMs !== prevDbl) {
    diffs.push(t("win_mouse_diff_dbl", { from: prevDbl, to: cur.doubleClickMs }));
  }
  return diffs;
}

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

  const enhanceOn = Boolean(accelEl.checked);
  badgeEl.textContent = enhanceOn
    ? t("win_mouse_accel_pos_on")
    : t("win_mouse_accel_pos_off");
  badgeEl.classList.toggle("is-accel-on", enhanceOn);
  state.winMouseDirty = getWinMouseDiffs().length > 0;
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
  // Positive polarity: checked === enhance_pointer_precision
  $("winMouseDisableAccel").checked = Boolean(wm.enhance_pointer_precision);

  const errEl = $("winMouseErrorNotice");
  if (errEl) {
    errEl.textContent = "";
    errEl.classList.add("hidden");
  }
  state.winMouseDirty = false;
  updateWinMouseLabels();
  syncMouseTileUI();
}

function discardWinMouseDraft() {
  if (state.winMouse) {
    renderWindowsMouseUI(state.winMouse);
  } else {
    state.winMouseDirty = false;
  }
}

async function applyWindowsMouseSettingsFromForm() {
  const btn = $("btnWinMouseApply");
  const errEl = $("winMouseErrorNotice");
  const { pointerSpeed, enhancePointerPrecision, wheelScrollLines, doubleClickMs } = readWinMouseForm();
  if (errEl) {
    errEl.textContent = "";
    errEl.classList.add("hidden");
  }
  if (btn) btn.disabled = true;
  try {
    const applied = await invoke("apply_windows_mouse_settings", {
      pointerSpeed,
      enhancePointerPrecision,
      wheelScrollLines,
      doubleClickMs,
    });
    renderWindowsMouseUI(applied);
    showToast(t("win_mouse_applied_toast"));
    return true;
  } catch (err) {
    const msg = t("win_mouse_error_toast", { err });
    if (errEl) {
      errEl.textContent = msg;
      errEl.classList.remove("hidden");
    }
    showToast(msg);
    return false;
  } finally {
    if (btn) btn.disabled = false;
  }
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

$("btnWinMouseApply").addEventListener("click", () => {
  const diffs = getWinMouseDiffs();
  if (state.winMouse && diffs.length === 0) {
    showToast(t("win_mouse_no_changes"));
    return;
  }
  openConfirmActionDialog({
    triggerId: "btnWinMouseApply",
    title: t("win_mouse_confirm_title"),
    desc: t("win_mouse_confirm_desc"),
    items: diffs,
    proceedLabel: t("win_mouse_confirm_apply"),
    onProceed: applyWindowsMouseSettingsFromForm,
  });
});

// --- Mouse Tile Sync (Hides duplicate generic tile when only A4Tech Bloody is connected) ---
function syncMouseTileUI() {
  const tile = $("tileMouse");
  const nameEl = $("lblMouseTileName");
  const subEl = $("lblMouseTileSub");
  const dot = $("dotMouse");
  const asConnected = Boolean(state.presence.mouse_connected);
  const bloodyConnected = Boolean(state.presence.bloody_connected);
  const bloodyOnly = bloodyConnected && !asConnected;

  const winMouseCard = $("cardWinMouse");
  const mouseMount = $("mouseWinMouseMount");
  const bloodyMount = $("bloodyWinMouseMount");

  if (!CONTROL_CENTER_ENABLED && bloodyOnly) {
    if (tile) tile.classList.add("hidden");
    if (winMouseCard && bloodyMount && winMouseCard.parentElement !== bloodyMount) {
      bloodyMount.appendChild(winMouseCard);
    }
    if (bloodyMount) bloodyMount.classList.remove("hidden");
    if (mouseMount) mouseMount.classList.add("hidden");
    if (state.activeTab === "mouse") {
      setActiveTab("bloody");
    }
    return;
  }

  if (tile) tile.classList.remove("hidden");
  if (winMouseCard && mouseMount && winMouseCard.parentElement !== mouseMount) {
    mouseMount.appendChild(winMouseCard);
  }
  if (mouseMount) mouseMount.classList.remove("hidden");
  if (bloodyMount) bloodyMount.classList.add("hidden");

  $("mouseHeaderAttackShark").classList.toggle("hidden", !asConnected);
  $("mouseHeaderUniversal").classList.toggle("hidden", asConnected);
  document.querySelectorAll("#tab-mouse .as-only").forEach((el) => {
    el.classList.toggle("hidden", !asConnected);
  });
  syncMouseConnectionStateUI();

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
function hasDirtyMouseDraft() {
  const pollingDirty =
    CONTROL_CENTER_ENABLED &&
    state.mouse &&
    state.mousePollingDraft !== null &&
    state.mousePollingDraft !== state.mouse.polling_rate_hz;
  return Boolean(
    state.mouseDpiDirty ||
      state.mouseLightDirty ||
      state.mouseButtonsDirty ||
      pollingDirty
  );
}

function syncMouseConnectionStateUI() {
  const connected = Boolean(state.presence?.mouse_connected);
  const dpiBtn = $("btnApplyMouseDpi");
  const pollBtn = $("btnApplyMousePolling");
  const lightBtn = $("btnApplyMouseLight");
  const btnsBtn = $("btnApplyMouseButtons");
  const discNotice = $("mouseDisconnectedNotice");

  if (dpiBtn) dpiBtn.disabled = !connected || reqCoord.isPending("mouse-dpi");
  if (lightBtn) lightBtn.disabled = !connected || reqCoord.isPending("mouse-lighting");
  if (btnsBtn) btnsBtn.disabled = !connected || reqCoord.isPending("mouse-buttons");
  if (pollBtn) {
    const pollChanged =
      state.mouse &&
      state.mousePollingDraft !== null &&
      state.mousePollingDraft !== state.mouse.polling_rate_hz;
    pollBtn.disabled = !connected || !pollChanged || reqCoord.isPending("mouse-polling");
  }
  if (discNotice) {
    const showDisc = !connected && (hasDirtyMouseDraft() || state.mouseLoadedOnce);
    discNotice.classList.toggle("hidden", !showDisc);
  }
}

function discardMouseDrafts() {
  if (state.mouseConfirmed) {
    const copy = JSON.parse(JSON.stringify(state.mouseConfirmed));
    state.mouse = copy;
    state.mousePollingDraft = copy.polling_rate_hz;
    setActiveInGroup("mousePollingGroup", copy.polling_rate_hz);
    setActiveInGroup("mouseLodGroup", copy.dpi.lift_off_distance);
    $("mouseAngleSnap").checked = Boolean(copy.dpi.angle_snap);
    $("mouseMotionSync").checked = Boolean(copy.dpi.motion_sync);
    $("mouseRipple").checked = Boolean(copy.dpi.ripple_control);
    $("mouseLightMode").value = copy.lighting.mode;
    $("mouseLightColor").value = rgbToHex(copy.lighting.color).toLowerCase();
    $("mouseBright").value = copy.lighting.brightness;
    $("mouseSpeed").value = copy.lighting.led_speed;
    $("mouseDebounce").value = copy.lighting.debounce_ms;
    $("mouseSleep").value = copy.lighting.sleep_minutes;
    updateMouseSliderLabels();
    renderDpiStages(copy.dpi);
  }
  if (Array.isArray(state.mouseButtonsConfirmed) && state.mouseButtonsConfirmed.length) {
    renderMouseButtons(JSON.parse(JSON.stringify(state.mouseButtonsConfirmed)));
  }
  state.mouseDpiDirty = false;
  state.mouseLightDirty = false;
  state.mouseButtonsDirty = false;
  const diffNote = $("mouseDpiDiffNote");
  if (diffNote) diffNote.classList.add("hidden");
  syncMouseConnectionStateUI();
}

function updateMouseSliderLabels() {
  $("lblMouseBright").textContent = `${$("mouseBright").value}/8`;
  $("lblMouseSpeed").textContent = `${$("mouseSpeed").value}/5`;
  $("lblMouseDebounce").textContent = `${$("mouseDebounce").value} ${t("mouse_ms")}`;
  $("lblMouseSleep").textContent = `${Number($("mouseSleep").value).toFixed(1)} ${t("mouse_min")}`;
}

function renderDpiStages(dpiConfig) {
  const grid = $("dpiStagesGrid");
  const frag = document.createDocumentFragment();
  const stages = dpiConfig.stages || [];
  const rawStage = Number(dpiConfig.current_stage);
  const currentStage =
    Number.isInteger(rawStage) && rawStage >= 0 && rawStage < stages.length ? rawStage : 0;
  stages.forEach((st, idx) => {
    const isCurrent = idx === currentStage;
    const card = document.createElement("div");
    card.className = isCurrent ? "dpi-card is-active" : "dpi-card";

    const head = document.createElement("div");
    head.className = "dpi-card-head";

    const label = document.createElement("label");
    const chk = document.createElement("input");
    chk.type = "checkbox";
    chk.checked = Boolean(st.enabled);
    chk.addEventListener("change", (e) => {
      state.mouse.dpi.stages[idx].enabled = e.target.checked;
      state.mouseDpiDirty = true;
      state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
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
      if (rgb) {
        state.mouse.dpi.stages[idx].color = rgb;
        state.mouseDpiDirty = true;
        state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
      }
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
    dpiInput.addEventListener("input", () => {
      state.mouseDpiDirty = true;
      state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
    });
    dpiInput.addEventListener("change", (e) => {
      const val = Math.max(50, Math.min(26000, Number(e.target.value) || 800));
      state.mouse.dpi.stages[idx].dpi = val;
      e.target.value = String(val);
      state.mouseDpiDirty = true;
      state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
    });

    const activeRow = document.createElement("label");
    activeRow.className = "dpi-card-active";
    const activeRadio = document.createElement("input");
    activeRadio.type = "radio";
    activeRadio.name = "activeDpiStage";
    activeRadio.value = String(idx);
    activeRadio.checked = isCurrent;
    activeRadio.setAttribute("aria-label", t("dpi_stage_active_aria", { stage: st.stage }));
    activeRadio.addEventListener("change", () => {
      if (!activeRadio.checked) return;
      state.mouse.dpi.current_stage = idx;
      state.mouseDpiDirty = true;
      state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
      grid.querySelectorAll(".dpi-card").forEach((c, cIdx) => {
        c.classList.toggle("is-active", cIdx === idx);
      });
    });
    const activeTxt = document.createElement("span");
    activeTxt.textContent = t("dpi_stage_active");
    activeRow.append(activeRadio, activeTxt);

    card.append(head, dpiInput, activeRow);
    frag.appendChild(card);
  });
  grid.replaceChildren(frag);
}

function renderMouseUI(m, options = {}) {
  if (!m) return;
  const swapNotice = $("mouseModelSwapNotice");

  if (options.preserveDirtyDraft && hasDirtyMouseDraft() && state.mouse) {
    state.mouse.connected = m.connected;
    state.mouse.connection_mode = m.connection_mode;
    $("badgeMouse").textContent = m.connected
      ? t("mouse_connected", { mode: m.connection_mode })
      : t("mouse_disconnected");
    $("badgeMouse").classList.toggle("online", Boolean(m.connected));
    if (m.battery_percent !== null && m.battery_percent !== undefined) {
      renderMouseBattery({
        connected: m.connected,
        percent: m.battery_percent,
        state: m.battery_state,
      });
    }
    syncMouseTileUI();
    return;
  }

  state.mouse = m;
  state.mouseConfirmed = JSON.parse(JSON.stringify(m));
  state.mousePollingDraft = m.polling_rate_hz;
  state.mouseDpiDirty = false;
  state.mouseLightDirty = false;
  if (m.model) state.mouseLastModel = m.model;
  if (swapNotice && !options.keepSwapNotice) {
    swapNotice.classList.add("hidden");
  }

  $("badgeMouse").textContent = m.connected
    ? t("mouse_connected", { mode: m.connection_mode })
    : t("mouse_disconnected");
  $("badgeMouse").classList.toggle("online", Boolean(m.connected));

  const cacheBadge = $("mouseCacheBadge");
  if (cacheBadge) {
    cacheBadge.classList.toggle("hidden", m.from_cache !== true);
  }

  if (!options.preserveBattery && m.battery_percent !== null && m.battery_percent !== undefined) {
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

function renderMouseButtons(bindings, options = {}) {
  state.mouseButtons = bindings;
  if (!options.preserveDirty) {
    state.mouseButtonsConfirmed = JSON.parse(JSON.stringify(bindings));
    state.mouseButtonsDirty = false;
  }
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
      state.mouseButtonsDirty = true;
      state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
    });

    card.append(head, select);
    frag.appendChild(card);
  });
  grid.replaceChildren(frag);
}

async function loadAttackSharkStatus(refresh = false, options = {}) {
  try {
    const profile = getMouseProfile();
    const [statusRes, btnsRes] = await Promise.allSettled([
      invoke("get_mouse_status", { refresh: Boolean(refresh) }),
      invoke("get_mouse_buttons", { profile, refresh: Boolean(refresh) }),
    ]);

    if (statusRes.status === "fulfilled") {
      const fresh = statusRes.value;
      const prevModel = state.mouseLastModel;
      const modelSwapped = Boolean(
        hasDirtyMouseDraft() &&
          prevModel &&
          fresh?.model &&
          fresh.model !== prevModel
      );
      state.mouseLoadedOnce = true;

      if (modelSwapped) {
        const swapNotice = $("mouseModelSwapNotice");
        renderMouseUI(fresh, { keepSwapNotice: true, preserveBattery: Boolean(options.preserveBattery) });
        if (swapNotice) {
          swapNotice.textContent = t("mouse_model_swap_notice", {
            prev: prevModel,
            next: fresh.model,
          });
          swapNotice.classList.remove("hidden");
        }
      } else if (hasDirtyMouseDraft()) {
        renderMouseUI(fresh, { preserveDirtyDraft: true, preserveBattery: Boolean(options.preserveBattery) });
      } else {
        renderMouseUI(fresh, { preserveBattery: Boolean(options.preserveBattery) });
      }
      renderOverview();
      renderUnifiedDevicesInventory();

      const nextProfile = getMouseProfile();
      if (nextProfile !== profile && !modelSwapped) {
        const refreshedBtns = await invoke("get_mouse_buttons", {
          profile: nextProfile,
          refresh: Boolean(refresh),
        });
        if (!state.mouseButtonsDirty) {
          renderMouseButtons(refreshedBtns);
        }
        return;
      }
    } else if (state.presence.mouse_connected) {
      showToast(t("toast_mouse_error", { err: statusRes.reason }));
    }

    if (btnsRes.status === "fulfilled" && (!state.mouseButtonsDirty || !hasDirtyMouseDraft())) {
      renderMouseButtons(btnsRes.value);
    }
  } catch (err) {
    showToast(t("toast_mouse_error", { err }));
  }
}

async function performApplyMouseButtons() {
  if (!state.mouseButtons.length || !state.presence?.mouse_connected) return false;
  const guard = reqCoord.begin("mouse-buttons", "apply_mouse_buttons", "mouse");
  if (!guard.allowed) return false;
  syncMouseConnectionStateUI();
  try {
    await invoke("apply_mouse_buttons", {
      profile: getMouseProfile(),
      bindings: state.mouseButtons,
    });
    if (!reqCoord.isCurrent("mouse-buttons", guard.opSeq, "mouse", guard.generation)) {
      return false;
    }
    reqCoord.complete(
      "mouse-buttons",
      guard.opSeq,
      "mouse",
      guard.generation,
      RequestState.accepted("apply_mouse_buttons", "mouse", guard.opSeq)
    );
    state.mouseButtonsConfirmed = JSON.parse(JSON.stringify(state.mouseButtons));
    state.mouseButtonsDirty = false;
    showToast(t("toast_mouse_buttons_saved"));
    return true;
  } catch (err) {
    reqCoord.complete(
      "mouse-buttons",
      guard.opSeq,
      "mouse",
      guard.generation,
      RequestState.failed("apply_mouse_buttons", "mouse", guard.opSeq, String(err))
    );
    showToast(t("toast_mouse_buttons_error", { err }));
    return false;
  } finally {
    syncMouseConnectionStateUI();
  }
}

$("btnApplyMouseButtons").addEventListener("click", () => {
  if (!state.mouseButtons.length || !state.presence?.mouse_connected) return;
  const hasLeftClick = state.mouseButtons.some((b) => b.action === "left-click");
  if (!hasLeftClick) {
    openConfirmActionDialog({
      triggerId: "btnApplyMouseButtons",
      title: t("mouse_btn_loss_title"),
      desc: t("mouse_btn_loss_desc"),
      secondaryLabel: t("mouse_btn_loss_reset"),
      onSecondary: () => {
        if (state.mouseButtons.length > 0) {
          state.mouseButtons[0].action = "left-click";
          state.mouseButtonsDirty = true;
          renderMouseButtons(state.mouseButtons, { preserveDirty: true });
        }
      },
      proceedLabel: t("mouse_btn_loss_apply"),
      onProceed: performApplyMouseButtons,
    });
    return;
  }
  performApplyMouseButtons();
});

$("btnRefreshMouse").addEventListener("click", () => {
  const tasks = [loadWindowsMouseSettings()];
  if (state.presence.mouse_connected) tasks.push(loadAttackSharkStatus(true));
  Promise.allSettled(tasks);
});

async function applyMousePollingFromForm() {
  if (!state.presence?.mouse_connected) return false;
  const hz = Number(state.mousePollingDraft ?? state.mouse?.polling_rate_hz ?? 1000);
  const guard = reqCoord.begin("mouse-polling", "apply_mouse_polling", "mouse");
  if (!guard.allowed) return false;
  syncMouseConnectionStateUI();
  try {
    await invoke("apply_mouse_polling", { profile: getMouseProfile(), hz });
    if (!reqCoord.isCurrent("mouse-polling", guard.opSeq, "mouse", guard.generation)) {
      return false;
    }
    reqCoord.complete(
      "mouse-polling",
      guard.opSeq,
      "mouse",
      guard.generation,
      RequestState.accepted("apply_mouse_polling", "mouse", guard.opSeq)
    );
    if (state.mouse) state.mouse.polling_rate_hz = hz;
    if (state.mouseConfirmed) state.mouseConfirmed.polling_rate_hz = hz;
    state.mousePollingDraft = hz;
    renderOverview();
    renderUnifiedDevicesInventory();
    showToast(t("toast_polling_set", { hz }));
    return true;
  } catch (err) {
    reqCoord.complete(
      "mouse-polling",
      guard.opSeq,
      "mouse",
      guard.generation,
      RequestState.failed("apply_mouse_polling", "mouse", guard.opSeq, String(err))
    );
    showToast(t("toast_error", { err }));
    return false;
  } finally {
    syncMouseConnectionStateUI();
  }
}

document.querySelectorAll("#mousePollingGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const hz = Number(btn.dataset.val);
    setActiveInGroup("mousePollingGroup", hz);
    if (CONTROL_CENTER_ENABLED) {
      state.mousePollingDraft = hz;
      state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
      syncMouseConnectionStateUI();
      return;
    }
    try {
      await invoke("apply_mouse_polling", { profile: getMouseProfile(), hz });
      if (state.mouse) state.mouse.polling_rate_hz = hz;
      showToast(t("toast_polling_set", { hz }));
    } catch (err) {
      showToast(t("toast_error", { err }));
    }
  });
});

const mousePollingGroup = $("mousePollingGroup");
if (mousePollingGroup) {
  mousePollingGroup.addEventListener("keydown", (e) => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return;
    const btns = Array.from(mousePollingGroup.querySelectorAll("button"));
    if (!btns.length) return;
    const curIdx = btns.indexOf(document.activeElement);
    const activeIdx = curIdx >= 0 ? curIdx : btns.findIndex((b) => b.classList.contains("active"));
    let nextIdx = activeIdx >= 0 ? activeIdx : 0;
    if (e.key === "ArrowRight") nextIdx = (nextIdx + 1) % btns.length;
    else if (e.key === "ArrowLeft") nextIdx = (nextIdx - 1 + btns.length) % btns.length;
    else if (e.key === "Home") nextIdx = 0;
    else if (e.key === "End") nextIdx = btns.length - 1;
    e.preventDefault();
    const targetBtn = btns[nextIdx];
    targetBtn.focus();
    const hz = Number(targetBtn.dataset.val);
    setActiveInGroup("mousePollingGroup", hz);
    if (CONTROL_CENTER_ENABLED) {
      state.mousePollingDraft = hz;
      state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
      syncMouseConnectionStateUI();
    }
  });
}

const btnApplyMousePolling = $("btnApplyMousePolling");
if (btnApplyMousePolling) {
  btnApplyMousePolling.addEventListener("click", applyMousePollingFromForm);
}

document.querySelectorAll("#mouseLodGroup button").forEach((btn) => {
  btn.addEventListener("click", () => {
    const lod = Number(btn.dataset.val);
    setActiveInGroup("mouseLodGroup", lod);
    if (state.mouse) state.mouse.dpi.lift_off_distance = lod;
    state.mouseDpiDirty = true;
    state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
  });
});

["mouseAngleSnap", "mouseMotionSync", "mouseRipple"].forEach((id) => {
  const el = $(id);
  if (el) {
    el.addEventListener("change", () => {
      state.mouseDpiDirty = true;
      state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
    });
  }
});

["mouseBright", "mouseSpeed", "mouseDebounce", "mouseSleep"].forEach((id) => {
  $(id).addEventListener("input", () => {
    updateMouseSliderLabels();
    state.mouseLightDirty = true;
    state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
  });
});
["mouseLightMode", "mouseLightColor"].forEach((id) => {
  $(id).addEventListener("change", () => {
    state.mouseLightDirty = true;
    state.mouseLastModel = state.mouse?.model || state.mouseLastModel || "Attack Shark X11";
  });
});

async function applyMouseLightFromForm() {
  const modeVal = $("mouseLightMode").value;
  if (modeVal === "battery") {
    openSyncDialog({
      triggerId: "btnApplyMouseLight",
      source: "mouse-battery",
      effect: "battery-level",
    });
    return false;
  }
  if (!state.presence?.mouse_connected) return false;
  const rgb = hexToRgb($("mouseLightColor").value) || { r: 255, g: 100, b: 0 };
  const baseLight = state.mouse?.lighting || {};
  const nextLighting = {
    ...baseLight,
    profile: baseLight.profile ?? 1,
    mode: modeVal,
    led_speed: Number($("mouseSpeed").value),
    brightness: Number($("mouseBright").value),
    color: rgb,
    sleep_minutes: Number($("mouseSleep").value),
    deep_sleep_minutes: baseLight.deep_sleep_minutes ?? 10,
    debounce_ms: Number($("mouseDebounce").value),
  };
  const guard = reqCoord.begin("mouse-lighting", "apply_mouse_lighting", "mouse");
  if (!guard.allowed) return false;
  syncMouseConnectionStateUI();
  try {
    await invoke("apply_mouse_lighting", { config: nextLighting });
    if (!reqCoord.isCurrent("mouse-lighting", guard.opSeq, "mouse", guard.generation)) {
      return false;
    }
    reqCoord.complete(
      "mouse-lighting",
      guard.opSeq,
      "mouse",
      guard.generation,
      RequestState.accepted("apply_mouse_lighting", "mouse", guard.opSeq)
    );
    if (state.mouse) state.mouse.lighting = nextLighting;
    if (state.mouseConfirmed) state.mouseConfirmed.lighting = JSON.parse(JSON.stringify(nextLighting));
    state.mouseLightDirty = false;
    showToast(t("toast_mouse_light_saved"));
    return true;
  } catch (err) {
    reqCoord.complete(
      "mouse-lighting",
      guard.opSeq,
      "mouse",
      guard.generation,
      RequestState.failed("apply_mouse_lighting", "mouse", guard.opSeq, String(err))
    );
    showToast(t("toast_error", { err }));
    return false;
  } finally {
    syncMouseConnectionStateUI();
  }
}

$("btnApplyMouseLight").addEventListener("click", applyMouseLightFromForm);

async function applyMouseDpiFromForm() {
  if (!state.mouse || !state.presence?.mouse_connected) return false;
  const requestedStages = state.mouse.dpi.stages.map((s) => ({
    stage: s.stage,
    dpi: Number(s.dpi),
  }));
  state.mouse.dpi.angle_snap = $("mouseAngleSnap").checked;
  state.mouse.dpi.motion_sync = $("mouseMotionSync").checked;
  state.mouse.dpi.ripple_control = $("mouseRipple").checked;

  const guard = reqCoord.begin("mouse-dpi", "apply_mouse_dpi", "mouse");
  if (!guard.allowed) return false;
  syncMouseConnectionStateUI();

  try {
    const applied = await invoke("apply_mouse_dpi", { config: state.mouse.dpi });
    if (!reqCoord.isCurrent("mouse-dpi", guard.opSeq, "mouse", guard.generation)) {
      return false;
    }
    reqCoord.complete(
      "mouse-dpi",
      guard.opSeq,
      "mouse",
      guard.generation,
      RequestState.verified("apply_mouse_dpi", "mouse", guard.opSeq, applied)
    );
    const diffEl = $("mouseDpiDiffNote");
    if (applied && Array.isArray(applied.stages)) {
      const diffs = diffDpiStages(requestedStages, applied.stages);
      state.mouse.dpi = applied;
      if (state.mouseConfirmed) state.mouseConfirmed.dpi = JSON.parse(JSON.stringify(applied));
      state.mouseDpiDirty = false;
      renderDpiStages(applied);
      setActiveInGroup("mouseLodGroup", applied.lift_off_distance);
      renderOverview();
      renderUnifiedDevicesInventory();
      syncMouseTileUI();
      if (diffEl) {
        if (diffs.length > 0) {
          diffEl.textContent = diffs
            .map((d) =>
              t("mouse_dpi_diff_item", {
                stage: d.stage,
                requested: d.requested,
                applied: d.applied,
              })
            )
            .join(" · ");
          diffEl.classList.remove("hidden");
        } else {
          diffEl.textContent = "";
          diffEl.classList.add("hidden");
        }
      }
      showToast(diffs.length > 0 ? t("toast_mouse_dpi_quantized") : t("toast_mouse_dpi_saved"));
    } else {
      state.mouseDpiDirty = false;
      if (diffEl) diffEl.classList.add("hidden");
      showToast(t("toast_mouse_dpi_saved"));
    }
    renderOverview();
    renderUnifiedDevicesInventory();
    return true;
  } catch (err) {
    reqCoord.complete(
      "mouse-dpi",
      guard.opSeq,
      "mouse",
      guard.generation,
      RequestState.failed("apply_mouse_dpi", "mouse", guard.opSeq, String(err))
    );
    showToast(t("toast_mouse_dpi_error", { err }));
    return false;
  } finally {
    syncMouseConnectionStateUI();
  }
}

$("btnApplyMouseDpi").addEventListener("click", applyMouseDpiFromForm);

// --- Motospeed / EVision USB HID RGB Keyboard ---
const MOTO_BRIGHTNESS_LABELS = [null, "25%", "50%", "75%", "100%"];

function motoBrightnessText(level) {
  const clamped = Math.max(0, Math.min(4, Math.round(Number(level) || 0)));
  if (clamped === 0) return t("moto_brightness_step0");
  return t("moto_brightness_step_val", {
    step: clamped,
    pct: MOTO_BRIGHTNESS_LABELS[clamped] || "100%",
  });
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

function writeMotospeedConfigToUI(cfg) {
  if (!cfg) return;
  if (cfg.mode && $("motoMode")) $("motoMode").value = cfg.mode;
  if (cfg.color && $("motoColor")) {
    $("motoColor").value = rgbToHex(cfg.color).toLowerCase();
  }
  if (cfg.brightness !== undefined && cfg.brightness !== null && $("motoBrightness")) {
    $("motoBrightness").value = String(Math.max(0, Math.min(4, Number(cfg.brightness) || 0)));
  }
  if (cfg.speed !== undefined && cfg.speed !== null && $("motoSpeed")) {
    $("motoSpeed").value = String(motoHwSpeedToUi(cfg.speed));
  }
  const dir = Number(cfg.direction) === 1 ? 1 : 0;
  state.motospeedDirection = dir;
  setActiveInGroup("motoDirection", dir);
  if ($("motoRandomColor")) {
    $("motoRandomColor").checked = Boolean(cfg.random_color);
  }
  updateMotospeedLabels();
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

  if (st.config) {
    writeMotospeedConfigToUI(st.config);
  } else {
    updateMotospeedLabels();
  }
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
  const guard = reqCoord.begin("motospeed", "apply_motospeed_rgb", "motospeed");
  if (!guard.allowed) {
    showToast(t("tuf_status_sync_blocked"));
    return;
  }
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
    if (!reqCoord.isCurrent("motospeed", guard.opSeq, "motospeed", guard.generation)) return;
    reqCoord.complete(
      "motospeed",
      guard.opSeq,
      "motospeed",
      guard.generation,
      RequestState.accepted("apply_motospeed_rgb", "motospeed", guard.opSeq)
    );
    if (applied && state.motospeedStatus) {
      state.motospeedStatus.config = applied;
    }
    showToast(t("toast_moto_applied"));
  } catch (err) {
    reqCoord.complete(
      "motospeed",
      guard.opSeq,
      "motospeed",
      guard.generation,
      RequestState.failed("apply_motospeed_rgb", "motospeed", guard.opSeq, String(err))
    );
    showToast(t("toast_moto_error", { err }));
  }
});

// --- Shared Mouse DPI & Polling Helpers (Bloody & Multi-Vendor Native Mice) ---
const DEFAULT_BLOODY_STAGES = [800, 1200, 1600, 2400, 3200];

function quantizeDpiValue(raw, min, max, step) {
  const safeMin = Math.max(50, Number(min) || 100);
  const safeMax = Math.max(safeMin, Number(max) || 10000);
  const safeStep = Math.max(1, Number(step) || 100);
  const num = Number(raw);
  if (!Number.isFinite(num)) return safeMin;
  const clamped = Math.max(safeMin, Math.min(safeMax, num));
  const stepped = safeMin + Math.round((clamped - safeMin) / safeStep) * safeStep;
  return Math.max(safeMin, Math.min(safeMax, stepped));
}

function updateRangeSliderFill(slider, value, min, max) {
  if (!slider) return;
  const lo = Number(min);
  const hi = Number(max);
  const v = Number(value);
  const pct = hi > lo ? Math.max(0, Math.min(100, ((v - lo) / (hi - lo)) * 100)) : 0;
  slider.style.setProperty("--slider-pct", `${pct}%`);
}

function setInlineNotice(el, message, kind = "hidden") {
  if (!el) return;
  if (!message || kind === "hidden") {
    el.textContent = "";
    el.classList.add("hidden");
    el.classList.remove("is-ok", "cc-notice-warn");
    return;
  }
  el.textContent = message;
  el.classList.remove("hidden", "is-ok", "cc-notice-warn");
  if (kind === "ok") el.classList.add("is-ok");
  else if (kind === "warn") el.classList.add("cc-notice-warn");
}

function setRadioGroupActive(groupEl, val) {
  if (!groupEl) return;
  const target = String(val);
  groupEl.querySelectorAll("button").forEach((b) => {
    const active = b.dataset.val === target;
    b.classList.toggle("active", active);
    if (b.getAttribute("role") === "radio") {
      b.setAttribute("aria-checked", active ? "true" : "false");
    }
  });
}

function wireRadioGroupKeyboard(groupEl, onSelect) {
  if (!groupEl) return;
  groupEl.addEventListener("keydown", (e) => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return;
    const btns = Array.from(groupEl.querySelectorAll("button:not(:disabled)"));
    if (!btns.length) return;
    const curIdx = btns.indexOf(document.activeElement);
    const activeIdx = curIdx >= 0 ? curIdx : btns.findIndex((b) => b.classList.contains("active"));
    let nextIdx = activeIdx >= 0 ? activeIdx : 0;
    if (e.key === "ArrowRight") nextIdx = (nextIdx + 1) % btns.length;
    else if (e.key === "ArrowLeft") nextIdx = (nextIdx - 1 + btns.length) % btns.length;
    else if (e.key === "Home") nextIdx = 0;
    else if (e.key === "End") nextIdx = btns.length - 1;
    e.preventDefault();
    const targetBtn = btns[nextIdx];
    targetBtn.focus();
    onSelect(Number(targetBtn.dataset.val));
  });
}

function renderDpiStageTabs(containerEl, stages, activeIdx, onSelectStage) {
  if (!containerEl) return;
  const frag = document.createDocumentFragment();
  stages.forEach((dpi, idx) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = idx === activeIdx ? "nm-stage-tab active num-readout" : "nm-stage-tab num-readout";
    btn.dataset.stageIdx = String(idx);
    btn.setAttribute("aria-pressed", idx === activeIdx ? "true" : "false");
    btn.setAttribute("aria-label", t("mouse_stage_active_aria", { stage: idx + 1 }));
    btn.textContent = `${t("nm_stage_btn_label", { n: idx + 1 })} · ${dpi}`;
    btn.addEventListener("click", () => onSelectStage(idx));
    frag.appendChild(btn);
  });
  containerEl.replaceChildren(frag);
}

function renderDynamicPollingPills(groupEl, rates, selectedHz, onSelectRate) {
  if (!groupEl) return;
  const hasSelection =
    selectedHz !== null && selectedHz !== undefined && Number.isFinite(Number(selectedHz));
  const frag = document.createDocumentFragment();
  rates.forEach((hz) => {
    const btn = document.createElement("button");
    btn.type = "button";
    const isActive = hasSelection && Number(hz) === Number(selectedHz);
    btn.className = isActive ? "seg-btn num-readout active" : "seg-btn num-readout";
    btn.setAttribute("role", "radio");
    btn.setAttribute("aria-checked", isActive ? "true" : "false");
    btn.dataset.val = String(hz);
    btn.textContent = `${hz} Hz`;
    btn.addEventListener("click", () => onSelectRate(Number(hz)));
    frag.appendChild(btn);
  });
  groupEl.replaceChildren(frag);
}

function resizeDpiStageList(existing, count, min, max, step) {
  const safeCount = Math.max(1, count);
  const next = existing.slice(0, safeCount);
  while (next.length < safeCount) {
    const idx = next.length;
    const fallback = DEFAULT_BLOODY_STAGES[idx] ?? Math.min(max, (next[idx - 1] || 800) + 400);
    next.push(quantizeDpiValue(fallback, min, max, step));
  }
  return next;
}

function bindDpiSliderAndInput({
  sliderId,
  inputId,
  quantizeNoteId,
  getBounds,
  getActiveDpi,
  onDpiChange,
}) {
  const slider = $(sliderId);
  const input = $(inputId);
  const noteEl = $(quantizeNoteId);

  if (slider) {
    slider.addEventListener("input", () => {
      const { min, max, step } = getBounds();
      const val = quantizeDpiValue(slider.value, min, max, step);
      onDpiChange(val);
      if (input) input.value = String(val);
      updateRangeSliderFill(slider, val, min, max);
      setInlineNotice(noteEl, "", "hidden");
    });
  }

  if (input) {
    input.addEventListener("input", () => {
      const rawText = input.value.trim();
      if (!rawText) return;
      const raw = Number(rawText);
      if (!Number.isFinite(raw)) return;
      const { min, max, step } = getBounds();
      if (raw >= min && raw <= max) {
        const quantized = quantizeDpiValue(raw, min, max, step);
        onDpiChange(quantized);
        if (slider) {
          slider.value = String(quantized);
          updateRangeSliderFill(slider, quantized, min, max);
        }
        if (raw !== quantized) {
          setInlineNotice(
            noteEl,
            t("mouse_dpi_quantize_preview", { requested: raw, applied: quantized, step }),
            "warn"
          );
        } else {
          setInlineNotice(noteEl, "", "hidden");
        }
      }
    });

    input.addEventListener("change", () => {
      const { min, max, step } = getBounds();
      const rawText = input.value.trim();
      const raw = rawText === "" ? getActiveDpi() : Number(rawText);
      const quantized = quantizeDpiValue(raw, min, max, step);
      onDpiChange(quantized);
      input.value = String(quantized);
      if (slider) {
        slider.value = String(quantized);
        updateRangeSliderFill(slider, quantized, min, max);
      }
      if (Number.isFinite(raw) && raw !== quantized) {
        setInlineNotice(
          noteEl,
          t("mouse_dpi_quantize_preview", { requested: raw, applied: quantized, step }),
          "warn"
        );
      } else {
        setInlineNotice(noteEl, "", "hidden");
      }
    });
  }
}

// --- A4Tech Bloody Mouse ---
function getBloodyBounds() {
  const st = state.bloodyStatus;
  return {
    min: Number(st?.dpi_min) || 100,
    max: Number(st?.dpi_max) || 10000,
    step: Number(st?.dpi_step) || 100,
  };
}

function syncBloodyApplyButtonsState() {
  const connected = Boolean(state.bloodyStatus?.connected);
  const dpiBtn = $("btnApplyBloodyDpi");
  const pollBtn = $("btnApplyBloodyPolling");
  const hasPollingSelection =
    state.bloodyDraft?.pollingHz !== null &&
    state.bloodyDraft?.pollingHz !== undefined &&
    Number.isFinite(Number(state.bloodyDraft.pollingHz));
  if (dpiBtn) dpiBtn.disabled = !connected || reqCoord.isPending("bloody-dpi");
  if (pollBtn) pollBtn.disabled = !connected || !hasPollingSelection || reqCoord.isPending("bloody-polling");
}

function selectBloodyStageTab(nextIdx) {
  state.bloodyDraft.activeStage = nextIdx;
  state.bloodyDraft.dpiDirty = true;
  setInlineNotice($("bloodyDpiQuantizeNote"), "", "hidden");
  renderBloodyDpiControls();
}

function renderBloodyDpiControls() {
  const { min, max, step } = getBloodyBounds();
  const draft = state.bloodyDraft;
  const activeIdx = Math.max(0, Math.min(draft.stages.length - 1, draft.activeStage || 0));
  draft.activeStage = activeIdx;
  const activeDpi = quantizeDpiValue(draft.stages[activeIdx] ?? 1600, min, max, step);
  draft.stages[activeIdx] = activeDpi;

  const rangeNote = $("bloodyDpiRangeNote");
  if (rangeNote) rangeNote.textContent = t("bloody_dpi_range_note", { min, max, step });
  if ($("bloodyDpiMinLbl")) $("bloodyDpiMinLbl").textContent = String(min);
  if ($("bloodyDpiMidLbl")) $("bloodyDpiMidLbl").textContent = String(Math.round((min + max) / 2));
  if ($("bloodyDpiMaxLbl")) $("bloodyDpiMaxLbl").textContent = String(max);

  const countSel = $("bloodyStageCountSelect");
  if (countSel) countSel.value = String(draft.stages.length);

  renderDpiStageTabs($("bloodyStageTabs"), draft.stages, activeIdx, selectBloodyStageTab);

  const slider = $("bloodyDpiSlider");
  const input = $("bloodyDpiInput");
  if (slider) {
    slider.min = String(min);
    slider.max = String(max);
    slider.step = String(step);
    slider.value = String(activeDpi);
    updateRangeSliderFill(slider, activeDpi, min, max);
  }
  if (input) {
    input.min = String(min);
    input.max = String(max);
    input.step = String(step);
    input.value = String(activeDpi);
  }

  const supportedRates =
    Array.isArray(state.bloodyStatus?.supported_polling_rates) &&
    state.bloodyStatus.supported_polling_rates.length
      ? state.bloodyStatus.supported_polling_rates
      : [125, 250, 500, 1000];
  renderDynamicPollingPills($("bloodyPollingGroup"), supportedRates, draft.pollingHz, (hz) => {
    state.bloodyDraft.pollingHz = hz;
    state.bloodyDraft.pollingDirty = true;
    setRadioGroupActive($("bloodyPollingGroup"), hz);
    syncBloodyApplyButtonsState();
  });
  syncBloodyApplyButtonsState();
}

function renderBloodyUI(st, options = {}) {
  if (!st) return;
  state.bloodyStatus = st;
  const preserveDirty = Boolean(options.preserveDirty);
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

  const srcBadge = $("badgeBloodySettingsSource");
  if (srcBadge) {
    const isLive = Boolean(st.settings_read_live);
    srcBadge.textContent = isLive ? t("mouse_source_live") : t("mouse_source_estimated");
    srcBadge.classList.toggle("is-live", isLive);
  }

  if (st.brightness !== null && st.brightness !== undefined) {
    setActiveInGroup("bloodyBrightGroup", st.brightness);
    $("lblBloodyBright").textContent = `${[0, 33, 66, 100][st.brightness] ?? 100}%`;
  }

  const { min, max, step } = getBloodyBounds();
  const hasServerStages = Array.isArray(st.dpi_stages) && st.dpi_stages.length > 0;
  const serverStages = hasServerStages
    ? st.dpi_stages.slice(0, 5).map((v) => quantizeDpiValue(v, min, max, step))
    : [...DEFAULT_BLOODY_STAGES];
  const serverActive =
    typeof st.active_stage === "number" &&
    st.active_stage >= 0 &&
    st.active_stage < serverStages.length
      ? st.active_stage
      : 0;
  if (typeof st.current_dpi === "number") {
    const quantizedCurrent = quantizeDpiValue(st.current_dpi, min, max, step);
    if (!hasServerStages || serverStages[serverActive] !== quantizedCurrent) {
      serverStages[serverActive] = quantizedCurrent;
    }
  }
  const serverPolling = typeof st.polling_rate_hz === "number" ? st.polling_rate_hz : null;

  if (!preserveDirty || !state.bloodyDraft.dpiDirty || !state.bloodyDraft.initialized) {
    state.bloodyDraft.stages = serverStages;
    state.bloodyDraft.activeStage = serverActive;
    state.bloodyDraft.dpiDirty = false;
  }
  if (!preserveDirty || !state.bloodyDraft.pollingDirty || !state.bloodyDraft.initialized) {
    state.bloodyDraft.pollingHz = serverPolling;
    state.bloodyDraft.pollingDirty = false;
  }
  state.bloodyDraft.initialized = true;
  renderBloodyDpiControls();
}

async function loadBloodyStatus(options = {}) {
  lastBloodyPollAt = Date.now();
  try {
    const st = await invoke("get_bloody_status");
    renderBloodyUI(st, { preserveDirty: Boolean(options.preserveDirty) });
    setInlineNotice($("bloodyDpiErrorNotice"), "", "hidden");
    renderOverview();
    renderUnifiedDevicesInventory();
  } catch (err) {
    showToast(t("toast_bloody_error", { err }));
  }
}

$("btnRefreshBloody").addEventListener("click", () => loadBloodyStatus({ preserveDirty: false }));

document.querySelectorAll("#bloodyBrightGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const level = Number(btn.dataset.val);
    const pct = [0, 33, 66, 100][level] ?? 100;
    setActiveInGroup("bloodyBrightGroup", level);
    $("lblBloodyBright").textContent = `${pct}%`;
    try {
      await invoke("set_bloody_brightness", { level });
      if (state.bloodyStatus) state.bloodyStatus.brightness = level;
      renderOverview();
      showToast(t("toast_bloody_set", { pct }));
    } catch (err) {
      showToast(t("toast_bloody_error", { err }));
    }
  });
});

if ($("bloodyStageCountSelect")) {
  $("bloodyStageCountSelect").addEventListener("change", () => {
    const { min, max, step } = getBloodyBounds();
    const count = Math.max(1, Math.min(5, Number($("bloodyStageCountSelect").value) || 1));
    state.bloodyDraft.stages = resizeDpiStageList(state.bloodyDraft.stages, count, min, max, step);
    state.bloodyDraft.activeStage = Math.min(state.bloodyDraft.activeStage, count - 1);
    state.bloodyDraft.dpiDirty = true;
    setInlineNotice($("bloodyDpiQuantizeNote"), "", "hidden");
    renderBloodyDpiControls();
  });
}

bindDpiSliderAndInput({
  sliderId: "bloodyDpiSlider",
  inputId: "bloodyDpiInput",
  quantizeNoteId: "bloodyDpiQuantizeNote",
  getBounds: getBloodyBounds,
  getActiveDpi: () => state.bloodyDraft.stages[state.bloodyDraft.activeStage] ?? 1600,
  onDpiChange: (val) => {
    state.bloodyDraft.stages[state.bloodyDraft.activeStage] = val;
    state.bloodyDraft.dpiDirty = true;
    renderDpiStageTabs(
      $("bloodyStageTabs"),
      state.bloodyDraft.stages,
      state.bloodyDraft.activeStage,
      selectBloodyStageTab
    );
  },
});

wireRadioGroupKeyboard($("bloodyPollingGroup"), (hz) => {
  state.bloodyDraft.pollingHz = hz;
  state.bloodyDraft.pollingDirty = true;
  setRadioGroupActive($("bloodyPollingGroup"), hz);
  syncBloodyApplyButtonsState();
});

if ($("btnApplyBloodyDpi")) {
  $("btnApplyBloodyDpi").addEventListener("click", async () => {
    if (!state.bloodyStatus?.connected) return;
    const guard = reqCoord.begin("bloody-dpi", "apply_bloody_dpi", "bloody");
    if (!guard.allowed) return;
    setInlineNotice($("bloodyDpiErrorNotice"), "", "hidden");
    syncBloodyApplyButtonsState();
    try {
      const nextSt = await invoke("apply_bloody_dpi", {
        stages: [...state.bloodyDraft.stages],
        activeStage: state.bloodyDraft.activeStage,
        pollingRateHz: state.bloodyDraft.pollingHz ?? state.bloodyStatus.polling_rate_hz ?? null,
      });
      if (!reqCoord.isCurrent("bloody-dpi", guard.opSeq, "bloody", guard.generation)) return;
      reqCoord.complete(
        "bloody-dpi",
        guard.opSeq,
        "bloody",
        guard.generation,
        RequestState.verified("apply_bloody_dpi", "bloody", guard.opSeq, nextSt)
      );
      state.bloodyDraft.dpiDirty = false;
      state.bloodyDraft.pollingDirty = false;
      setInlineNotice($("bloodyDpiQuantizeNote"), "", "hidden");
      renderBloodyUI(nextSt);
      renderOverview();
      renderUnifiedDevicesInventory();
      const nextStStages = Array.isArray(nextSt?.dpi_stages) ? nextSt.dpi_stages : [];
      const nextStActive =
        typeof nextSt?.active_stage === "number" &&
        nextSt.active_stage >= 0 &&
        nextSt.active_stage < nextStStages.length
          ? nextSt.active_stage
          : 0;
      const appliedDpi =
        nextSt?.current_dpi ??
        (nextStStages.length ? nextStStages[nextStActive] : null) ??
        state.bloodyDraft.stages[state.bloodyDraft.activeStage];
      showToast(t("toast_bloody_dpi_applied", { dpi: appliedDpi }));
    } catch (err) {
      reqCoord.complete(
        "bloody-dpi",
        guard.opSeq,
        "bloody",
        guard.generation,
        RequestState.failed("apply_bloody_dpi", "bloody", guard.opSeq, String(err))
      );
      setInlineNotice($("bloodyDpiErrorNotice"), t("toast_bloody_error", { err }), "error");
    } finally {
      syncBloodyApplyButtonsState();
    }
  });
}

if ($("btnApplyBloodyPolling")) {
  $("btnApplyBloodyPolling").addEventListener("click", async () => {
    if (!state.bloodyStatus?.connected) return;
    const guard = reqCoord.begin("bloody-polling", "apply_bloody_polling", "bloody");
    if (!guard.allowed) return;
    setInlineNotice($("bloodyDpiErrorNotice"), "", "hidden");
    syncBloodyApplyButtonsState();
    try {
      const hz = Number(state.bloodyDraft.pollingHz) || 1000;
      const nextSt = await invoke("apply_bloody_polling", { hz });
      if (!reqCoord.isCurrent("bloody-polling", guard.opSeq, "bloody", guard.generation)) return;
      reqCoord.complete(
        "bloody-polling",
        guard.opSeq,
        "bloody",
        guard.generation,
        RequestState.verified("apply_bloody_polling", "bloody", guard.opSeq, nextSt)
      );
      state.bloodyDraft.pollingDirty = false;
      renderBloodyUI(nextSt, { preserveDirty: true });
      renderOverview();
      renderUnifiedDevicesInventory();
      showToast(
        t("toast_bloody_polling_applied", {
          hz: nextSt?.polling_rate_hz ?? hz,
        })
      );
    } catch (err) {
      reqCoord.complete(
        "bloody-polling",
        guard.opSeq,
        "bloody",
        guard.generation,
        RequestState.failed("apply_bloody_polling", "bloody", guard.opSeq, String(err))
      );
      setInlineNotice($("bloodyDpiErrorNotice"), t("toast_bloody_error", { err }), "error");
    } finally {
      syncBloodyApplyButtonsState();
    }
  });
}

// --- Universal Multi-Vendor Native Mice (#tab-native-mouse) ---
function isAttackSharkDuplicate(dev) {
  if (!state.presence?.mouse_connected || !dev) return false;
  const hay = `${dev.driver_id || ""} ${dev.vid_pid || ""} ${dev.model_name || ""}`.toLowerCase();
  return dev.driver_id === "attack_shark" || hay.includes("1d57:fa60") || hay.includes("attack shark");
}

function getNonBloodyConfigurableMice() {
  return (Array.isArray(state.configurableMice) ? state.configurableMice : []).filter(
    (d) => d && d.driver_id !== "bloody" && !isAttackSharkDuplicate(d)
  );
}

function getSelectedNativeMouse() {
  const list = getNonBloodyConfigurableMice();
  if (!list.length) return null;
  return list.find((d) => d.id === state.selectedNativeMouseId) || list[0];
}

function getNativeMouseBounds(dev = getSelectedNativeMouse()) {
  return {
    min: Number(dev?.dpi_min) || 100,
    max: Number(dev?.dpi_max) || 26000,
    step: Number(dev?.dpi_step) || 50,
  };
}

function syncNativeMouseDraftFromDevice(dev, options = {}) {
  if (!dev) {
    state.nativeMouseDraft = null;
    return;
  }
  const force = Boolean(options.force);
  const existing = state.nativeMouseDraft;
  if (!force && existing && existing.deviceId === dev.id && (existing.dpiDirty || existing.pollingDirty)) {
    return;
  }
  const { min, max, step } = getNativeMouseBounds(dev);
  const maxStages = Math.max(1, Number(dev.max_dpi_stages) || 1);
  const hasStages = Boolean(dev.supports_dpi_stages) && maxStages > 1;
  const rawStages =
    hasStages && Array.isArray(dev.dpi_stages) && dev.dpi_stages.length
      ? dev.dpi_stages.slice(0, maxStages)
      : [dev.current_dpi ?? DEFAULT_BLOODY_STAGES[0]];
  const stages = rawStages.map((v) => quantizeDpiValue(v, min, max, step));
  const activeStage =
    hasStages &&
    typeof dev.active_stage === "number" &&
    dev.active_stage >= 0 &&
    dev.active_stage < stages.length
      ? dev.active_stage
      : 0;
  const rates = Array.isArray(dev.supported_polling_rates) ? dev.supported_polling_rates : [];
  const pollingHz =
    typeof dev.polling_rate_hz === "number"
      ? dev.polling_rate_hz
      : rates.length
        ? rates[0]
        : 1000;
  state.nativeMouseDraft = {
    deviceId: dev.id,
    stages,
    activeStage,
    pollingHz,
    dpiDirty: false,
    pollingDirty: false,
  };
}

function applyConfigurableMiceList(list) {
  if (!Array.isArray(list)) return;
  const prevId = state.selectedNativeMouseId;
  state.configurableMice = list;
  const nonBloody = getNonBloodyConfigurableMice();
  if (prevId && !nonBloody.some((d) => d.id === prevId)) {
    reqCoord.bumpGeneration(`native-mouse:${prevId}`);
    state.selectedNativeMouseId = nonBloody[0]?.id || null;
  } else if (!prevId && nonBloody.length) {
    state.selectedNativeMouseId = nonBloody[0].id;
  } else if (!nonBloody.length) {
    state.selectedNativeMouseId = null;
  }
  syncNativeMouseDraftFromDevice(getSelectedNativeMouse());
}

function syncNativeMouseApplyButtonsState(dev = getSelectedNativeMouse()) {
  const dpiBtn = $("btnNmApplyDpi");
  const pollBtn = $("btnNmApplyPolling");
  const hasDev = Boolean(dev);
  if (dpiBtn) dpiBtn.disabled = !hasDev || !dev.supports_dpi || reqCoord.isPending("native-mouse-dpi");
  if (pollBtn) {
    pollBtn.disabled =
      !hasDev || !dev.supports_polling_rate || reqCoord.isPending("native-mouse-polling");
  }
}

function renderNativeMouseDpiControls(dev) {
  const draft = state.nativeMouseDraft;
  if (!dev || !draft) return;
  const { min, max, step } = getNativeMouseBounds(dev);
  const maxStages = Math.max(1, Number(dev.max_dpi_stages) || 1);
  const showStages = Boolean(dev.supports_dpi_stages) && maxStages > 1;

  if ($("nmDpiRangeNote")) {
    $("nmDpiRangeNote").textContent = t("bloody_dpi_range_note", { min, max, step });
  }
  if ($("nmDpiMinLbl")) $("nmDpiMinLbl").textContent = String(min);
  if ($("nmDpiMidLbl")) $("nmDpiMidLbl").textContent = String(Math.round((min + max) / 2));
  if ($("nmDpiMaxLbl")) $("nmDpiMaxLbl").textContent = String(max);

  const stagesRow = $("nmStagesRow");
  if (stagesRow) stagesRow.classList.toggle("hidden", !showStages);

  if (showStages) {
    const countSel = $("nmStageCountSelect");
    if (countSel) {
      const frag = document.createDocumentFragment();
      for (let i = 1; i <= maxStages; i++) {
        const opt = document.createElement("option");
        opt.value = String(i);
        opt.textContent = String(i);
        frag.appendChild(opt);
      }
      countSel.replaceChildren(frag);
      countSel.value = String(Math.min(maxStages, draft.stages.length));
    }
    draft.activeStage = Math.max(0, Math.min(draft.stages.length - 1, draft.activeStage || 0));
    renderDpiStageTabs($("nmStageTabs"), draft.stages, draft.activeStage, (nextIdx) => {
      state.nativeMouseDraft.activeStage = nextIdx;
      setInlineNotice($("nmDpiQuantizeNote"), "", "hidden");
      renderNativeMouseDpiControls(getSelectedNativeMouse());
    });
  } else {
    draft.activeStage = 0;
  }

  const activeDpi = quantizeDpiValue(draft.stages[draft.activeStage] ?? dev.current_dpi ?? 1600, min, max, step);
  draft.stages[draft.activeStage] = activeDpi;

  const slider = $("nmDpiSlider");
  const input = $("nmDpiInput");
  if (slider) {
    slider.min = String(min);
    slider.max = String(max);
    slider.step = String(step);
    slider.value = String(activeDpi);
    updateRangeSliderFill(slider, activeDpi, min, max);
  }
  if (input) {
    input.min = String(min);
    input.max = String(max);
    input.step = String(step);
    input.value = String(activeDpi);
  }
}

function renderNativeMouseUI() {
  const nonBloody = getNonBloodyConfigurableMice();
  const dev = getSelectedNativeMouse();
  if (dev) {
    state.selectedNativeMouseId = dev.id;
    syncNativeMouseDraftFromDevice(dev);
  }

  const selectWrap = $("nmDeviceSelectWrap");
  const selectEl = $("nmDeviceSelect");
  if (selectWrap && selectEl) {
    selectWrap.classList.toggle("hidden", nonBloody.length <= 1);
    const frag = document.createDocumentFragment();
    nonBloody.forEach((d) => {
      const opt = document.createElement("option");
      opt.value = d.id;
      opt.textContent = d.brand ? `${d.brand} · ${d.model_name}` : d.model_name;
      frag.appendChild(opt);
    });
    selectEl.replaceChildren(frag);
    if (dev) selectEl.value = dev.id;
  }

  const emptyEl = $("nmEmptyState");
  const dpiCard = $("nmDpiCard");
  const pollCard = $("nmPollingCard");
  const srcBadge = $("badgeNmSource");

  if (!dev) {
    if ($("nmModelTitle")) $("nmModelTitle").textContent = t("nm_page_title_default");
    if ($("nmVidPidTag")) {
      $("nmVidPidTag").textContent = "—";
      $("nmVidPidTag").classList.add("hidden");
    }
    if ($("nmTransportBadge")) {
      $("nmTransportBadge").textContent = t("nm_subtitle_empty");
      $("nmTransportBadge").classList.remove("online");
    }
    if (srcBadge) srcBadge.classList.add("hidden");
    if (emptyEl) emptyEl.classList.remove("hidden");
    if (dpiCard) dpiCard.classList.add("hidden");
    if (pollCard) pollCard.classList.add("hidden");
    syncNativeMouseApplyButtonsState(null);
    return;
  }

  if (emptyEl) emptyEl.classList.add("hidden");
  if ($("nmModelTitle")) {
    $("nmModelTitle").textContent =
      dev.brand && !String(dev.model_name || "").toLowerCase().startsWith(dev.brand.toLowerCase())
        ? `${dev.brand} ${dev.model_name}`
        : dev.model_name || dev.brand || t("nm_page_title_default");
  }
  if ($("nmVidPidTag")) {
    $("nmVidPidTag").textContent = dev.vid_pid || "—";
    $("nmVidPidTag").classList.toggle("hidden", !dev.vid_pid);
  }
  if ($("nmTransportBadge")) {
    const parts = [dev.brand, dev.transport].filter(Boolean);
    $("nmTransportBadge").textContent = parts.join(" · ") || t("ov_stat_connected");
    $("nmTransportBadge").classList.add("online");
  }
  if (srcBadge) {
    const isLive = Boolean(dev.settings_read_live);
    srcBadge.textContent = isLive ? t("mouse_source_live") : t("mouse_source_session");
    srcBadge.classList.toggle("is-live", isLive);
    srcBadge.classList.remove("hidden");
  }

  if (dpiCard) {
    dpiCard.classList.toggle("hidden", !dev.supports_dpi);
    if (dev.supports_dpi) {
      renderNativeMouseDpiControls(dev);
    }
  }

  const rates = Array.isArray(dev.supported_polling_rates) ? dev.supported_polling_rates : [];
  const showPolling = Boolean(dev.supports_polling_rate) && rates.length > 0;
  if (pollCard) {
    pollCard.classList.toggle("hidden", !showPolling);
    if (showPolling) {
      renderDynamicPollingPills(
        $("nmPollingGroup"),
        rates,
        state.nativeMouseDraft?.pollingHz ?? dev.polling_rate_hz ?? rates[0],
        (hz) => {
          if (state.nativeMouseDraft) {
            state.nativeMouseDraft.pollingHz = hz;
            state.nativeMouseDraft.pollingDirty = true;
          }
          setRadioGroupActive($("nmPollingGroup"), hz);
        }
      );
    }
  }

  syncNativeMouseApplyButtonsState(dev);
}

async function loadConfigurableMice(options = {}) {
  const list = await safeInvoke("list_configurable_mice", undefined, null);
  if (!Array.isArray(list)) {
    if (!options.silent) renderNativeMouseUI();
    return null;
  }
  applyConfigurableMiceList(list);
  renderNativeMouseUI();
  renderOverview();
  renderUnifiedDevicesInventory();
  renderSectionHeader();
  return list;
}

if ($("nmDeviceSelect")) {
  $("nmDeviceSelect").addEventListener("change", () => {
    state.selectedNativeMouseId = $("nmDeviceSelect").value || null;
    syncNativeMouseDraftFromDevice(getSelectedNativeMouse(), { force: true });
    setInlineNotice($("nmDpiQuantizeNote"), "", "hidden");
    setInlineNotice($("nmStatusNotice"), "", "hidden");
    renderNativeMouseUI();
  });
}

if ($("btnNmRefresh")) {
  $("btnNmRefresh").addEventListener("click", async () => {
    setInlineNotice($("nmStatusNotice"), "", "hidden");
    await loadConfigurableMice();
  });
}

if ($("nmStageCountSelect")) {
  $("nmStageCountSelect").addEventListener("change", () => {
    const dev = getSelectedNativeMouse();
    if (!dev || !state.nativeMouseDraft) return;
    const { min, max, step } = getNativeMouseBounds(dev);
    const maxStages = Math.max(1, Number(dev.max_dpi_stages) || 1);
    const count = Math.max(1, Math.min(maxStages, Number($("nmStageCountSelect").value) || 1));
    state.nativeMouseDraft.stages = resizeDpiStageList(
      state.nativeMouseDraft.stages,
      count,
      min,
      max,
      step
    );
    state.nativeMouseDraft.activeStage = Math.min(state.nativeMouseDraft.activeStage, count - 1);
    state.nativeMouseDraft.dpiDirty = true;
    setInlineNotice($("nmDpiQuantizeNote"), "", "hidden");
    renderNativeMouseDpiControls(dev);
  });
}

bindDpiSliderAndInput({
  sliderId: "nmDpiSlider",
  inputId: "nmDpiInput",
  quantizeNoteId: "nmDpiQuantizeNote",
  getBounds: () => getNativeMouseBounds(getSelectedNativeMouse()),
  getActiveDpi: () => state.nativeMouseDraft?.stages?.[state.nativeMouseDraft.activeStage] ?? 1600,
  onDpiChange: (val) => {
    const dev = getSelectedNativeMouse();
    if (!dev || !state.nativeMouseDraft) return;
    state.nativeMouseDraft.stages[state.nativeMouseDraft.activeStage] = val;
    state.nativeMouseDraft.dpiDirty = true;
    if (dev.supports_dpi_stages && Number(dev.max_dpi_stages) > 1) {
      renderDpiStageTabs(
        $("nmStageTabs"),
        state.nativeMouseDraft.stages,
        state.nativeMouseDraft.activeStage,
        (nextIdx) => {
          state.nativeMouseDraft.activeStage = nextIdx;
          setInlineNotice($("nmDpiQuantizeNote"), "", "hidden");
          renderNativeMouseDpiControls(getSelectedNativeMouse());
        }
      );
    }
  },
});

wireRadioGroupKeyboard($("nmPollingGroup"), (hz) => {
  if (state.nativeMouseDraft) {
    state.nativeMouseDraft.pollingHz = hz;
    state.nativeMouseDraft.pollingDirty = true;
  }
  setRadioGroupActive($("nmPollingGroup"), hz);
});

async function applyNativeMouseDpiFromForm() {
  const dev = getSelectedNativeMouse();
  if (!dev || !dev.supports_dpi || !state.nativeMouseDraft) return false;
  const targetKey = `native-mouse:${dev.id}`;
  const guard = reqCoord.begin("native-mouse-dpi", "apply_native_mouse_dpi", targetKey);
  if (!guard.allowed) return false;
  setInlineNotice($("nmStatusNotice"), "", "hidden");
  syncNativeMouseApplyButtonsState(dev);
  try {
    const hasStages = Boolean(dev.supports_dpi_stages) && Number(dev.max_dpi_stages) > 1;
    const dpiVal = Number(state.nativeMouseDraft.stages[state.nativeMouseDraft.activeStage]) || 1600;
    const updated = await invoke("apply_native_mouse_dpi", {
      deviceId: dev.id,
      dpi: dpiVal,
      stages: hasStages ? [...state.nativeMouseDraft.stages] : null,
      activeStage: hasStages ? state.nativeMouseDraft.activeStage : null,
    });
    if (!reqCoord.isCurrent("native-mouse-dpi", guard.opSeq, targetKey, guard.generation)) {
      return false;
    }
    reqCoord.complete(
      "native-mouse-dpi",
      guard.opSeq,
      targetKey,
      guard.generation,
      RequestState.verified("apply_native_mouse_dpi", targetKey, guard.opSeq, updated)
    );
    if (updated && updated.id) {
      state.configurableMice = state.configurableMice.map((m) =>
        m.id === updated.id ? updated : m
      );
      state.selectedNativeMouseId = updated.id;
    }
    if (state.nativeMouseDraft) state.nativeMouseDraft.dpiDirty = false;
    syncNativeMouseDraftFromDevice(getSelectedNativeMouse(), { force: true });
    setInlineNotice($("nmDpiQuantizeNote"), "", "hidden");
    renderNativeMouseUI();
    renderOverview();
    renderUnifiedDevicesInventory();
    const appliedDpi = updated?.current_dpi ?? dpiVal;
    const msg = t("nm_dpi_applied_ok", {
      name: updated?.model_name || dev.model_name,
      dpi: appliedDpi,
    });
    setInlineNotice($("nmStatusNotice"), msg, "ok");
    showToast(msg);
    return true;
  } catch (err) {
    reqCoord.complete(
      "native-mouse-dpi",
      guard.opSeq,
      targetKey,
      guard.generation,
      RequestState.failed("apply_native_mouse_dpi", targetKey, guard.opSeq, String(err))
    );
    setInlineNotice($("nmStatusNotice"), t("nm_apply_error", { op: "DPI", err }), "error");
    return false;
  } finally {
    syncNativeMouseApplyButtonsState(getSelectedNativeMouse());
  }
}

async function applyNativeMousePollingFromForm() {
  const dev = getSelectedNativeMouse();
  if (!dev || !dev.supports_polling_rate || !state.nativeMouseDraft) return false;
  const targetKey = `native-mouse:${dev.id}`;
  const guard = reqCoord.begin("native-mouse-polling", "apply_native_mouse_polling", targetKey);
  if (!guard.allowed) return false;
  setInlineNotice($("nmStatusNotice"), "", "hidden");
  syncNativeMouseApplyButtonsState(dev);
  try {
    const hz = Number(state.nativeMouseDraft.pollingHz) || 1000;
    const updated = await invoke("apply_native_mouse_polling", {
      deviceId: dev.id,
      hz,
    });
    if (!reqCoord.isCurrent("native-mouse-polling", guard.opSeq, targetKey, guard.generation)) {
      return false;
    }
    reqCoord.complete(
      "native-mouse-polling",
      guard.opSeq,
      targetKey,
      guard.generation,
      RequestState.verified("apply_native_mouse_polling", targetKey, guard.opSeq, updated)
    );
    if (updated && updated.id) {
      state.configurableMice = state.configurableMice.map((m) =>
        m.id === updated.id ? updated : m
      );
      state.selectedNativeMouseId = updated.id;
    }
    if (state.nativeMouseDraft) state.nativeMouseDraft.pollingDirty = false;
    syncNativeMouseDraftFromDevice(getSelectedNativeMouse(), { force: true });
    renderNativeMouseUI();
    renderOverview();
    renderUnifiedDevicesInventory();
    const appliedHz = updated?.polling_rate_hz ?? hz;
    const msg = t("nm_polling_applied_ok", {
      name: updated?.model_name || dev.model_name,
      hz: appliedHz,
    });
    setInlineNotice($("nmStatusNotice"), msg, "ok");
    showToast(msg);
    return true;
  } catch (err) {
    reqCoord.complete(
      "native-mouse-polling",
      guard.opSeq,
      targetKey,
      guard.generation,
      RequestState.failed("apply_native_mouse_polling", targetKey, guard.opSeq, String(err))
    );
    setInlineNotice($("nmStatusNotice"), t("nm_apply_error", { op: t("nm_polling_cap"), err }), "error");
    return false;
  } finally {
    syncNativeMouseApplyButtonsState(getSelectedNativeMouse());
  }
}

if ($("btnNmApplyDpi")) {
  $("btnNmApplyDpi").addEventListener("click", applyNativeMouseDpiFromForm);
}
if ($("btnNmApplyPolling")) {
  $("btnNmApplyPolling").addEventListener("click", applyNativeMousePollingFromForm);
}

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
    isAppVisible() &&
    windowFocused;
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

  const filteredList = list.filter((dev) => {
    const isControllable =
      dev.support === "native_rgb" ||
      dev.support === "native_mouse" ||
      dev.support === "native_battery" ||
      (dev.support === "windows_native" &&
        state.capabilities?.pointerSettings?.kind === "writable" &&
        dev.category === "mouse");
    if (state.devicesFilter === "controllable" && !isControllable) return false;
    if (state.devicesFilter === "info" && isControllable) return false;
    const q = String(state.devicesSearch || "").trim().toLowerCase();
    if (q) {
      const hay = `${dev.name || ""} ${dev.manufacturer || ""} ${dev.vid_pid || ""} ${dev.detail || ""}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  if (!filteredList.length) {
    grid.replaceChildren();
    empty.classList.remove("hidden");
    return;
  }

  empty.classList.add("hidden");
  const frag = document.createDocumentFragment();
  filteredList.forEach((dev) => {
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

    const routeTarget = resolvePeripheralRoute(dev);
    if (CONTROL_CENTER_ENABLED && (routeTarget || dev.vid_pid || dev.detail)) {
      const footer = document.createElement("div");
      footer.className = "inline-form wrap-row";
      if (routeTarget) {
        const cfgBtn = document.createElement("button");
        cfgBtn.type = "button";
        cfgBtn.className = "cc-btn cc-btn-outline cc-btn-sm";
        cfgBtn.textContent = t("cc_configure_btn");
        cfgBtn.setAttribute("aria-label", `${t("cc_configure_btn")} ${nameEl.textContent}`);
        cfgBtn.addEventListener("click", () => {
          if (routeTarget === "devices/native-mouse" && dev.vid_pid) {
            const vp = String(dev.vid_pid).toLowerCase();
            const match = getNonBloodyConfigurableMice().find(
              (m) => m.vid_pid && m.vid_pid.toLowerCase() === vp
            );
            if (match) {
              state.selectedNativeMouseId = match.id;
              syncNativeMouseDraftFromDevice(match, { force: true });
            }
          }
          navigateRoute(routeTarget);
        });
        footer.appendChild(cfgBtn);
      }
      if (dev.vid_pid || dev.manufacturer || dev.detail) {
        const detailsEl = document.createElement("details");
        detailsEl.className = "cc-details";
        const sumEl = document.createElement("summary");
        sumEl.textContent = t("devices_tech_summary");
        const kv = document.createElement("div");
        kv.className = "cc-details-kv";
        const s1 = document.createElement("span");
        s1.textContent = `${t("devices_driver_label")}: ${t(supMeta.key)}`;
        const s2 = document.createElement("span");
        s2.textContent = `${t("devices_vidpid_label")}: ${dev.vid_pid || "—"}`;
        kv.append(s1, s2);
        detailsEl.append(sumEl, kv);
        footer.appendChild(detailsEl);
      }
      card.appendChild(footer);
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
      const guard = reqCoord.begin("native-rgb", "apply_native_rgb", dev.id);
      if (!guard.allowed) {
        showToast(t("tuf_status_sync_blocked"));
        return;
      }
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
        if (!reqCoord.isCurrent("native-rgb", guard.opSeq, dev.id, guard.generation)) return;
        reqCoord.complete(
          "native-rgb",
          guard.opSeq,
          dev.id,
          guard.generation,
          RequestState.accepted("apply_native_rgb", dev.id, guard.opSeq)
        );
        showToast(t("toast_native_rgb_applied", { name: modelName }));
      } catch (err) {
        reqCoord.complete(
          "native-rgb",
          guard.opSeq,
          dev.id,
          guard.generation,
          RequestState.failed("apply_native_rgb", dev.id, guard.opSeq, String(err))
        );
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
    const [peripheralsRes, nativeRgbRes, miceRes] = await Promise.allSettled([
      invoke("scan_connected_peripherals"),
      invoke("scan_native_rgb_devices"),
      safeInvoke("list_configurable_mice", undefined, null),
    ]);

    if (miceRes.status === "fulfilled" && Array.isArray(miceRes.value)) {
      applyConfigurableMiceList(miceRes.value);
      renderNativeMouseUI();
    }

    if (peripheralsRes.status === "fulfilled") {
      state.overviewErrors.peripherals = null;
      if (statusText) statusText.classList.add("hidden");
      renderConnectedPeripherals(peripheralsRes.value);
    } else {
      state.overviewErrors.peripherals = String(peripheralsRes.reason);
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
    renderOverview();
    renderUnifiedDevicesInventory();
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
  const deviceList = Array.isArray(devices) ? devices : [];
  const savedId = state.preferredHeadsetId || "";
  const frag = document.createDocumentFragment();

  const autoOpt = document.createElement("option");
  autoOpt.value = "";
  autoOpt.textContent = t("preferred_headset_auto");
  frag.appendChild(autoOpt);

  const outputs = deviceList.filter((d) => d.kind === "output");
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

function showAudioOutputError(msg) {
  ["audioOutputError", "ovAudioOutputError"].forEach((id) => {
    const el = $(id);
    if (!el) return;
    if (msg) {
      el.textContent = msg;
      el.classList.remove("hidden");
    } else {
      el.textContent = "";
      el.classList.add("hidden");
    }
  });
}

async function setDefaultAudioOutput(deviceId) {
  const target = (state.audioDevices || []).find(
    (d) => d.id === deviceId && d.kind === "output"
  );
  if (!target) {
    const msg = t("audio_output_missing_err");
    showAudioOutputError(msg);
    showAlert(msg);
    await loadAudioDevices();
    return false;
  }

  const guard = reqCoord.begin("audio-output", "set_default_audio_output", "audio");
  if (!guard.allowed) return false;
  showAudioOutputError("");
  try {
    await invoke("set_default_audio_output", { deviceId });
    reqCoord.complete(
      "audio-output",
      guard.opSeq,
      "audio",
      guard.generation,
      RequestState.accepted("set_default_audio_output", "audio", guard.opSeq)
    );
    await loadAudioDevices();
    showToast(t("toast_audio_default_set", { name: target.name }));
    return true;
  } catch (err) {
    reqCoord.complete(
      "audio-output",
      guard.opSeq,
      "audio",
      guard.generation,
      RequestState.failed("set_default_audio_output", "audio", guard.opSeq, String(err))
    );
    const errMsg = t("toast_audio_error", { err });
    showAudioOutputError(errMsg);
    showAlert(errMsg);
    await loadAudioDevices();
    return false;
  }
}

function renderAudioDevices(devices) {
  const outList = $("audioOutputsList");
  const inList = $("audioInputsList");
  if (!outList || !inList) return;
  const deviceList = Array.isArray(devices) ? devices : [];
  const outFrag = document.createDocumentFragment();
  const inFrag = document.createDocumentFragment();
  const canSwitchOutput = state.capabilities?.audioOutputSwitch?.kind === "writable";

  deviceList.forEach((dev) => {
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
    } else if (dev.kind === "output" && canSwitchOutput) {
      const setDefBtn = document.createElement("button");
      setDefBtn.type = "button";
      setDefBtn.className = "f-btn ghost audio-set-default-btn";
      setDefBtn.textContent = t("audio_set_default_btn");
      setDefBtn.setAttribute("aria-label", t("audio_set_default_aria", { name: dev.name }));
      setDefBtn.addEventListener("click", async () => {
        setDefBtn.disabled = true;
        try {
          await setDefaultAudioOutput(dev.id);
        } finally {
          setDefBtn.disabled = false;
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
    const raw = await invoke("list_audio_devices");
    const devices = Array.isArray(raw) ? raw : [];
    state.audioDevices = devices;
    state.overviewErrors.audio = null;
    renderAudioDevices(devices);
    renderPreferredHeadsetOptions(devices);
    populateGameRuleAudioOutputs();
    renderOverview();
    renderUnifiedDevicesInventory();
  } catch (err) {
    state.overviewErrors.audio = String(err);
    showToast(t("toast_audio_error", { err }));
  }
}

async function refreshHeadsetBatterySilent() {
  try {
    renderHeadsetBattery(await invoke("get_headset_battery"));
  } catch (_) {}
}

function getMouseBatteryStateLabel(stateName) {
  if (stateName === "charging") return t("mouse_batt_charging");
  if (stateName === "full") return t("mouse_batt_full");
  return t("mouse_batt_discharging");
}

function getMouseBatteryColor(percent) {
  if (percent <= 20) return "var(--danger)";
  if (percent <= 45) return "var(--fusion)";
  return "var(--ok)";
}

function renderMouseBattery(info) {
  if (!info) return;
  state.mouseBattery = info;
  const badge = $("badgeBattery");
  const detail = $("mouseBattDetail");
  const stEl = $("mouseBattState");

  if (info.percent !== null && info.percent !== undefined) {
    const isChg = info.state === "charging";
    const chg = isChg ? " ⚡" : "";
    const stateLabel = getMouseBatteryStateLabel(info.state);
    const color = getMouseBatteryColor(info.percent);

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
  const tasks = [
    loadAudioDevices(),
    refreshMicMuteStatus(),
    refreshHeadsetBatterySilent(),
  ];
  if (state.capabilities?.perAppMixer?.kind === "writable") {
    tasks.push(loadAppAudioSessions());
  }
  Promise.allSettled(tasks);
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
  const isStale = Boolean(state.openrgb?.stale);

  $("dotOpenRgb").classList.toggle("online", Boolean(status.connected) && !isStale);
  $("badgeOpenRgb").textContent = status.connected ? status.message : t("openrgb_disconnected");
  $("badgeOpenRgb").classList.toggle("online", Boolean(status.connected) && !isStale);

  const staleNotice = $("openrgbStaleNotice");
  if (staleNotice) {
    staleNotice.classList.toggle("hidden", !isStale);
  }

  const list = $("openrgbList");
  if (!status.devices || status.devices.length === 0) {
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
    solidBtn.disabled = isStale || !status.connected;
    const splitBtn = document.createElement("button");
    splitBtn.type = "button";
    splitBtn.className = "f-btn primary";
    splitBtn.textContent = t("openrgb_split_btn");
    splitBtn.disabled = isStale || !status.connected;
    actions.append(solidBtn, splitBtn);
    head.append(title, actions);
    row.appendChild(head);

    solidBtn.addEventListener("click", async () => {
      if (state.openrgb?.stale) return;
      const guard = reqCoord.begin("openrgb", "set_openrgb_color", "openrgb");
      if (!guard.allowed) {
        showToast(t("tuf_status_sync_blocked"));
        return;
      }
      try {
        const kb = getTufStudioKb();
        await invoke("set_openrgb_color", {
          host,
          port,
          deviceIndex: dev.index,
          ledCount: dev.led_count,
          color: kb.color,
        });
        reqCoord.complete(
          "openrgb",
          guard.opSeq,
          "openrgb",
          guard.generation,
          RequestState.accepted("set_openrgb_color", "openrgb", guard.opSeq)
        );
        showToast(t("toast_openrgb_applied", { name: dev.name }));
      } catch (err) {
        reqCoord.complete(
          "openrgb",
          guard.opSeq,
          "openrgb",
          guard.generation,
          RequestState.failed("set_openrgb_color", "openrgb", guard.opSeq, String(err))
        );
        state.openrgb.stale = true;
        state.openrgb.connected = false;
        renderOpenRgbUI(state.openrgb);
        showToast(t("toast_openrgb_error", { err }));
      }
    });
    splitBtn.addEventListener("click", async () => {
      if (state.openrgb?.stale) return;
      const guard = reqCoord.begin("openrgb", "set_openrgb_split_color", "openrgb");
      if (!guard.allowed) {
        showToast(t("tuf_status_sync_blocked"));
        return;
      }
      try {
        const kb = getTufStudioKb();
        await invoke("set_openrgb_split_color", {
          host,
          port,
          deviceIndex: dev.index,
          ledCount: dev.led_count,
          color1: kb.color,
          color2: kb.color2,
        });
        reqCoord.complete(
          "openrgb",
          guard.opSeq,
          "openrgb",
          guard.generation,
          RequestState.accepted("set_openrgb_split_color", "openrgb", guard.opSeq)
        );
        showToast(t("toast_openrgb_split", { name: dev.name }));
      } catch (err) {
        reqCoord.complete(
          "openrgb",
          guard.opSeq,
          "openrgb",
          guard.generation,
          RequestState.failed("set_openrgb_split_color", "openrgb", guard.opSeq, String(err))
        );
        state.openrgb.stale = true;
        state.openrgb.connected = false;
        renderOpenRgbUI(state.openrgb);
        showToast(t("toast_openrgb_error", { err }));
      }
    });
    frag.appendChild(row);
  });
  list.replaceChildren(frag);
}

function markOpenRgbStaleOnAddressEdit() {
  const host = $("openrgbHost").value.trim() || "127.0.0.1";
  const port = Number($("openrgbPort").value) || 6742;
  const curKey = `${host}:${port}`;
  const hadDevices = Boolean(state.openrgb?.devices?.length || state.openrgb?.connected);
  if (
    (state.openrgb?.lastScannedHostPort && curKey !== state.openrgb.lastScannedHostPort) ||
    hadDevices
  ) {
    state.openrgb.stale = curKey !== state.openrgb.lastScannedHostPort;
    renderOpenRgbUI(state.openrgb);
  }
}

$("openrgbHost").addEventListener("input", markOpenRgbStaleOnAddressEdit);
$("openrgbPort").addEventListener("input", markOpenRgbStaleOnAddressEdit);

async function scanOpenRgb() {
  const host = $("openrgbHost").value.trim() || "127.0.0.1";
  const port = Number($("openrgbPort").value) || 6742;
  reqCoord.bumpGeneration("openrgb");
  try {
    const status = await invoke("scan_openrgb", { host, port });
    const connected = Boolean(status && status.connected);
    state.openrgb = {
      ...status,
      host,
      port,
      stale: !connected,
      lastScannedHostPort: connected ? `${host}:${port}` : state.openrgb?.lastScannedHostPort || "",
    };
    renderOpenRgbUI(state.openrgb);
  } catch (err) {
    state.openrgb = {
      ...(state.openrgb || {}),
      host,
      port,
      connected: false,
      stale: true,
      message: String(err),
    };
    renderOpenRgbUI(state.openrgb);
    showToast(t("toast_openrgb_error", { err }));
  }
}

$("btnScanOpenRgb").addEventListener("click", scanOpenRgb);

$("btnSyncAll").addEventListener("click", () => {
  openSyncDialog({ triggerId: "btnSyncAll", source: "topbar" });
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
    showAlert(t("toast_hotkey_error", { err }));
  }
}

function getHotkeyRowStateClass(isRegistered, isConflict) {
  if (isRegistered) return "is-active";
  if (isConflict) return "is-conflict";
  return "";
}

function getHotkeyStateLabel(isDisabled, isRegistered) {
  if (isDisabled) return t("hotkey_disabled");
  if (isRegistered) return t("hotkey_active");
  return t("hotkey_conflict");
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
    const rowStateClass = getHotkeyRowStateClass(isRegistered, isConflict);
    row.className = rowStateClass ? `hotkey-editor-row ${rowStateClass}` : "hotkey-editor-row";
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
    stateSpan.textContent = getHotkeyStateLabel(isDisabled, isRegistered);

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

$("btnResetHotkeys").addEventListener("click", () => {
  state.recordingHotkeyAction = null;
  renderHotkeyStatus(state.hotkeyStatus);
  openConfirmActionDialog({
    triggerId: "btnResetHotkeys",
    title: t("hotkey_reset_confirm_title"),
    desc: t("hotkey_reset_confirm_desc"),
    proceedLabel: t("hotkey_reset_confirm_btn"),
    onProceed: async () => {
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
        showAlert(t("toast_hotkey_error", { err }));
      }
    },
  });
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
  const prev = state.presence || {};
  const prevGpOn = Boolean(prev.gamepad_connected);
  const nextGpOn =
    typeof presence.gamepad_connected === "boolean"
      ? presence.gamepad_connected
      : prevGpOn;
  const nextGpCount =
    typeof presence.gamepad_count === "number"
      ? presence.gamepad_count
      : prev.gamepad_count || 0;

  const prevTufOn = Boolean(prev.tuf_connected);
  const prevMouseOn = Boolean(prev.mouse_connected);
  if (prevTufOn !== Boolean(presence.tuf_connected)) {
    reqCoord.bumpGeneration("tuf");
  }
  if (prevMouseOn !== Boolean(presence.mouse_connected)) {
    reqCoord.bumpGeneration("mouse");
    reqCoord.bumpGeneration("mouse-dpi");
    reqCoord.bumpGeneration("mouse-polling");
    reqCoord.bumpGeneration("mouse-lighting");
    reqCoord.bumpGeneration("mouse-buttons");
  }
  if (Boolean(prev.motospeed_connected) !== Boolean(presence.motospeed_connected)) {
    reqCoord.bumpGeneration("motospeed");
  }
  if (Boolean(prev.bloody_connected) !== Boolean(presence.bloody_connected)) {
    reqCoord.bumpGeneration("bloody");
    reqCoord.bumpGeneration("bloody-dpi");
    reqCoord.bumpGeneration("bloody-polling");
    if (presence.bloody_connected) {
      loadBloodyStatus({ preserveDirty: false }).catch(() => {});
    } else {
      state.bloodyDraft.dpiDirty = false;
      state.bloodyDraft.pollingDirty = false;
      state.bloodyDraft.initialized = false;
      if (state.bloodyStatus) {
        state.bloodyStatus.connected = false;
        $("badgeBloody").textContent = t("bloody_disconnected");
        $("badgeBloody").classList.remove("online");
      }
      syncBloodyApplyButtonsState();
    }
  }

  state.presence = {
    ...presence,
    gamepad_connected: nextGpOn,
    gamepad_count: nextGpCount,
  };

  if (prevTufOn !== Boolean(presence.tuf_connected)) {
    renderTufApplyBar();
  }
  if (prevMouseOn && !presence.mouse_connected && state.mouse) {
    state.mouse.connected = false;
    $("badgeMouse").textContent = t("mouse_disconnected");
    $("badgeMouse").classList.remove("online");
  }
  if (!prevMouseOn && presence.mouse_connected) {
    loadAttackSharkStatus(true);
  }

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

  // Hide duplicate generic mouse tile when only A4Tech Bloody is connected
  syncMouseTileUI();

  $("dotMotospeed").classList.toggle("online", motoOn);
  const motoName = state.presence.motospeed_model || t("moto_tile_default");
  $("lblMotospeedTile").textContent = motoName;
  $("lblMotospeedTile").title = motoName;
  const hideMoto = state.hideDisconnected && !motoOn;
  $("navMotospeed").classList.toggle("hidden", hideMoto);
  if (!CONTROL_CENTER_ENABLED && hideMoto && $("panel-motospeed").classList.contains("active")) {
    setActiveTab(chooseFallbackDeviceTab({ tufOn, mbOn, motoOn, mouseOn, bloodyOn }));
  }

  $("dotBloody").classList.toggle("online", bloodyOn);
  const hideBloody = state.hideDisconnected && !bloodyOn;
  $("tileBloody").classList.toggle("hidden", hideBloody);
  if (!CONTROL_CENTER_ENABLED && hideBloody && $("tab-bloody").classList.contains("active")) {
    setActiveTab(chooseFallbackDeviceTab({ tufOn, mbOn, motoOn, mouseOn, bloodyOn }));
  }

  const headsetOn = Boolean(
    state.presence.headset_name || (state.headsetBattery && state.headsetBattery.detected)
  );
  $("dotAudio").classList.toggle("online", headsetOn);
  $("tileAudio").classList.toggle("hidden", !headsetOn);
  if (!CONTROL_CENTER_ENABLED && !headsetOn && $("tab-audio").classList.contains("active")) {
    setActiveTab(chooseFallbackDeviceTab({ tufOn, mbOn, motoOn, mouseOn, bloodyOn }));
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

  renderOverview();
  renderUnifiedDevicesInventory();
  renderSectionHeader();
  notifySyncDialogIfPresenceChanged();
}

function chooseFallbackDeviceTab({ tufOn, mbOn, motoOn, mouseOn, bloodyOn }) {
  if (tufOn || mbOn) return "keyboard";
  if (motoOn) return "motospeed";
  if (mouseOn) return "mouse";
  if (bloodyOn) return "bloody";
  return "hub";
}

function chooseSmartStartupTab(overview) {
  return chooseFallbackDeviceTab({
    tufOn: overview.tuf_connected,
    mbOn: overview.motherboard?.detected,
    motoOn: overview.motospeed_connected,
    mouseOn: overview.mouse_connected,
    bloodyOn: overview.bloody_connected,
  });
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
  try {
    await applyLanguage(lang, true);
    if (activeLang !== lang) return;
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
  const ccDot = $("ccSettingsUpdateDot");
  if (ccDot) ccDot.classList.toggle("hidden", !state.updateAvailable);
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

function formatOtaErrorMessage(err) {
  const errStr = String(err || "");
  if (errStr.includes("PROTECTED_DIR:")) return t("toast_ota_protected_dir");
  if (/sha-?256|checksum/i.test(errStr)) return t("toast_ota_no_checksum");
  return t("toast_ota_error", { err: errStr });
}

$("btnOpenUpdate").addEventListener("click", async () => {
  const btn = $("btnOpenUpdate");
  const msg = $("updateStatusMsg");
  if (!state.latestDownloadUrl) {
    invoke("open_release_url", { url: state.latestReleaseUrl }).catch(() => {});
    return;
  }
  btn.disabled = true;
  if (msg) {
    msg.classList.remove("hidden");
    msg.textContent = t("toast_ota_downloading");
  }
  showToast(t("toast_ota_downloading"));
  try {
    await invoke("install_ota_update");
  } catch (err) {
    btn.disabled = false;
    const displayMsg = formatOtaErrorMessage(err);
    if (msg) {
      msg.classList.remove("hidden");
      msg.textContent = displayMsg;
    }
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
  btn.title = t(muted ? "audio_mic_muted_tooltip" : "audio_mic_on_tooltip");
  btn.disabled = reqCoord.isPending("mic");
}

async function refreshMicMuteStatus() {
  try {
    state.micMuted = Boolean(await invoke("get_mic_mute_status"));
    renderMicMuteUI();
  } catch (_) {}
}

$("btnCycleAudioOutput").addEventListener("click", async () => {
  if (state.capabilities?.audioOutputSwitch?.kind !== "writable") return;
  const guard = reqCoord.begin("audio-output", "cycle_default_audio_output", "audio");
  if (!guard.allowed) return;
  showAudioOutputError("");
  try {
    const dev = await invoke("cycle_default_audio_output");
    reqCoord.complete(
      "audio-output",
      guard.opSeq,
      "audio",
      guard.generation,
      RequestState.accepted("cycle_default_audio_output", "audio", guard.opSeq)
    );
    if (dev?.name) {
      showToast(t("toast_audio_switched", { name: dev.name }));
    }
    await loadAudioDevices();
  } catch (err) {
    reqCoord.complete(
      "audio-output",
      guard.opSeq,
      "audio",
      guard.generation,
      RequestState.failed("cycle_default_audio_output", "audio", guard.opSeq, String(err))
    );
    const errMsg = t("toast_audio_error", { err });
    showAudioOutputError(errMsg);
    showAlert(errMsg);
    await loadAudioDevices();
  }
});

$("btnToggleMicMute").addEventListener("click", async () => {
  await performToggleMicMute($("btnToggleMicMute"));
});

function showAppAudioMixerError(msg) {
  const errEl = $("appAudioMixerError");
  if (!errEl) return;
  if (msg) {
    errEl.textContent = msg;
    errEl.classList.remove("hidden");
  } else {
    errEl.textContent = "";
    errEl.classList.add("hidden");
  }
}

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
    const pidKey = String(sess.pid);
    const resourceKey = `audio-app:${pidKey}`;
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
    lbl.className = "audio-vol-label num-readout";
    lbl.textContent = `${slider.value}%`;

    slider.addEventListener("input", () => {
      lbl.textContent = `${Number(slider.value)}%`;
    });

    slider.addEventListener("change", async () => {
      const v = Math.max(0, Math.min(100, Math.round(Number(slider.value) || 0)));
      const stillActive = (state.appAudioSessions || []).some((s) => s.pid === sess.pid);
      if (!stillActive) {
        showAppAudioMixerError(t("audio_mixer_stale_err"));
        await loadAppAudioSessions();
        return;
      }
      const guard = reqCoord.begin(resourceKey, "set_audio_app_volume", resourceKey);
      if (!guard.allowed) return;
      showAppAudioMixerError("");
      try {
        await invoke("set_audio_app_volume", { pid: sess.pid, volume: v });
        if (!reqCoord.isCurrent(resourceKey, guard.opSeq, resourceKey, guard.generation)) return;
        reqCoord.complete(
          resourceKey,
          guard.opSeq,
          resourceKey,
          guard.generation,
          RequestState.verified("set_audio_app_volume", resourceKey, guard.opSeq, v)
        );
        sess.volume = v;
      } catch (err) {
        reqCoord.complete(
          resourceKey,
          guard.opSeq,
          resourceKey,
          guard.generation,
          RequestState.failed("set_audio_app_volume", resourceKey, guard.opSeq, String(err))
        );
        showAppAudioMixerError(t("toast_volume_error", { err }));
        await loadAppAudioSessions();
      }
    });

    muteBtn.addEventListener("click", async () => {
      const stillActive = (state.appAudioSessions || []).some((s) => s.pid === sess.pid);
      if (!stillActive) {
        showAppAudioMixerError(t("audio_mixer_stale_err"));
        await loadAppAudioSessions();
        return;
      }
      const nextMuted = !muted;
      const guard = reqCoord.begin(resourceKey, "set_audio_app_mute", resourceKey);
      if (!guard.allowed) return;
      muteBtn.disabled = true;
      showAppAudioMixerError("");
      try {
        await invoke("set_audio_app_mute", { pid: sess.pid, muted: nextMuted });
        if (!reqCoord.isCurrent(resourceKey, guard.opSeq, resourceKey, guard.generation)) return;
        reqCoord.complete(
          resourceKey,
          guard.opSeq,
          resourceKey,
          guard.generation,
          RequestState.verified("set_audio_app_mute", resourceKey, guard.opSeq, nextMuted)
        );
        muted = nextMuted;
        sess.muted = nextMuted;
        updateAppMuteBtn();
      } catch (err) {
        reqCoord.complete(
          resourceKey,
          guard.opSeq,
          resourceKey,
          guard.generation,
          RequestState.failed("set_audio_app_mute", resourceKey, guard.opSeq, String(err))
        );
        showAppAudioMixerError(t("toast_mute_error", { err }));
        await loadAppAudioSessions();
      } finally {
        muteBtn.disabled = false;
      }
    });

    controls.append(muteBtn, slider, lbl);
    row.append(meta, controls);
    frag.appendChild(row);
  });

  list.replaceChildren(frag);
}

async function loadAppAudioSessions() {
  if (state.capabilities?.perAppMixer?.kind !== "writable") {
    state.appAudioSessions = [];
    renderAppAudioSessions([]);
    return;
  }
  try {
    const sessions = await invoke("list_audio_app_sessions");
    state.appAudioSessions = Array.isArray(sessions) ? sessions : [];
    showAppAudioMixerError("");
    renderAppAudioSessions(state.appAudioSessions);
  } catch (err) {
    showAppAudioMixerError(t("toast_audio_error", { err }));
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

  const updateLocal = (val) => {
    const clamped = Math.max(0, Math.min(100, Math.round(Number(val) || 0)));
    valEl.textContent = `${clamped}%`;
    slider.value = String(clamped);
    presets.querySelectorAll("button").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.val) === clamped);
    });
    return clamped;
  };

  const commitHardware = async (val) => {
    const clamped = updateLocal(val);
    const guard = reqCoord.begin(opts.resourceKey, opts.opName, opts.targetKey);
    if (!guard.allowed) return;
    try {
      await opts.onCommit(clamped);
      if (!reqCoord.isCurrent(opts.resourceKey, guard.opSeq, opts.targetKey, guard.generation)) {
        return;
      }
      reqCoord.complete(
        opts.resourceKey,
        guard.opSeq,
        opts.targetKey,
        guard.generation,
        RequestState.verified(opts.opName, opts.targetKey, guard.opSeq, clamped)
      );
      if (opts.onClearError) opts.onClearError();
    } catch (err) {
      reqCoord.complete(
        opts.resourceKey,
        guard.opSeq,
        opts.targetKey,
        guard.generation,
        RequestState.failed(opts.opName, opts.targetKey, guard.opSeq, String(err))
      );
      if (opts.onError) opts.onError(err);
      showToast(t("toast_monitor_error", { err }));
    }
  };

  // Local live readout on input; single IPC commit on change (pointer-up / keyboard commit)
  slider.addEventListener("input", () => updateLocal(slider.value));
  slider.addEventListener("change", () => commitHardware(slider.value));

  [25, 50, 75, 100].forEach((pct) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `seg-btn num-readout ${opts.value === pct ? "active" : ""}`;
    btn.dataset.val = String(pct);
    btn.textContent = `${pct}%`;
    btn.addEventListener("click", () => commitHardware(pct));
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

    const errBanner = document.createElement("div");
    errBanner.className = "cc-inline-notice hidden";
    errBanner.setAttribute("role", "alert");

    if (mon.supports_ddc) {
      const grid = document.createElement("div");
      grid.className = "monitor-controls-grid";
      const monResource = `monitor:${mon.id}`;
      const showMonErr = (err) => {
        errBanner.textContent = t("toast_monitor_error", { err });
        errBanner.classList.remove("hidden");
      };
      const clearMonErr = () => {
        errBanner.textContent = "";
        errBanner.classList.add("hidden");
      };

      grid.appendChild(
        createMonitorSliderControl({
          label: t("monitors_brightness_label"),
          ariaLabel: t("monitors_brightness_aria", { name: mon.name || mon.id }),
          value: Math.max(0, Math.min(100, Number(mon.brightness) || 0)),
          resourceKey: `${monResource}:brightness`,
          opName: "set_monitor_brightness",
          targetKey: monResource,
          onError: showMonErr,
          onClearError: clearMonErr,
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
            resourceKey: `${monResource}:contrast`,
            opName: "set_monitor_contrast",
            targetKey: monResource,
            onError: showMonErr,
            onClearError: clearMonErr,
            onCommit: async (val) => {
              await invoke("set_monitor_contrast", { monitorId: mon.id, contrast: val });
              mon.contrast = val;
            },
          })
        );
      } else {
        const noContrastNote = document.createElement("div");
        noContrastNote.className = "cc-monitor-note";
        noContrastNote.textContent = t("monitors_contrast_unavailable");
        grid.appendChild(noContrastNote);
      }
      card.append(grid, errBanner);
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

function updateInputTesterCaptureUI() {
  const active = Boolean(state.inputTesterCapturing);
  const badge = $("badgeInputTesterCapture");
  if (badge) {
    badge.textContent = t(active ? "tester_capture_active" : "tester_capture_stopped");
    badge.classList.toggle("is-capturing", active);
  }
  const btn = $("btnInputTesterToggle");
  if (btn) {
    btn.textContent = t(active ? "tester_stop_btn" : "tester_start_btn");
    btn.setAttribute("aria-pressed", active ? "true" : "false");
    btn.classList.toggle("primary", !active);
    btn.classList.toggle("ghost", active);
  }
}

function stopInputTesterCapture(options = {}) {
  state.inputTesterCapturing = false;
  clearKbTesterPressed();
  updateInputTesterCaptureUI();
  if (!options.silentSync) {
    syncInputTesterStream();
  }
}

function syncInputTesterStream() {
  const shouldEnable =
    Boolean(state.inputTesterCapturing) &&
    state.activeTab === "hub" &&
    state.activeHubSub === "tester" &&
    isAppVisible() &&
    windowFocused;
  if (shouldEnable === state.inputTesterEnabled) return;
  state.inputTesterEnabled = shouldEnable;
  invoke("set_input_tester_enabled", { enabled: shouldEnable }).catch(() => {});
}

const btnInputTesterToggle = $("btnInputTesterToggle");
if (btnInputTesterToggle) {
  btnInputTesterToggle.addEventListener("click", () => {
    if (state.inputTesterCapturing) {
      stopInputTesterCapture();
    } else {
      state.inputTesterCapturing = true;
      updateInputTesterCaptureUI();
      syncInputTesterStream();
    }
  });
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

function clearKbTesterPressed() {
  kbTestState.pressed.clear();
  kbTestState.keyEls.forEach((el) => {
    el.classList.remove("is-pressed");
  });
  updateKbTesterCounters();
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
  if (!state.inputTesterCapturing) return false;
  if (state.activeTab !== "hub" || state.activeHubSub !== "tester") return false;
  if (state.recordingHotkeyAction) return false;
  if (!isAppVisible() || !windowFocused) return false;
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
  if (!state.inputTesterCapturing || state.activeTab !== "hub" || state.activeHubSub !== "tester") return;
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

$("btnFixStickyKeys").addEventListener("click", () => {
  const currentlyEnabled = Boolean(
    state.gameMode?.sticky_keys_hotkey || state.gameMode?.filter_keys_hotkey
  );
  openConfirmActionDialog({
    triggerId: "btnFixStickyKeys",
    title: t(currentlyEnabled ? "games_sticky_confirm_disable_title" : "games_sticky_confirm_enable_title"),
    desc: t(currentlyEnabled ? "games_sticky_confirm_disable_desc" : "games_sticky_confirm_enable_desc"),
    proceedLabel: t(currentlyEnabled ? "games_sticky_disable_btn" : "games_sticky_enable_btn"),
    onProceed: async () => {
      try {
        const next = await invoke("set_sticky_filter_hotkeys_disabled", {
          disabled: currentlyEnabled,
        });
        state.gameMode = next || state.gameMode;
        renderGameModeUI();
        showToast(currentlyEnabled ? t("toast_sticky_disabled") : t("toast_sticky_enabled"));
      } catch (err) {
        showAlert(t("toast_game_mode_error", { err }));
      }
    },
  });
});

function normalizeProcessExe(raw) {
  return String(raw || "")
    .trim()
    .toLowerCase()
    .replace(/^.*[\\/]/, "")
    .replace(/\.exe$/i, "");
}

function findConflictingEnabledRule(exeRaw, excludeRuleId) {
  const norm = normalizeProcessExe(exeRaw);
  if (!norm) return null;
  return (
    (state.gameProfiles || []).find(
      (r) => r && r.enabled && r.id !== excludeRuleId && normalizeProcessExe(r.exe_name) === norm
    ) || null
  );
}

function updateDuplicateRuleWarning() {
  const warnEl = $("gpDuplicateRuleWarning");
  if (!warnEl) return;
  const exeVal = $("gpRuleExe")?.value || "";
  const conflict = findConflictingEnabledRule(exeVal, state.editingGameRuleId);
  if (conflict) {
    warnEl.textContent = t("games_duplicate_rule_warning", {
      name: conflict.name,
      exe: conflict.exe_name,
    });
    warnEl.classList.remove("hidden");
  } else {
    warnEl.textContent = "";
    warnEl.classList.add("hidden");
  }
}

function updateGameRuleEditorButtons() {
  const saveBtn = $("btnSaveGameProfile");
  const cancelBtn = $("btnCancelEditGameProfile");
  const isEditing = Boolean(state.editingGameRuleId);
  if (saveBtn) {
    saveBtn.textContent = t(isEditing ? "games_update_rule_btn" : "games_save_rule_btn");
  }
  if (cancelBtn) {
    cancelBtn.classList.toggle("hidden", !isEditing);
  }
}

function resetGameRuleForm() {
  state.editingGameRuleId = null;
  if ($("gpRuleName")) $("gpRuleName").value = "";
  if ($("gpRuleExe")) $("gpRuleExe").value = "";
  if ($("gpRuleBrightness")) $("gpRuleBrightness").value = "";
  if ($("gpRuleKbProfile")) $("gpRuleKbProfile").value = "";
  if ($("gpRulePowerPlan")) $("gpRulePowerPlan").value = "";
  if ($("gpRuleGamepadEmu")) $("gpRuleGamepadEmu").value = "";
  if ($("gpRuleAudioOutput")) $("gpRuleAudioOutput").value = "";
  if ($("gpRuleRunningApps")) $("gpRuleRunningApps").value = "";
  const errEl = $("gpRuleFormError");
  if (errEl) {
    errEl.textContent = "";
    errEl.classList.add("hidden");
  }
  updateGameRuleEditorButtons();
  updateDuplicateRuleWarning();
}

function startEditGameRule(rule) {
  if (!rule) return;
  state.editingGameRuleId = rule.id;
  if ($("gpRuleName")) $("gpRuleName").value = rule.name || "";
  if ($("gpRuleExe")) $("gpRuleExe").value = rule.exe_name || "";
  if ($("gpRuleKbProfile")) {
    $("gpRuleKbProfile").value =
      rule.keyboard_profile !== null && rule.keyboard_profile !== undefined
        ? String(rule.keyboard_profile)
        : "";
  }
  if ($("gpRuleBrightness")) {
    $("gpRuleBrightness").value =
      rule.monitor_brightness !== null && rule.monitor_brightness !== undefined
        ? String(rule.monitor_brightness)
        : "";
  }
  if ($("gpRulePowerPlan")) $("gpRulePowerPlan").value = rule.power_plan || "";
  if ($("gpRuleGamepadEmu")) $("gpRuleGamepadEmu").value = rule.gamepad_emulation || "";
  if ($("gpRuleAudioOutput")) $("gpRuleAudioOutput").value = rule.audio_output_id || "";
  if ($("gpRuleRunningApps")) $("gpRuleRunningApps").value = "";
  const errEl = $("gpRuleFormError");
  if (errEl) {
    errEl.textContent = "";
    errEl.classList.add("hidden");
  }
  updateGameRuleEditorButtons();
  updateDuplicateRuleWarning();
  const nameInput = $("gpRuleName");
  if (nameInput) {
    nameInput.scrollIntoView({ block: "nearest" });
    nameInput.focus();
  }
}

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
  updateDuplicateRuleWarning();
});

if ($("gpRuleExe")) {
  $("gpRuleExe").addEventListener("input", updateDuplicateRuleWarning);
  $("gpRuleExe").addEventListener("change", updateDuplicateRuleWarning);
}

if ($("btnCancelEditGameProfile")) {
  $("btnCancelEditGameProfile").addEventListener("click", resetGameRuleForm);
}

if ($("btnGpLinkMonitors")) {
  $("btnGpLinkMonitors").addEventListener("click", () => {
    if (CONTROL_CENTER_ENABLED) {
      navigateRoute("devices/monitors");
    } else {
      setActiveTab("monitors");
    }
  });
}

if ($("btnGpLinkAudio")) {
  $("btnGpLinkAudio").addEventListener("click", () => {
    if (CONTROL_CENTER_ENABLED) {
      navigateRoute("audio/outputs");
    } else {
      setActiveTab("audio");
    }
  });
}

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
        updateDuplicateRuleWarning();
      } catch (err) {
        showAlert(t("toast_game_mode_error", { err }));
      }
    });

    const editBtn = document.createElement("button");
    editBtn.type = "button";
    editBtn.className = "f-btn ghost";
    editBtn.textContent = t("games_rule_edit");
    editBtn.setAttribute("aria-label", t("games_rule_edit_aria", { name: rule.name }));
    editBtn.addEventListener("click", () => {
      startEditGameRule(rule);
    });

    const delBtn = document.createElement("button");
    delBtn.type = "button";
    delBtn.className = "f-btn ghost";
    delBtn.textContent = t("games_rule_delete");
    delBtn.setAttribute("aria-label", t("games_rule_delete_aria", { name: rule.name }));
    delBtn.addEventListener("click", async () => {
      try {
        state.gameProfiles = await invoke("delete_game_profile", { id: rule.id });
        if (state.editingGameRuleId === rule.id) {
          resetGameRuleForm();
        }
        renderGameProfilesList();
        updateDuplicateRuleWarning();
        showToast(t("toast_game_rule_deleted"));
      } catch (err) {
        showAlert(t("toast_game_mode_error", { err }));
      }
    });

    actions.append(toggleLbl, editBtn, delBtn);
    card.append(info, actions);
    frag.appendChild(card);
  });

  list.replaceChildren(frag);
}

$("btnSaveGameProfile").addEventListener("click", async () => {
  const name = $("gpRuleName").value.trim();
  const exeName = $("gpRuleExe").value.trim();
  const errEl = $("gpRuleFormError");
  if (!name || !exeName) {
    const msg = t("games_rule_err_required");
    if (errEl) {
      errEl.textContent = msg;
      errEl.classList.remove("hidden");
    }
    showToast(msg);
    return;
  }
  if (errEl) {
    errEl.textContent = "";
    errEl.classList.add("hidden");
  }

  const editingId = state.editingGameRuleId;
  const existingRule = editingId
    ? (state.gameProfiles || []).find((r) => r.id === editingId)
    : null;
  const kbVal = $("gpRuleKbProfile").value;
  const brRaw = $("gpRuleBrightness").value.trim();
  const brightVal = brRaw === "" ? null : Math.max(0, Math.min(100, Math.round(Number(brRaw) || 0)));
  const rule = {
    id: editingId || `rule-${Date.now()}-${Math.floor(Math.random() * 1000)}`,
    name,
    exe_name: exeName,
    enabled: existingRule ? Boolean(existingRule.enabled) : true,
    keyboard_profile: kbVal === "" ? null : Number(kbVal),
    monitor_brightness: brightVal,
    power_plan: $("gpRulePowerPlan").value || null,
    gamepad_emulation: $("gpRuleGamepadEmu").value || null,
    audio_output_id: $("gpRuleAudioOutput").value || null,
  };
  try {
    state.gameProfiles = await invoke("save_game_profile", { rule });
    resetGameRuleForm();
    renderGameProfilesList();
    updateDuplicateRuleWarning();
    showToast(t("toast_game_rule_saved", { name }));
  } catch (err) {
    showAlert(t("toast_game_mode_error", { err }));
  }
});

// --- 7. Backup & Restore (Config Export / Previewed Import) ---
const MAX_IMPORT_CONFIG_BYTES = 512 * 1024;

function showConfigImportStatus(msg, isOk = false) {
  const el = $("configImportStatus");
  if (!el) return;
  if (msg) {
    el.textContent = msg;
    el.classList.toggle("is-ok", Boolean(isOk));
    el.classList.remove("hidden");
  } else {
    el.textContent = "";
    el.classList.remove("is-ok");
    el.classList.add("hidden");
  }
}

async function exportConfigDownload() {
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
}

function detectImportSections(parsed) {
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return [];
  const hasAny = (keys) => keys.some((k) => Object.prototype.hasOwnProperty.call(parsed, k));
  const sections = [];
  if (hasAny(["keyboard", "presets", "active_profile", "last_nonzero_brightness", "openrgb_host", "openrgb_port"])) {
    sections.push("import_section_rgb");
  }
  if (hasAny(["mouse"])) {
    sections.push("import_section_mouse");
  }
  if (hasAny(["gamepad"])) {
    sections.push("import_section_gamepad");
  }
  if (hasAny(["hotkey_bindings"])) {
    sections.push("import_section_hotkeys");
  }
  if (hasAny(["game_profiles"])) {
    sections.push("import_section_profiles");
  }
  if (hasAny([
    "language",
    "theme",
    "minimize_to_tray",
    "restore_on_startup",
    "hide_disconnected",
    "preferred_headset_id",
    "show_taskbar_widget",
    "taskbar_strip_enabled",
    "telemetry_overlay_enabled",
    "headset_low_battery_notify",
    "battery_charge_limit",
    "motospeed",
    "check_updates_on_startup",
  ])) {
    sections.push("import_section_prefs");
  }
  return sections;
}

function renderImportPreviewContent() {
  const pending = state.pendingImportConfig;
  if (!pending) return;
  const fileEl = $("importPreviewFileName");
  if (fileEl) fileEl.textContent = pending.fileName;
  const listEl = $("importPreviewSections");
  if (listEl) {
    const frag = document.createDocumentFragment();
    pending.sections.forEach((key) => {
      const li = document.createElement("li");
      li.textContent = t(key);
      frag.appendChild(li);
    });
    listEl.replaceChildren(frag);
  }
}

function refreshImportPreviewIfOpen() {
  const dlg = $("modalImportPreview");
  if (dlg && dlg.open) {
    renderImportPreviewContent();
  }
}

function openImportPreviewDialog(pending) {
  const dlg = $("modalImportPreview");
  if (!dlg) return;
  state.pendingImportConfig = pending;
  renderImportPreviewContent();

  const statusEl = $("importPreviewStatus");
  if (statusEl) {
    statusEl.textContent = "";
    statusEl.classList.remove("is-ok");
    statusEl.classList.add("hidden");
  }
  const confirmBtn = $("btnImportConfirm");
  if (confirmBtn) confirmBtn.disabled = false;

  routeCoord.openDialog("modalImportPreview", "btnImportConfig");
  if (!dlg.open && typeof dlg.showModal === "function") {
    dlg.showModal();
  }
  const cancelBtn = $("btnImportCancel");
  if (cancelBtn) {
    cancelBtn.focus();
    requestAnimationFrame(() => cancelBtn.focus());
  }
}

function closeImportPreviewDialog() {
  const dlg = $("modalImportPreview");
  const { triggerId } = routeCoord.closeDialog();
  if (dlg && dlg.open) {
    dlg.close();
  }
  state.pendingImportConfig = null;
  const restoreEl = $(triggerId || "btnImportConfig");
  if (restoreEl && !restoreEl.classList.contains("hidden")) {
    requestAnimationFrame(() => restoreEl.focus());
  }
}

$("btnExportConfig").addEventListener("click", async () => {
  try {
    await exportConfigDownload();
    showToast(t("toast_config_exported"));
  } catch (err) {
    showAlert(t("toast_config_io_error", { err }));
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
  showConfigImportStatus("");

  if (file.size > MAX_IMPORT_CONFIG_BYTES) {
    showConfigImportStatus(t("import_err_too_large"), false);
    return;
  }

  let json = "";
  let parsed = null;
  try {
    json = await file.text();
    parsed = JSON.parse(json);
  } catch (_) {
    showConfigImportStatus(t("import_err_invalid_json"), false);
    return;
  }

  const sections = detectImportSections(parsed);
  if (!sections.length) {
    showConfigImportStatus(t("import_err_unrecognized"), false);
    return;
  }

  openImportPreviewDialog({
    fileName: file.name,
    json,
    sections,
  });
});

const modalImportPreviewEl = $("modalImportPreview");
if (modalImportPreviewEl) {
  modalImportPreviewEl.addEventListener("cancel", (e) => {
    e.preventDefault();
    closeImportPreviewDialog();
  });
}
[$("btnImportCancel"), $("btnImportPreviewClose")].forEach((btn) => {
  if (btn) btn.addEventListener("click", closeImportPreviewDialog);
});

if ($("btnImportBackupFirst")) {
  $("btnImportBackupFirst").addEventListener("click", async () => {
    const statusEl = $("importPreviewStatus");
    try {
      await exportConfigDownload();
      if (statusEl) {
        statusEl.textContent = t("toast_config_exported");
        statusEl.classList.add("is-ok");
        statusEl.classList.remove("hidden");
      }
    } catch (err) {
      if (statusEl) {
        statusEl.textContent = t("toast_config_io_error", { err });
        statusEl.classList.remove("is-ok");
        statusEl.classList.remove("hidden");
      }
    }
  });
}

if ($("btnImportConfirm")) {
  $("btnImportConfirm").addEventListener("click", async () => {
    const pending = state.pendingImportConfig;
    if (!pending) return;
    const confirmBtn = $("btnImportConfirm");
    const statusEl = $("importPreviewStatus");
    if (confirmBtn) confirmBtn.disabled = true;

    state.isApplyingImportedConfig = true;
    try {
      const imported = await invoke("import_config_json", { json: pending.json });
      await applyLoadedConfigToUI(imported);
      closeImportPreviewDialog();
      showConfigImportStatus(t("toast_config_imported"), true);
      showToast(t("toast_config_imported"));
    } catch (err) {
      if (statusEl) {
        statusEl.textContent = t("toast_config_io_error", { err });
        statusEl.classList.remove("is-ok");
        statusEl.classList.remove("hidden");
      }
      showAlert(t("toast_config_io_error", { err }));
      if (confirmBtn) confirmBtn.disabled = false;
    } finally {
      state.isApplyingImportedConfig = false;
    }
  });
}

async function applyLoadedConfigToUI(cfg, options = {}) {
  if (!cfg) return;
  const { isInitialStartup = false, forceResetDrafts = false } = options;
  const preserveDirty = !isInitialStartup && !state.isApplyingImportedConfig && !forceResetDrafts;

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
  const lang =
    !isInitialStartup && VALID_LANGS.has(cfg.language)
      ? cfg.language
      : detectInitialLanguage(cfg.language);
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
  if ($("settingCheckUpdatesOnStartup")) {
    $("settingCheckUpdatesOnStartup").checked = cfg.check_updates_on_startup !== false;
  }

  $("pwrAwake").checked = Boolean(state.kb.power?.awake);
  $("pwrBoot").checked = Boolean(state.kb.power?.boot);
  $("pwrSleep").checked = Boolean(state.kb.power?.sleep);
  $("pwrShutdown").checked = Boolean(state.kb.power?.shutdown);

  document.querySelectorAll("#profilePills .prof-btn").forEach((b) => {
    b.classList.toggle("active", Number(b.dataset.profile) === state.activeProfile);
  });
  setActiveInGroup("kbEffectGroup", state.kb.brightness === 0 ? "off" : state.kb.effect);
  setActiveInGroup("kbSpeedGroup", state.kb.speed);

  if (cfg.gamepad) {
    writeGamepadConfigToUI(cfg.gamepad);
  }
  if (cfg.motospeed) {
    writeMotospeedConfigToUI(cfg.motospeed);
    if (state.motospeedStatus) {
      state.motospeedStatus = { ...state.motospeedStatus, config: cfg.motospeed };
    }
  }
  if (cfg.mouse && cfg.mouse.dpi && cfg.mouse.lighting) {
    const mouseConnected = Boolean(state.presence.mouse_connected);
    renderMouseUI(
      {
        connected: mouseConnected,
        model: "Attack Shark",
        connection_mode: mouseConnected ? "2.4GHz / USB" : "Disconnected",
        polling_rate_hz: cfg.mouse.polling_rate_hz,
        battery_percent: state.mouseBattery?.percent ?? null,
        battery_state: state.mouseBattery?.state ?? null,
        dpi: cfg.mouse.dpi,
        lighting: cfg.mouse.lighting,
        from_cache: true,
      },
      { preserveDirtyDraft: preserveDirty }
    );
    if (cfg.mouse.buttons && (!preserveDirty || !state.mouseButtonsDirty)) {
      renderMouseButtons(cfg.mouse.buttons);
    }
  }

  refreshGamepadI18n();
  if (preserveDirty && isTufDraftDirty()) {
    renderTufApplyBar();
  } else {
    syncTufEditFromConfirmed();
  }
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
let windowFocused = true;
let presenceTimer = null;
let presenceInFlight = false;
let lastBloodyPollAt = 0;

function isAppVisible() {
  return windowVisible && !document.hidden;
}

async function pollPresence() {
  if (presenceInFlight || !isAppVisible()) return;
  presenceInFlight = true;
  try {
    const [fresh, mice] = await Promise.all([
      invoke("get_presence"),
      safeInvoke("list_configurable_mice", undefined, null),
    ]);
    if (Array.isArray(mice)) {
      applyConfigurableMiceList(mice);
      renderNativeMouseUI();
    }
    syncPresenceUI(fresh);
    const now = Date.now();
    if (
      state.presence.bloody_connected &&
      isAppVisible() &&
      !state.bloodyDraft?.dpiDirty &&
      !state.bloodyDraft?.pollingDirty &&
      now - lastBloodyPollAt >= 10000
    ) {
      lastBloodyPollAt = now;
      loadBloodyStatus({ preserveDirty: true }).catch(() => {});
    }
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
    if (state.activeTab === "audio") {
      loadAudioDevices().catch(() => {});
      if (state.capabilities?.perAppMixer?.kind === "writable") {
        loadAppAudioSessions().catch(() => {});
      }
    }
  } else {
    stopPresencePolling();
  }
  if (!visible || state.activeTab !== "hub" || state.activeHubSub !== "tester") {
    stopInputTesterCapture({ silentSync: true });
  }

  syncGamepadStream();
  syncInputTesterStream();
}

document.addEventListener("visibilitychange", () => {
  handleVisibilityChange(isAppVisible());
});

window.addEventListener("blur", () => {
  windowFocused = false;
  stopInputTesterCapture({ silentSync: true });
  syncInputTesterStream();
  syncGamepadStream();
});

window.addEventListener("focus", () => {
  windowFocused = true;
  syncGamepadStream();
  syncInputTesterStream();
  if (isAppVisible() && state.activeTab === "audio") {
    loadAudioDevices().catch(() => {});
    if (state.capabilities?.perAppMixer?.kind === "writable") {
      loadAppAudioSessions().catch(() => {});
    }
  }
});

// =========================================================================
// DeviceHUB v2.0.0 Control Center: Router, Overview, Compact, Unified Devices & P0 Sync
// =========================================================================

const SECTION_SUBNAV_MAP = Object.freeze({
  devices: [
    { route: "devices", labelKey: "cc_sub_all_devices", visible: () => true },
    { route: "devices/mouse", labelKey: "mouse_tile_default", visible: () => Boolean(state.presence?.mouse_connected) },
    { route: "devices/bloody", labelKey: "bloody_tile_default", visible: () => Boolean(state.presence?.bloody_connected) },
    {
      route: "devices/native-mouse",
      labelKey: "cc_sub_native_mouse",
      visible: () =>
        getNonBloodyConfigurableMice().length > 0 ||
        routeCoord.getSnapshot().route === "devices/native-mouse",
    },
    { route: "devices/pointer", labelKey: "cc_sub_pointer", visible: () => state.capabilities?.pointerSettings?.kind === "writable" },
    { route: "devices/monitors", labelKey: "hub_sub_monitors", visible: () => state.capabilities?.monitorsDdc?.kind === "writable" },
    { route: "devices/gamepad", labelKey: "gp_tile_default", visible: () => isGamepadConnected() },
  ],
  rgb: [
    { route: "rgb/tuf", labelKey: "cc_sub_tuf", visible: () => true },
    { route: "rgb/motospeed", labelKey: "cc_sub_motospeed", visible: () => Boolean(state.presence?.motospeed_connected) || !state.hideDisconnected },
    { route: "rgb/native", labelKey: "cc_sub_native_rgb", visible: () => true },
    { route: "rgb/openrgb", labelKey: "cc_sub_openrgb", visible: () => true },
  ],
  audio: [
    { route: "audio/outputs", labelKey: "cc_sub_audio_outputs", visible: () => true },
    { route: "audio/apps", labelKey: "cc_sub_audio_mixer", visible: () => true },
    { route: "audio/headset", labelKey: "cc_sub_audio_headset", visible: () => true },
  ],
  profiles: [
    { route: "profiles", labelKey: "cc_sub_rules", visible: () => true },
    { route: "profiles/system", labelKey: "cc_sub_system_power", visible: () => true },
  ],
  lab: [
    { route: "lab/mouse", labelKey: "cc_sub_lab_mouse", visible: () => true },
    { route: "lab/keyboard", labelKey: "cc_sub_lab_keyboard", visible: () => true },
    { route: "lab/gamepad", labelKey: "cc_sub_lab_gamepad", visible: () => isGamepadConnected() },
  ],
  settings: [
    { route: "settings/general", labelKey: "cc_sub_settings_general", visible: () => true },
    { route: "settings/shortcuts", labelKey: "cc_sub_settings_shortcuts", visible: () => true },
    { route: "settings/tray", labelKey: "cc_sub_settings_tray", visible: () => state.platform === "windows" },
    { route: "settings/overlay", labelKey: "cc_sub_settings_overlay", visible: () => state.platform === "windows" },
    { route: "settings/data", labelKey: "cc_sub_settings_backup", visible: () => true },
    { route: "settings/about", labelKey: "cc_sub_settings_about", visible: () => true },
  ],
});

function createStudioDeviceSvg(kind) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("class", "ov-device-svg-studio");
  svg.setAttribute("viewBox", "0 0 112 72");
  svg.setAttribute("width", "112");
  svg.setAttribute("height", "72");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.6");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");

  const add = (tag, attrs) => {
    const el = document.createElementNS(ns, tag);
    Object.entries(attrs).forEach(([k, v]) => el.setAttribute(k, String(v)));
    svg.appendChild(el);
  };

  if (kind === "headset") {
    add("path", { d: "M30 42V32a26 26 0 0 1 52 0v10", "stroke-width": "3.2", stroke: "#58585E" });
    add("path", { d: "M34 32a22 22 0 0 1 44 0", "stroke-width": "1.2", stroke: "#7A7A82" });
    add("rect", { x: 22, y: 36, width: 14, height: 24, rx: 6, fill: "#232326", stroke: "#5C5C64" });
    add("rect", { x: 76, y: 36, width: 14, height: 24, rx: 6, fill: "#232326", stroke: "#5C5C64" });
    add("path", { d: "M28 42v12M84 42v12", stroke: "#3E3E44" });
  } else if (kind === "keyboard") {
    add("rect", { x: 10, y: 18, width: 92, height: 36, rx: 5, fill: "#222225", stroke: "#505058" });
    add("path", { d: "M18 28h8M30 28h8M42 28h8M54 28h8M66 28h8M78 28h16M18 36h12M34 36h8M46 36h8M58 36h8M70 36h8M82 36h12M20 44h10M34 44h42M80 44h14", stroke: "#7A7A82", "stroke-width": "1.5" });
  } else if (kind === "monitor") {
    add("rect", { x: 14, y: 10, width: 84, height: 44, rx: 4, fill: "#202023", stroke: "#56565E" });
    add("rect", { x: 19, y: 15, width: 74, height: 34, rx: 2, fill: "#171719", stroke: "#323236", "stroke-width": "1" });
    add("path", { d: "M44 62h24M56 54v8", stroke: "#686870", "stroke-width": "2" });
  } else if (kind === "mouse") {
    add("rect", { x: 40, y: 8, width: 32, height: 56, rx: 16, fill: "#222225", stroke: "#585860" });
    add("line", { x1: 56, y1: 18, x2: 56, y2: 28, stroke: "#8A8A92", "stroke-width": "2" });
    add("line", { x1: 42, y1: 31, x2: 70, y2: 31, stroke: "#3C3C42" });
  } else if (kind === "gamepad") {
    add("path", { d: "M28 22h56a12 12 0 0 1 11.8 14.5l-2.8 14a6.8 6.8 0 0 1-11.8 3l-7.2-8.5H38l-7.2 8.5a6.8 6.8 0 0 1-11.8-3l-2.8-14A12 12 0 0 1 28 22Z", fill: "#222225", stroke: "#585860" });
    add("path", { d: "M34 35h9M38.5 30.5v9", stroke: "#8E8E96" });
    add("circle", { cx: 74, cy: 32, r: 1.6, fill: "#8E8E96", stroke: "none" });
    add("circle", { cx: 79, cy: 37, r: 1.6, fill: "#8E8E96", stroke: "none" });
  } else {
    add("rect", { x: 24, y: 12, width: 64, height: 48, rx: 5, fill: "#222225", stroke: "#54545C" });
    add("rect", { x: 36, y: 24, width: 22, height: 22, rx: 3, fill: "#18181A", stroke: "#686870" });
    add("path", { d: "M68 24v22M76 24v22", stroke: "#7A7A82" });
  }
  return svg;
}

function createOverviewDeviceThumbnail(item) {
  const makeImg = (src) => {
    const img = document.createElement("img");
    img.className = "ov-device-photo";
    img.src = src;
    img.alt = "";
    img.width = 136;
    img.height = 84;
    return img;
  };

  if (
    item.id === "mouse:attack_shark" ||
    item.id === "mouse:bloody" ||
    item.id === "pointer:windows" ||
    item.kind === "mouse"
  ) {
    return makeImg("assets/devices/mouse.jpg");
  }
  if (item.id === "keyboard:tuf" && item.kind === "keyboard") {
    return makeImg("assets/devices/tuf.jpg");
  }
  if (item.id === "audio:headset") {
    if (/earbuds|buds|pods|tws|realme|airpods/i.test(item.name || "")) {
      return makeImg("assets/devices/earbuds.jpg");
    }
    return createStudioDeviceSvg("headset");
  }
  if (item.kind === "gamepad") {
    return makeImg("assets/devices/gamepad.jpg");
  }
  return createStudioDeviceSvg(item.kind);
}

function createMetricIconSvg(kind) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("class", "ov-metric-ico");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("width", "14");
  svg.setAttribute("height", "14");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.4");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");

  const add = (tag, attrs) => {
    const el = document.createElementNS(ns, tag);
    Object.entries(attrs).forEach(([k, v]) => el.setAttribute(k, String(v)));
    svg.appendChild(el);
  };

  if (kind === "battery") {
    add("rect", { x: 1.5, y: 4, width: 11.5, height: 8, rx: 1.4 });
    add("rect", { x: 3.2, y: 5.7, width: 6.2, height: 4.6, rx: 0.5, fill: "currentColor", stroke: "none" });
    add("line", { x1: 14.5, y1: 6.5, x2: 14.5, y2: 9.5 });
  } else if (kind === "dpi") {
    add("circle", { cx: 8, cy: 8, r: 4.5 });
    add("path", { d: "M8 1.8v2.2M8 12v2.2M1.8 8H4M12 8h2.2" });
  } else if (kind === "keyboard") {
    add("rect", { x: 1.5, y: 3.8, width: 13, height: 8.4, rx: 1.5 });
    add("path", { d: "M4 6.8h1M7.5 6.8h1M11 6.8h1M4.5 9.6h7" });
  } else if (kind === "sun") {
    add("circle", { cx: 8, cy: 8, r: 2.6 });
    add("path", { d: "M8 1.8v1.4M8 12.8v1.4M3.6 3.6l1 1M11.4 11.4l1 1M1.8 8h1.4M12.8 8h1.4M3.6 12.4l1-1M11.4 4.6l1-1" });
  } else if (kind === "gamepad") {
    add("rect", { x: 1.8, y: 4.5, width: 12.4, height: 7, rx: 3.5 });
    add("path", { d: "M5 6.8v2.4M3.8 8h2.4" });
  } else {
    add("circle", { cx: 8, cy: 8, r: 4.5 });
    add("circle", { cx: 8, cy: 8, r: 1.5, fill: "currentColor", stroke: "none" });
  }
  return svg;
}

function formatEffectDisplayName(effect) {
  const keyMap = {
    static: "fx_static_name",
    breathing: "fx_breathing_name",
    strobe: "fx_strobe_name",
    "color-cycle": "fx_cycle_name",
    "dual-fade": "fx_dual_fade_name",
    "dual-pulse": "fx_dual_pulse_name",
    "audio-reactive": "fx_audio_name",
    "battery-level": "fx_battery_name",
    off: "fx_off_name",
  };
  const norm = String(effect || "static").toLowerCase();
  if (keyMap[norm]) return t(keyMap[norm]);
  if (norm === "screen-sync") return "Screen Sync";
  return norm.charAt(0).toUpperCase() + norm.slice(1);
}

function describeRgbColorName(rgb) {
  if (!rgb || typeof rgb.r !== "number" || typeof rgb.g !== "number" || typeof rgb.b !== "number") {
    return "";
  }
  const r = Math.max(0, Math.min(255, rgb.r));
  const g = Math.max(0, Math.min(255, rgb.g));
  const b = Math.max(0, Math.min(255, rgb.b));
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  const s = max === 0 ? 0 : d / max;
  const v = max / 255;

  if (s < 0.14 && v > 0.72) return t("ov_color_white");
  if (s < 0.14 || d === 0) return rgbToHex({ r, g, b });

  let h = 0;
  if (max === r) h = ((g - b) / d) % 6;
  else if (max === g) h = (b - r) / d + 2;
  else h = (r - g) / d + 4;
  h = (h * 60 + 360) % 360;

  if (h < 15 || h >= 345) return t("ov_color_red");
  if (h < 45) return t("ov_color_orange");
  if (h < 70) return t("ov_color_yellow");
  if (h < 160) return t("ov_color_green");
  if (h < 205) return t("ov_color_cyan");
  if (h < 255) return t("ov_color_blue");
  if (h < 295) return t("ov_color_purple");
  return t("ov_color_magenta");
}

function resolvePeripheralRoute(dev) {
  if (!dev) return null;
  if (dev.support === "native_mouse") {
    const vp = String(dev.vid_pid || "").toLowerCase();
    if (vp.startsWith("09da")) return "devices/bloody";
    const match = getNonBloodyConfigurableMice().find(
      (m) => m.vid_pid && m.vid_pid.toLowerCase() === vp
    );
    if (match) return "devices/native-mouse";
    return "devices/mouse";
  }
  if (dev.support === "native_rgb") {
    const lower = `${dev.name || ""} ${dev.detail || ""}`.toLowerCase();
    if (lower.includes("motospeed") || lower.includes("evision")) return "rgb/motospeed";
    if (lower.includes("bloody")) return "devices/bloody";
    if (lower.includes("tuf") || lower.includes("asus")) return "rgb/tuf";
    return "rgb/native";
  }
  if (dev.support === "native_battery") {
    if (dev.category === "mouse") return "devices/mouse";
    if (dev.category === "headset") return "audio/headset";
  }
  if (dev.category === "controller") return isGamepadConnected() ? "devices/gamepad" : null;
  if (dev.category === "headset") return "audio/headset";
  if (dev.category === "mouse") {
    const vp = String(dev.vid_pid || "").toLowerCase();
    const match = getNonBloodyConfigurableMice().find(
      (m) => m.vid_pid && m.vid_pid.toLowerCase() === vp
    );
    if (match) return "devices/native-mouse";
    if (vp.startsWith("09da")) return "devices/bloody";
    if (state.capabilities?.pointerSettings?.kind === "writable") return "devices/pointer";
  }
  return null;
}

function syncControlCenterNavChrome() {
  if (!CONTROL_CENTER_ENABLED) return;
  const snap = routeCoord.getSnapshot();
  document.querySelectorAll("#ccNavList .cc-nav-item").forEach((btn) => {
    const isActive = btn.dataset.section === snap.section;
    btn.classList.toggle("active", isActive);
    if (isActive) {
      btn.setAttribute("aria-current", "page");
    } else {
      btn.removeAttribute("aria-current");
    }
  });
  renderSectionHeader();
}

function renderSectionHeader() {
  const header = $("ccSectionHeader");
  if (!header) return;
  if (!CONTROL_CENTER_ENABLED) {
    header.classList.add("hidden");
    return;
  }
  const snap = routeCoord.getSnapshot();
  const isOverview = snap.section === "overview";
  header.classList.toggle("hidden", isOverview);
  if (isOverview) return;

  const titleEl = $("ccSectionTitle");
  const sectionTitleKeys = {
    devices: "cc_nav_devices",
    rgb: "cc_nav_rgb",
    audio: "cc_nav_audio",
    profiles: "cc_nav_profiles",
    lab: "cc_nav_lab",
    settings: "cc_nav_settings",
  };
  if (titleEl) {
    titleEl.textContent = t(sectionTitleKeys[snap.section] || "cc_nav_devices");
  }

  const backBtn = $("btnCcBack");
  if (backBtn) {
    backBtn.classList.toggle("hidden", !routeCoord.canGoBack());
  }

  const subNav = $("ccSubNav");
  if (!subNav) return;
  const defs = (SECTION_SUBNAV_MAP[snap.section] || []).filter((d) => d.visible());
  const frag = document.createDocumentFragment();
  defs.forEach((item) => {
    const btn = document.createElement("button");
    btn.type = "button";
    const active =
      snap.route === item.route ||
      (item.route === "rgb/tuf" && snap.route === "rgb") ||
      (item.route === "audio/outputs" && (snap.route === "audio" || snap.route === "audio/inputs")) ||
      (item.route === "lab/mouse" && snap.route === "lab") ||
      (item.route === "settings/general" && snap.route === "settings") ||
      (item.route === "settings/data" && snap.route === "settings/backup");
    btn.className = active ? "cc-subnav-btn active" : "cc-subnav-btn";
    btn.textContent = t(item.labelKey);
    if (active) btn.setAttribute("aria-current", "page");
    btn.addEventListener("click", () => navigateRoute(item.route, { pushHistory: false }));
    frag.appendChild(btn);
  });
  subNav.replaceChildren(frag);
}

function scrollRouteFocusAnchor(route) {
  const anchorMap = {
    "devices/tuf": "powerStatesCard",
    "devices/pointer": "cardWinMouse",
    "rgb/presets": "presetList",
    "rgb/native": "cardNativeRgb",
    "audio/inputs": "audioInputsList",
    "audio/apps": "appAudioMixerCard",
    "audio/headset": "btnCheckHeadsetBatt",
    "profiles/system": "gameModeCard",
    "lab/keyboard": "kbTesterGrid",
    "settings/shortcuts": "hotkeyStatusList",
    "settings/tray": "prefTaskbarStripRow",
    "settings/overlay": "telemetryOverlaySection",
    "settings/backup": "btnExportConfig",
    "settings/data": "btnExportConfig",
    "settings/about": "btnCheckUpdates",
  };
  const targetId = anchorMap[route];
  if (!targetId) return;
  const el = $(targetId);
  if (el && !el.classList.contains("hidden")) {
    requestAnimationFrame(() => {
      el.scrollIntoView({ block: "nearest" });
    });
  }
}

// --- Unsaved Draft Navigation Guard (#modalDraftGuard) ---
let draftGuardContext = null;

function isTufStudioRoute(route) {
  const base = resolveRouteMeta(route).baseRoute;
  return base === "rgb/tuf" || base === "rgb" || base === "rgb/presets" || base === "devices/tuf";
}

async function applyAllDirtyMouseDrafts() {
  if (state.mouseDpiDirty) {
    const ok = await applyMouseDpiFromForm();
    if (!ok) return false;
  }
  if (
    state.mouse &&
    state.mousePollingDraft !== null &&
    state.mousePollingDraft !== state.mouse.polling_rate_hz
  ) {
    const ok = await applyMousePollingFromForm();
    if (!ok) return false;
  }
  if (state.mouseLightDirty) {
    if ($("mouseLightMode")?.value === "battery") {
      closeDraftGuardDialog();
      openSyncDialog({
        triggerId: "btnApplyMouseLight",
        source: "mouse-battery",
        effect: "battery-level",
      });
      return false;
    }
    const ok = await applyMouseLightFromForm();
    if (!ok) return false;
  }
  if (state.mouseButtonsDirty) {
    const hasLeftClick = state.mouseButtons.some((b) => b.action === "left-click");
    if (!hasLeftClick) {
      closeDraftGuardDialog();
      $("btnApplyMouseButtons")?.click();
      return false;
    }
    const ok = await performApplyMouseButtons();
    if (!ok) return false;
  }
  return true;
}

function getActiveUnsavedDraftInfo(nextRoute) {
  const curRoute = routeCoord.getSnapshot().route;
  const nextBase = resolveRouteMeta(nextRoute).baseRoute;

  if (isTufStudioRoute(curRoute) && !isTufStudioRoute(nextBase) && isTufDraftDirty()) {
    return {
      targetName: "ASUS TUF",
      disconnected: !state.presence?.tuf_connected,
      desc: t("draft_guard_desc_editor", { target: "ASUS TUF" }),
      onDiscard: resetTufDraft,
      onApply: applyTufDraft,
    };
  }

  if (curRoute === "devices/mouse" && nextBase !== "devices/mouse" && hasDirtyMouseDraft()) {
    return {
      targetName: "Attack Shark X11",
      disconnected: !state.presence?.mouse_connected,
      desc: t("draft_guard_desc_editor", { target: "Attack Shark X11" }),
      onDiscard: discardMouseDrafts,
      onApply: applyAllDirtyMouseDrafts,
    };
  }

  if (
    curRoute === "devices/pointer" &&
    nextBase !== "devices/pointer" &&
    state.winMouseDirty &&
    state.capabilities?.pointerSettings?.kind === "writable"
  ) {
    const diffs = getWinMouseDiffs();
    const diffText = diffs.length ? ` ${diffs.join("; ")}.` : "";
    return {
      targetName: "Windows Pointer",
      disconnected: false,
      desc: `${t("draft_guard_desc_pointer")}${diffText}`,
      onDiscard: discardWinMouseDraft,
      onApply: applyWindowsMouseSettingsFromForm,
    };
  }

  return null;
}

function closeDraftGuardDialog() {
  const dlg = $("modalDraftGuard");
  const triggerId = draftGuardContext?.triggerId || null;
  if (dlg && dlg.open) dlg.close();
  draftGuardContext = null;
  if (triggerId) {
    const el = $(triggerId);
    if (el && !el.classList.contains("hidden")) requestAnimationFrame(() => el.focus());
  }
}

function openDraftGuardDialog(draftInfo, proceedFn) {
  const dlg = $("modalDraftGuard");
  if (!dlg) {
    proceedFn();
    return;
  }
  draftGuardContext = {
    triggerId: document.activeElement?.id || null,
    draftInfo,
    proceedFn,
  };

  $("draftGuardDesc").textContent = draftInfo.desc;
  const errEl = $("draftGuardError");
  if (errEl) {
    errEl.textContent = "";
    errEl.classList.add("hidden");
  }
  const applyBtn = $("btnDraftGuardApply");
  if (applyBtn) {
    applyBtn.textContent = t("draft_guard_apply", { target: draftInfo.targetName });
    applyBtn.disabled = Boolean(draftInfo.disconnected);
    applyBtn.classList.toggle("hidden", Boolean(draftInfo.disconnected));
  }

  if (!dlg.open && typeof dlg.showModal === "function") {
    dlg.showModal();
  }
  const stayBtn = $("btnDraftGuardStay");
  if (stayBtn) {
    stayBtn.focus();
    requestAnimationFrame(() => stayBtn.focus());
  }
}

function performCcBackNavigation() {
  const snap = routeCoord.getSnapshot();
  const prevEntry = snap.history[snap.history.length - 1];
  const peekRoute = prevEntry
    ? prevEntry.route === "overview" && snap.returnToCompact
      ? "overview/compact"
      : prevEntry.route
    : snap.returnToCompact
      ? "overview/compact"
      : "overview";

  const executeBack = () => {
    const res = routeCoord.goBack();
    navigateRoute(res.snapshot.route, {
      pushHistory: false,
      skipLoad: true,
      bypassDraftGuard: true,
      restoreFocusId: res.restoreFocusId,
      restoreScrollTop: res.restoreScrollTop,
    });
  };

  const draftInfo = getActiveUnsavedDraftInfo(peekRoute);
  if (draftInfo) {
    openDraftGuardDialog(draftInfo, executeBack);
    return;
  }
  executeBack();
}

function navigateRoute(nextRoute, options = {}) {
  if (!CONTROL_CENTER_ENABLED) return;
  let targetRoute = nextRoute;
  if (targetRoute === "devices/pointer" && state.capabilities?.pointerSettings?.kind !== "writable") {
    targetRoute = "devices";
  }

  if (!options.bypassDraftGuard) {
    const draftInfo = getActiveUnsavedDraftInfo(targetRoute);
    if (draftInfo) {
      openDraftGuardDialog(draftInfo, () => {
        navigateRoute(targetRoute, { ...options, bypassDraftGuard: true });
      });
      return;
    }
  }

  const workspace = $("ccMainWorkspace");
  const snap = routeCoord.navigate(targetRoute, {
    pushHistory: options.pushHistory !== false,
    focusId: options.focusId || document.activeElement?.id || null,
    scrollTop: workspace ? workspace.scrollTop : 0,
    fromOverviewCompact: options.fromOverviewCompact,
  });

  if (snap.navDrawerOpen) {
    closeNavDrawer({ restoreFocus: false });
  }

  const mouseTabEl = $("tab-mouse");
  if (mouseTabEl) {
    mouseTabEl.dataset.mouseView = snap.route === "devices/pointer" ? "pointer" : "device";
  }

  const audioTabEl = $("tab-audio");
  if (audioTabEl) {
    audioTabEl.dataset.audioView =
      snap.route === "audio/apps"
        ? "apps"
        : snap.route === "audio/headset"
          ? "headset"
          : "outputs";
  }

  const panelGamesEl = $("panel-games");
  if (panelGamesEl) {
    panelGamesEl.dataset.profilesView = snap.route === "profiles/system" ? "system" : "rules";
  }

  const panelTesterEl = $("panel-tester");
  if (panelTesterEl) {
    panelTesterEl.dataset.labView = snap.route === "lab/keyboard" ? "keyboard" : "mouse";
  }

  const tabGamepadEl = $("tab-gamepad");
  if (tabGamepadEl) {
    tabGamepadEl.dataset.gamepadView = snap.route === "devices/gamepad" ? "config" : "lab";
  }

  const tabSettingsEl = $("tab-settings");
  if (tabSettingsEl) {
    const settingsSub =
      snap.route === "settings/shortcuts"
        ? "shortcuts"
        : snap.route === "settings/tray"
          ? "tray"
          : snap.route === "settings/overlay"
            ? "overlay"
            : snap.route === "settings/data" || snap.route === "settings/backup"
              ? "data"
              : snap.route === "settings/about"
                ? "about"
                : "general";
    tabSettingsEl.dataset.settingsView = settingsSub;
  }

  if (snap.route !== "lab/mouse" && snap.route !== "lab/keyboard" && snap.route !== "lab") {
    stopInputTesterCapture({ silentSync: true });
  }

  setActiveTab(snap.meta.legacyTab, {
    skipLoad: options.skipLoad,
    hubSub: snap.meta.legacyHubSub,
    fromRouter: true,
  });

  if (targetRoute === "devices/pointer" && state.capabilities?.pointerSettings?.kind === "writable" && !state.winMouseLoadedOnce) {
    loadWindowsMouseSettings();
  }
  if (snap.route === "devices/mouse" && state.presence?.mouse_connected && !state.mouseLoadedOnce) {
    loadAttackSharkStatus(false);
  }
  if (snap.route === "devices/native-mouse") {
    if (snap.param) {
      const match = getNonBloodyConfigurableMice().find((d) => d.id === snap.param);
      if (match) {
        state.selectedNativeMouseId = match.id;
        syncNativeMouseDraftFromDevice(match, { force: true });
      }
    }
    loadConfigurableMice({ silent: true });
    renderNativeMouseUI();
  }
  if (snap.baseRoute === "rgb/native" || snap.route === "rgb/native") {
    loadDevicesTab();
  }
  if (snap.route === "audio/apps" && state.capabilities?.perAppMixer?.kind === "writable") {
    loadAppAudioSessions();
  }

  syncControlCenterNavChrome();
  renderTufApplyBar();
  renderOverview();

  if (workspace && typeof options.restoreScrollTop === "number") {
    workspace.scrollTop = options.restoreScrollTop;
  } else {
    scrollRouteFocusAnchor(snap.route);
  }

  if (options.restoreFocusId) {
    const restoreEl = $(options.restoreFocusId);
    if (restoreEl && !restoreEl.classList.contains("hidden")) {
      requestAnimationFrame(() => restoreEl.focus());
    }
  }
}

function openNavDrawer() {
  const sidebar = $("ccSidebar");
  const backdrop = $("ccDrawerBackdrop");
  if (!sidebar || !backdrop) return;
  routeCoord.setNavDrawerOpen(true);
  sidebar.classList.add("is-drawer-open");
  backdrop.classList.remove("hidden");
  const closeBtn = $("btnCloseNavDrawer");
  if (closeBtn) closeBtn.focus();
}

function closeNavDrawer({ restoreFocus = true } = {}) {
  const sidebar = $("ccSidebar");
  const backdrop = $("ccDrawerBackdrop");
  routeCoord.setNavDrawerOpen(false);
  if (sidebar) sidebar.classList.remove("is-drawer-open");
  if (backdrop) backdrop.classList.add("hidden");
  if (restoreFocus) {
    const trigger = $("btnOpenNavDrawer")?.offsetParent
      ? $("btnOpenNavDrawer")
      : $("btnOpenNavDrawerSection");
    if (trigger) trigger.focus();
  }
}

function getActiveAttackSharkDpi(dpiCfg) {
  const stages = Array.isArray(dpiCfg?.stages) ? dpiCfg.stages : [];
  if (!stages.length) return null;
  const idx = Number(dpiCfg.current_stage);
  if (Number.isInteger(idx) && idx >= 0 && idx < stages.length && stages[idx]?.dpi) {
    return stages[idx].dpi;
  }
  const firstEnabled = stages.find((s) => s.enabled && s.dpi);
  return firstEnabled ? firstEnabled.dpi : (stages[0]?.dpi ?? null);
}

function collectFamiliarDevices() {
  const list = [];
  const mouseBattReading = Reading.fromValue(state.mouseBattery?.percent);
  const hsBattReading = Reading.fromValue(state.headsetBattery?.percent);

  if (state.presence?.mouse_connected) {
    const activeDpi = getActiveAttackSharkDpi(state.mouse?.dpi);
    const pollingHz =
      typeof state.mouse?.polling_rate_hz === "number" && state.mouse.polling_rate_hz > 0
        ? state.mouse.polling_rate_hz
        : null;
    const mouseStatus = Reading.hasValue(mouseBattReading)
      ? `${Reading.getValue(mouseBattReading)}%${state.mouseBattery?.state === "charging" ? ` · ${t("ov_stat_charging")}` : ""}`
      : typeof activeDpi === "number"
        ? t("ov_dpi_readout", { dpi: activeDpi })
        : t("ov_stat_connected");
    const mouseMetrics = [];
    if (Reading.hasValue(mouseBattReading)) {
      mouseMetrics.push({
        icon: "battery",
        text: `${Reading.getValue(mouseBattReading)}%${state.mouseBattery?.state === "charging" ? ` · ${t("ov_stat_charging")}` : ""}`,
      });
    }
    if (typeof activeDpi === "number") {
      mouseMetrics.push({ icon: "dpi", text: t("ov_dpi_readout", { dpi: activeDpi }) });
    }
    if (pollingHz !== null) {
      mouseMetrics.push({ icon: null, text: `${pollingHz} Hz` });
    }
    if (!mouseMetrics.length) {
      mouseMetrics.push({ icon: "plug", text: state.mouse?.connection_mode || t("ov_cap_usb_hid") });
    }
    list.push({
      id: "mouse:attack_shark",
      kind: "mouse",
      name: state.mouse?.model || "Attack Shark X11",
      caps: [t("ov_cap_dpi"), t("ov_cap_lighting")],
      connText: state.mouse?.from_cache ? t("mouse_from_cache") : t("ov_stat_connected"),
      connLevel: state.mouse?.from_cache ? "warn" : "ok",
      metrics: mouseMetrics,
      statusText: mouseStatus,
      compactMetric: typeof activeDpi === "number" ? t("ov_dpi_readout", { dpi: activeDpi }) : mouseStatus,
      route: "devices/mouse",
      controllable: true,
      driver: t("devices_sup_native_mouse"),
      transport: state.mouse?.connection_mode || "USB / 2.4GHz",
      vidPid: "1D57:FA60",
    });
  }

  if (state.presence?.bloody_connected) {
    const st = state.bloodyStatus;
    const bloodyStages = Array.isArray(st?.dpi_stages) ? st.dpi_stages : [];
    const bloodyActiveIdx =
      typeof st?.active_stage === "number" &&
      st.active_stage >= 0 &&
      st.active_stage < bloodyStages.length
        ? st.active_stage
        : 0;
    const bloodyDpi =
      typeof st?.current_dpi === "number"
        ? st.current_dpi
        : bloodyStages.length
          ? bloodyStages[bloodyActiveIdx]
          : null;
    const bloodyHz = typeof st?.polling_rate_hz === "number" ? st.polling_rate_hz : null;
    const bloodyPct =
      st?.brightness != null ? `${[0, 33, 66, 100][st.brightness] ?? 100}%` : null;
    const bloodyMetrics = [];
    if (typeof bloodyDpi === "number") {
      bloodyMetrics.push({ icon: "dpi", text: t("ov_dpi_readout", { dpi: bloodyDpi }) });
    }
    if (typeof bloodyHz === "number") {
      bloodyMetrics.push({ icon: null, text: `${bloodyHz} Hz` });
    }
    if (bloodyPct !== null) {
      bloodyMetrics.push({ icon: "sun", text: bloodyPct });
    }
    if (!bloodyMetrics.length) {
      bloodyMetrics.push({ icon: "dpi", text: t("ov_stat_connected") });
    }
    const bloodyStatusText = bloodyMetrics.map((m) => m.text).join(" · ");
    list.push({
      id: "mouse:bloody",
      kind: "mouse",
      name: st?.model || "A4Tech Bloody",
      caps: [t("ov_cap_dpi"), t("ov_cap_lighting")],
      connText: st?.settings_read_live ? t("mouse_source_live") : t("ov_stat_connected"),
      connLevel: "ok",
      metrics: bloodyMetrics,
      statusText: bloodyStatusText,
      compactMetric:
        typeof bloodyDpi === "number"
          ? t("ov_dpi_readout", { dpi: bloodyDpi })
          : bloodyPct || t("ov_stat_connected"),
      route: "devices/bloody",
      controllable: true,
      driver: "Bloody USB HID",
      transport: "USB HID",
      vidPid: st?.pid_hex || "09DA",
    });
  }

  getNonBloodyConfigurableMice().forEach((dev) => {
    const dpiText =
      typeof dev.current_dpi === "number" ? t("ov_dpi_readout", { dpi: dev.current_dpi }) : null;
    const pollingText =
      typeof dev.polling_rate_hz === "number" ? `${dev.polling_rate_hz} Hz` : null;
    const metrics = [];
    if (dpiText) metrics.push({ icon: "dpi", text: dpiText });
    if (pollingText) metrics.push({ icon: null, text: pollingText });
    if (!metrics.length) {
      metrics.push({ icon: "dpi", text: dev.transport || t("ov_stat_connected") });
    }
    const caps = [];
    if (dev.supports_dpi) caps.push(t("ov_cap_dpi"));
    if (dev.supports_polling_rate) caps.push(t("nm_polling_cap"));
    if (!caps.length) caps.push(t("ov_cap_dpi"));
    const statusText = [dpiText, pollingText].filter(Boolean).join(" · ") || t("ov_stat_connected");
    list.push({
      id: `native-mouse:${dev.id}`,
      nativeMouseId: dev.id,
      kind: "mouse",
      name: dev.model_name || dev.brand || t("mouse_tile_default"),
      dpiText,
      pollingText,
      caps,
      connText: dev.settings_read_live ? t("mouse_source_live") : t("ov_stat_connected"),
      connLevel: "ok",
      metrics,
      statusText,
      compactMetric: dpiText || pollingText || t("ov_stat_connected"),
      route: "devices/native-mouse",
      controllable: true,
      driver: dev.brand || dev.driver_id || t("devices_sup_native_mouse"),
      transport: dev.transport || "USB HID",
      vidPid: dev.vid_pid || "—",
    });
  });

  if (state.presence?.tuf_connected) {
    const pct = Reading.fromValue(state.kb?.brightness);
    const brightVal = Reading.hasValue(pct) ? Reading.getValue(pct) : null;
    const brightText = brightVal !== null ? `${brightVal}%` : "";
    const effectName = state.kb?.effect ? String(state.kb.effect) : "static";
    const effectLabel = formatEffectDisplayName(brightVal === 0 ? "off" : effectName);
    const colorLabel = state.kb?.color ? describeRgbColorName(state.kb.color) : "";
    const tufStatus = brightText ? `${effectLabel} · ${brightText}` : effectLabel;
    const tufMetrics = [{ icon: "keyboard", text: effectLabel }];
    if (colorLabel) {
      tufMetrics.push({ icon: "sun", text: colorLabel });
    } else if (brightText) {
      tufMetrics.push({ icon: "sun", text: brightText });
    }
    list.push({
      id: "keyboard:tuf",
      kind: state.motherboard?.is_laptop === false ? "motherboard" : "keyboard",
      name: state.systemModel?.short_name || state.motherboard?.short_name || "ASUS TUF",
      caps: [t("ov_cap_one_zone"), t("ov_cap_color")],
      connText: t("ov_stat_connected"),
      connLevel: "ok",
      metrics: tufMetrics,
      statusText: tufStatus,
      compactMetric: effectLabel,
      route: "rgb/tuf",
      controllable: true,
      driver: "ASUS ATKACPI",
      transport: "ACPI / Embedded",
      vidPid: "—",
    });
  }

  if (state.presence?.motospeed_connected) {
    const motoName = state.presence.motospeed_model || t("moto_tile_default");
    list.push({
      id: "keyboard:motospeed",
      kind: "keyboard",
      name: motoName,
      caps: [t("ov_cap_usb_hid"), t("ov_cap_lighting")],
      connText: t("ov_stat_connected"),
      connLevel: "ok",
      metrics: [{ icon: "keyboard", text: t("ov_cap_usb_hid") }],
      statusText: t("ov_stat_connected"),
      compactMetric: t("ov_stat_connected"),
      route: "rgb/motospeed",
      controllable: true,
      driver: "Motospeed / EVision HID",
      transport: "USB HID",
      vidPid: state.motospeedStatus?.vid_pid || "0C45 / 320F",
    });
  }

  (state.nativeRgbDevices || []).forEach((dev) => {
    list.push({
      id: `native:${dev.id}`,
      kind: dev.category === "mouse" ? "mouse" : dev.category === "headset" ? "headset" : "keyboard",
      name: dev.model_name || dev.brand || t("cc_sub_native_rgb"),
      caps: [t("ov_cap_native_rgb"), t("ov_cap_color")],
      connText: t("ov_stat_ready"),
      connLevel: "ok",
      metrics: [{ icon: "sun", text: t("ov_cap_native_rgb") }],
      statusText: t("ov_stat_ready"),
      compactMetric: t("ov_stat_ready"),
      route: "rgb/native",
      controllable: true,
      driver: dev.brand || "Native HID RGB",
      transport: "USB HID",
      vidPid: dev.vid_pid || "—",
    });
  });

  if (state.presence?.headset_name || state.headsetBattery?.detected) {
    const hsName = (state.headsetBattery?.device_name || state.presence?.headset_name || t("audio_tile_default")).trim();
    let hsStatus = t("ov_batt_unavailable");
    let compactHs = t("ov_stat_connected");
    if (Reading.hasValue(hsBattReading)) {
      const pctVal = Reading.getValue(hsBattReading);
      hsStatus = `${pctVal}%${state.headsetBattery?.is_charging ? ` · ${t("ov_stat_charging")}` : ""}`;
      compactHs = `${pctVal}%`;
    } else if (state.headsetBattery?.is_charging) {
      hsStatus = t("ov_stat_charging");
      compactHs = t("ov_stat_charging");
    }
    list.push({
      id: "audio:headset",
      kind: "headset",
      name: hsName,
      caps: [t("ov_cap_audio"), t("ov_cap_battery")],
      connText: t("ov_stat_connected"),
      connLevel: "ok",
      metrics: [{ icon: "battery", text: hsStatus }],
      statusText: hsStatus,
      compactMetric: compactHs,
      route: "audio/headset",
      controllable: true,
      driver: state.headsetBattery?.connection_type || "Audio / Battery",
      transport: state.headsetBattery?.connection_type || "Audio",
      vidPid: "—",
    });
  }

  (state.gamepad?.devices || []).forEach((gp) => {
    list.push({
      id: `gamepad:${gp.id}`,
      kind: "gamepad",
      name: gp.name || t("gp_tile_default"),
      caps: [t("ov_cap_controller"), t("ov_cap_calibration")],
      connText: t("ov_stat_connected"),
      connLevel: "ok",
      metrics: [{ icon: "gamepad", text: gp.backend || t("ov_cap_controller") }],
      statusText: gp.backend || t("ov_stat_connected"),
      compactMetric: t("ov_stat_connected"),
      route: "devices/gamepad",
      controllable: true,
      driver: gp.backend || "Gamepad",
      transport: "HID / XInput",
      vidPid: "—",
    });
  });

  (state.monitors || []).filter((m) => m.supports_ddc).forEach((mon) => {
    const bReading = Reading.fromValue(mon.brightness);
    const hasBright = Reading.hasValue(bReading);
    const bText = hasBright ? `${Reading.getValue(bReading)}%` : t("ov_cap_ddc");
    const monMetrics = hasBright
      ? [{ icon: "sun", text: `${Reading.getValue(bReading)}%` }, { icon: null, text: t("ov_cap_ddc") }]
      : [{ icon: null, text: t("ov_cap_ddc") }];
    list.push({
      id: `monitor:${mon.id}`,
      kind: "monitor",
      name: mon.name || mon.id,
      caps: [t("ov_cap_ddc"), t("ov_cap_brightness")],
      connText: t("ov_stat_connected"),
      connLevel: "ok",
      metrics: monMetrics,
      statusText: bText,
      compactMetric: bText,
      route: "devices/monitors",
      controllable: true,
      driver: "DDC/CI",
      transport: "DisplayPort / HDMI",
      vidPid: "—",
    });
  });

  if (state.openrgb?.connected && Array.isArray(state.openrgb.devices) && state.openrgb.devices.length) {
    list.push({
      id: "openrgb:server",
      kind: "motherboard",
      name: `OpenRGB (${state.openrgb.devices.length})`,
      caps: [t("ov_cap_sdk"), t("ov_cap_color")],
      connText: t("ov_stat_connected"),
      connLevel: "ok",
      metrics: [{ icon: "sun", text: `${state.openrgb.devices.length} ${t("ov_cap_sdk")}` }],
      statusText: state.openrgb.message || t("ov_stat_connected"),
      compactMetric: `${state.openrgb.devices.length}`,
      route: "rgb/openrgb",
      controllable: true,
      driver: "OpenRGB SDK",
      transport: `${state.openrgb.host || "127.0.0.1"}:${state.openrgb.port || 6742}`,
      vidPid: "—",
    });
  }

  if (
    !state.presence?.mouse_connected &&
    !state.presence?.bloody_connected &&
    getNonBloodyConfigurableMice().length === 0 &&
    state.capabilities?.pointerSettings?.kind === "writable" &&
    state.winMouse?.detected_mouse_name
  ) {
    list.push({
      id: "pointer:windows",
      kind: "mouse",
      name: state.winMouse.detected_mouse_name,
      caps: [t("ov_cap_pointer")],
      connText: t("ov_stat_ready"),
      connLevel: "ok",
      metrics: [{ icon: "dpi", text: `${state.winMouse.pointer_speed ?? 10}/20` }],
      statusText: `${state.winMouse.pointer_speed ?? 10}/20`,
      compactMetric: `${state.winMouse.pointer_speed ?? 10}/20`,
      route: "devices/pointer",
      controllable: true,
      driver: "Windows Pointer",
      transport: "OS Pointer",
      vidPid: state.winMouse.detected_mouse_vid_pid || "—",
    });
  }

  return list;
}

function renderOverviewStatusRow() {
  const mouseBatt = Reading.fromValue(state.mouseBattery?.percent);
  const hsBatt = Reading.fromValue(state.headsetBattery?.percent);

  const mouseDot = $("ovStatMouseDot");
  const mouseTxt = $("ovStatMouseText");
  const mouseBattIco = $("ovStatMouseBattIco");
  if (mouseTxt && mouseDot) {
    if (state.presence?.mouse_connected) {
      mouseDot.className = "ov-status-dot is-ok";
      if (Reading.hasValue(mouseBatt)) {
        mouseTxt.textContent = `${t("ov_stat_connected")} · ${Reading.getValue(mouseBatt)}%`;
        if (mouseBattIco) mouseBattIco.classList.remove("hidden");
      } else {
        mouseTxt.textContent = t("ov_stat_batt_unavailable");
        if (mouseBattIco) mouseBattIco.classList.add("hidden");
      }
    } else if (state.presence?.bloody_connected) {
      mouseDot.className = "ov-status-dot is-ok";
      mouseTxt.textContent = state.bloodyStatus?.model || t("ov_stat_connected");
      if (mouseBattIco) mouseBattIco.classList.add("hidden");
    } else if (getNonBloodyConfigurableMice().length > 0) {
      const nm = getNonBloodyConfigurableMice()[0];
      mouseDot.className = "ov-status-dot is-ok";
      mouseTxt.textContent =
        typeof nm.current_dpi === "number"
          ? `${t("ov_stat_connected")} · ${t("ov_dpi_readout", { dpi: nm.current_dpi })}`
          : t("ov_stat_connected");
      if (mouseBattIco) mouseBattIco.classList.add("hidden");
    } else if (state.winMouse?.detected_mouse_name && state.capabilities?.pointerSettings?.kind === "writable") {
      mouseDot.className = "ov-status-dot is-ok";
      mouseTxt.textContent = state.winMouse.detected_mouse_name;
      if (mouseBattIco) mouseBattIco.classList.add("hidden");
    } else {
      mouseDot.className = "ov-status-dot";
      mouseTxt.textContent = t("ov_stat_mouse_none");
      if (mouseBattIco) mouseBattIco.classList.add("hidden");
    }
  }

  const kbDot = $("ovStatKeyboardDot");
  const kbTxt = $("ovStatKeyboardText");
  if (kbTxt && kbDot) {
    if (state.presence?.tuf_connected) {
      kbDot.className = "ov-status-dot is-ok";
      kbTxt.textContent = t("ov_stat_connected");
    } else if (state.presence?.motospeed_connected) {
      kbDot.className = "ov-status-dot is-ok";
      kbTxt.textContent = state.presence.motospeed_model || t("ov_stat_connected");
    } else {
      kbDot.className = "ov-status-dot";
      kbTxt.textContent = t("ov_stat_kb_none");
    }
  }

  const hsDot = $("ovStatHeadsetDot");
  const hsTxt = $("ovStatHeadsetText");
  const hsBattIco = $("ovStatHeadsetBattIco");
  if (hsTxt && hsDot) {
    if (Reading.hasValue(hsBatt)) {
      hsDot.className = Number(Reading.getValue(hsBatt)) <= 20 && !state.headsetBattery?.is_charging ? "ov-status-dot is-warn" : "ov-status-dot is-ok";
      hsTxt.textContent = `${t("ov_stat_connected")} · ${Reading.getValue(hsBatt)}%`;
      if (hsBattIco) hsBattIco.classList.remove("hidden");
    } else if (state.headsetBattery?.detected && state.headsetBattery?.is_charging) {
      hsDot.className = "ov-status-dot is-ok";
      hsTxt.textContent = `${t("ov_stat_connected")} · ${t("ov_stat_charging")}`;
      if (hsBattIco) hsBattIco.classList.add("hidden");
    } else if (state.presence?.headset_name) {
      hsDot.className = "ov-status-dot is-ok";
      hsTxt.textContent = t("ov_stat_connected");
      if (hsBattIco) hsBattIco.classList.add("hidden");
    } else {
      hsDot.className = "ov-status-dot";
      hsTxt.textContent = t("ov_stat_headset_none");
      if (hsBattIco) hsBattIco.classList.add("hidden");
    }
  }

  const micDot = $("ovStatMicDot");
  const micTxt = $("ovStatMicText");
  const micChip = $("ovStatMic");
  if (micTxt && micDot) {
    micDot.className = state.micMuted ? "ov-status-dot is-off" : "ov-status-dot is-ok";
    micTxt.textContent = state.micMuted ? t("ov_stat_mic_muted") : t("ov_stat_mic_on");
  }
  if (micChip) {
    micChip.title = t(state.micMuted ? "audio_mic_muted_tooltip" : "audio_mic_on_tooltip");
  }
}

let lastOvAudioSig = "";
let lastOvProfileSig = "";
function syncOverviewProfileSelect() {
  const sel = $("ovProfileSelect");
  if (!sel) return;
  const activeGame = state.activeGameProfile && state.activeGameProfile.active
    ? (state.activeGameProfile.rule_name || state.activeGameProfile.exe_name || "")
    : "";
  const pLabels = [t("ov_profile_p1"), t("ov_profile_p2"), t("ov_profile_p3")];
  const sig = `${activeGame}|${pLabels.join("|")}`;
  if (sig !== lastOvProfileSig) {
    lastOvProfileSig = sig;
    const frag = document.createDocumentFragment();
    if (activeGame) {
      const gameOpt = document.createElement("option");
      gameOpt.value = "game:active";
      gameOpt.disabled = true;
      gameOpt.selected = true;
      gameOpt.textContent = activeGame;
      frag.appendChild(gameOpt);
    }
    pLabels.forEach((lbl, idx) => {
      const opt = document.createElement("option");
      opt.value = String(idx);
      opt.textContent = lbl;
      if (!activeGame && Number(state.activeProfile) === idx) opt.selected = true;
      frag.appendChild(opt);
    });
    sel.replaceChildren(frag);
  }
  if (document.activeElement !== sel) {
    sel.value = activeGame ? "game:active" : String(Number(state.activeProfile) || 0);
  }
}

function renderOverviewQuickActions() {
  const caps = state.capabilities || PlatformCapabilities("unknown");
  syncOverviewProfileSelect();
  const audioGroup = $("ovAudioOutputGroup");
  const audioSel = $("ovAudioOutputSelect");
  if (audioGroup && audioSel) {
    const canSwitchAudio = caps.audioOutputSwitch.kind === "writable";
    audioGroup.classList.toggle("hidden", !canSwitchAudio);
    if (canSwitchAudio) {
      const outputs = (state.audioDevices || []).filter((d) => d.kind === "output");
      const sig = outputs.map((d) => `${d.id}|${d.name}|${Boolean(d.is_default)}`).join("\n");
      if (sig !== lastOvAudioSig) {
        lastOvAudioSig = sig;
        const frag = document.createDocumentFragment();
        if (!outputs.length) {
          const opt = document.createElement("option");
          opt.value = "";
          opt.textContent = t("ov_audio_output_empty");
          frag.appendChild(opt);
        } else {
          outputs.forEach((d) => {
            const opt = document.createElement("option");
            opt.value = d.id;
            opt.textContent = d.name;
            if (d.is_default) opt.selected = true;
            frag.appendChild(opt);
          });
        }
        audioSel.replaceChildren(frag);
        audioSel.disabled = outputs.length === 0;
      }
      const curDef = outputs.find((d) => d.is_default);
      if (curDef && audioSel.value !== curDef.id && document.activeElement !== audioSel) {
        audioSel.value = curDef.id;
      }
    }
  }

  const micBtn = $("ovMicMuteBtn");
  const micSr = $("ovMicMuteSrText");
  if (micBtn) {
    const muted = Boolean(state.micMuted);
    micBtn.setAttribute("aria-pressed", muted ? "true" : "false");
    micBtn.classList.toggle("is-on", !muted);
    micBtn.classList.toggle("is-muted", muted);
    if (micSr) {
      micSr.textContent = muted ? t("ov_mic_muted") : t("ov_mic_on");
    } else {
      micBtn.textContent = muted ? t("ov_mic_muted") : t("ov_mic_on");
    }
    micBtn.title = t(muted ? "audio_mic_muted_tooltip" : "audio_mic_on_tooltip");
    micBtn.disabled = reqCoord.isPending("mic");
  }

  const tufWrap = $("ovTufBrightWrap");
  const tufFallback = $("ovTufRgbFallback");
  const tufSlider = $("ovTufBrightSlider");
  const tufVal = $("ovTufBrightVal");
  const tufOn = Boolean(state.presence?.tuf_connected);
  if (tufWrap && tufFallback) {
    tufWrap.classList.toggle("hidden", !tufOn);
    tufFallback.classList.toggle("hidden", tufOn);
    if (tufOn && tufSlider && tufVal) {
      const pct = Math.max(0, Math.min(100, Number(state.kb?.brightness ?? 100)));
      if (document.activeElement !== tufSlider) {
        tufSlider.value = String(pct);
      }
      tufSlider.style.setProperty("--slider-pct", `${pct}%`);
      tufVal.textContent = `${pct}%`;
    }
  }
}

function renderOverviewRuleBar() {
  const profEl = $("ovRuleProfileText");
  const rgbEl = $("ovRuleRgbText");
  const pwrEl = $("ovRulePowerText");

  if (profEl) {
    const ev = state.activeGameProfile;
    profEl.textContent = ev && ev.active
      ? (ev.rule_name || ev.exe_name || t("ov_no_active_rule"))
      : t("ov_no_active_rule");
  }
  if (rgbEl) {
    const isOff = Number(state.kb?.brightness ?? 100) === 0;
    const effect = state.kb?.effect ? String(state.kb.effect) : "static";
    if (state.presence?.tuf_connected) {
      rgbEl.textContent = formatEffectDisplayName(isOff ? "off" : effect);
    } else if (state.presence?.motospeed_connected) {
      rgbEl.textContent = state.presence.motospeed_model || "Motospeed";
    } else if (state.presence?.mouse_connected) {
      rgbEl.textContent = formatEffectDisplayName(state.mouse?.lighting?.mode || effect);
    } else {
      rgbEl.textContent = t("ov_rgb_target_none");
    }
  }
  if (pwrEl) {
    const plan = state.gameMode?.power_plan;
    pwrEl.textContent = plan === "custom"
      ? t("ov_power_custom")
      : getPowerPlanLabel(plan || "balanced");
  }
}

function renderOverview() {
  const panel = $("tab-overview");
  if (!panel) return;
  const snap = routeCoord.getSnapshot();
  panel.classList.toggle("is-compact", Boolean(snap.compactMode));

  const compactBtn = $("btnToggleCompact");
  if (compactBtn) {
    compactBtn.setAttribute("aria-pressed", snap.compactMode ? "true" : "false");
    compactBtn.textContent = snap.compactMode ? t("ov_full_view_btn") : t("ov_compact_btn");
  }

  renderOverviewStatusRow();
  renderOverviewQuickActions();
  renderOverviewRuleBar();

  const errBox = $("ovDevicesError");
  const errTxt = $("ovDevicesErrorText");
  const firstErr = state.overviewErrors?.overview || state.overviewErrors?.peripherals;
  if (errBox && errTxt) {
    if (firstErr) {
      errTxt.textContent = t("ov_partial_error", { err: firstErr });
      errBox.classList.remove("hidden");
    } else {
      errBox.classList.add("hidden");
    }
  }

  const listEl = $("ovDevicesList");
  const emptyEl = $("ovDevicesEmpty");
  const allBtn = $("btnOvAllDevices");
  if (!listEl || !emptyEl) return;

  if (state.overviewInitialLoading) {
    emptyEl.classList.add("hidden");
    listEl.classList.remove("hidden");
    const frag = document.createDocumentFragment();
    for (let i = 0; i < 3; i += 1) {
      const sk = document.createElement("div");
      sk.className = "ov-skeleton-row";
      const th = document.createElement("div");
      th.className = "ov-skeleton-thumb";
      const lines = document.createElement("div");
      lines.className = "ov-skeleton-lines";
      const b1 = document.createElement("div");
      b1.className = "ov-skeleton-bar";
      const b2 = document.createElement("div");
      b2.className = "ov-skeleton-bar is-short";
      if (i === 0) {
        b1.setAttribute("aria-label", t("ov_searching_devices"));
      }
      lines.append(b1, b2);
      sk.append(th, lines);
      frag.appendChild(sk);
    }
    listEl.replaceChildren(frag);
    if (allBtn) allBtn.textContent = t("ov_all_devices");
    return;
  }

  const familiar = collectFamiliarDevices();
  const totalCount = Math.max(familiar.length, state.peripheralsLoaded ? state.peripherals.length : 0);
  if (allBtn) {
    allBtn.textContent = totalCount > 0 ? t("ov_all_devices_count", { count: totalCount }) : t("ov_all_devices");
  }

  if (!familiar.length) {
    listEl.replaceChildren();
    listEl.classList.add("hidden");
    emptyEl.classList.remove("hidden");
    return;
  }

  emptyEl.classList.add("hidden");
  listEl.classList.remove("hidden");
  const visibleRows = familiar.slice(0, 3);
  const frag = document.createDocumentFragment();

  visibleRows.forEach((item) => {
    const row = document.createElement("div");
    row.className = "ov-device-row";

    const thumb = document.createElement("div");
    thumb.className = "ov-device-thumb";
    thumb.appendChild(createOverviewDeviceThumbnail(item));

    const main = document.createElement("div");
    main.className = "ov-device-main";

    const nameEl = document.createElement("strong");
    nameEl.className = "ov-device-name";
    nameEl.textContent = item.name;
    nameEl.title = item.name;

    const connEl = document.createElement("div");
    connEl.className = "ov-device-conn";
    const connDot = document.createElement("span");
    connDot.className = item.connLevel === "warn" ? "ov-device-conn-dot is-warn" : "ov-device-conn-dot is-ok";
    connDot.setAttribute("aria-hidden", "true");
    const connTxt = document.createElement("span");
    connTxt.textContent = item.connText || t("ov_stat_connected");
    connEl.append(connDot, connTxt);

    const statusEl = document.createElement("div");
    statusEl.className = "ov-device-metrics ov-device-status num-readout";
    if (snap.compactMode) {
      statusEl.textContent = item.compactMetric;
    } else {
      const metrics = Array.isArray(item.metrics) && item.metrics.length
        ? item.metrics
        : [{ icon: null, text: item.statusText }];
      metrics.forEach((m, mIdx) => {
        if (mIdx > 0) {
          const sep = document.createElement("span");
          sep.className = "ov-metric-sep";
          sep.setAttribute("aria-hidden", "true");
          statusEl.appendChild(sep);
        }
        const chip = document.createElement("span");
        chip.className = "ov-metric-chip";
        if (m.icon) {
          chip.appendChild(createMetricIconSvg(m.icon));
        }
        const txt = document.createElement("span");
        txt.textContent = m.text;
        chip.appendChild(txt);
        statusEl.appendChild(chip);
      });
    }

    main.append(nameEl, connEl, statusEl);

    const actionWrap = document.createElement("div");
    actionWrap.className = "ov-device-action";
    const cfgBtn = document.createElement("button");
    cfgBtn.type = "button";
    cfgBtn.className = "cc-btn cc-btn-outline ov-device-btn";
    const cfgLbl = document.createElement("span");
    cfgLbl.textContent = t("cc_configure_btn");
    const chevSvg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    chevSvg.setAttribute("class", "ov-chevron-ico");
    chevSvg.setAttribute("viewBox", "0 0 16 16");
    chevSvg.setAttribute("width", "14");
    chevSvg.setAttribute("height", "14");
    chevSvg.setAttribute("fill", "none");
    chevSvg.setAttribute("stroke", "currentColor");
    chevSvg.setAttribute("stroke-width", "1.8");
    chevSvg.setAttribute("stroke-linecap", "round");
    chevSvg.setAttribute("stroke-linejoin", "round");
    chevSvg.setAttribute("aria-hidden", "true");
    const chevPath = document.createElementNS("http://www.w3.org/2000/svg", "path");
    chevPath.setAttribute("d", "M6 3.5l4.5 4.5L6 12.5");
    chevSvg.appendChild(chevPath);
    cfgBtn.append(cfgLbl, chevSvg);
    cfgBtn.setAttribute("aria-label", `${t("cc_configure_btn")} ${item.name}`);
    cfgBtn.addEventListener("click", () => {
      if (item.nativeMouseId) {
        state.selectedNativeMouseId = item.nativeMouseId;
        syncNativeMouseDraftFromDevice(getSelectedNativeMouse(), { force: true });
      }
      navigateRoute(item.route, {
        fromOverviewCompact: snap.compactMode,
      });
    });
    actionWrap.appendChild(cfgBtn);

    row.append(thumb, main, actionWrap);
    frag.appendChild(row);
  });

  listEl.replaceChildren(frag);
}

function renderUnifiedDevicesInventory() {
  const panel = $("cardUnifiedTargets");
  const listEl = $("unifiedDevicesList");
  const countEl = $("badgeManagedCount");
  if (!panel || !listEl) return;
  if (!CONTROL_CENTER_ENABLED) {
    panel.classList.add("hidden");
    return;
  }

  const familiar = collectFamiliarDevices();
  const q = String(state.devicesSearch || "").trim().toLowerCase();
  const filtered = familiar.filter((item) => {
    if (state.devicesFilter === "controllable" && !item.controllable) return false;
    if (state.devicesFilter === "info" && item.controllable) return false;
    if (q) {
      const hay = `${item.name} ${item.driver} ${item.transport} ${item.vidPid}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  panel.classList.toggle("hidden", familiar.length === 0);
  if (countEl) countEl.textContent = String(filtered.length);

  const frag = document.createDocumentFragment();
  filtered.forEach((item) => {
    const row = document.createElement("div");
    row.className = "cc-unified-row";

    const top = document.createElement("div");
    top.className = "cc-unified-row-top";

    const info = document.createElement("div");
    info.className = "cc-unified-row-info";
    const title = document.createElement("strong");
    title.className = "cc-unified-row-title";
    title.textContent = item.name;
    title.title = item.name;
    const meta = document.createElement("span");
    meta.className = "cc-unified-row-meta";
    meta.textContent = `${item.caps.join(" · ")} — ${item.statusText}`;
    info.append(title, meta);

    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "cc-btn cc-btn-outline cc-btn-sm";
    btn.textContent = item.controllable ? t("cc_configure_btn") : t("devices_details_btn");
    btn.setAttribute("aria-label", `${btn.textContent} ${item.name}`);
    btn.addEventListener("click", () => {
      if (item.nativeMouseId) {
        state.selectedNativeMouseId = item.nativeMouseId;
        syncNativeMouseDraftFromDevice(getSelectedNativeMouse(), { force: true });
      }
      navigateRoute(item.route);
    });

    top.append(info, btn);
    row.appendChild(top);

    const details = document.createElement("details");
    details.className = "cc-details";
    const summary = document.createElement("summary");
    summary.textContent = t("devices_tech_summary");
    const kv = document.createElement("div");
    kv.className = "cc-details-kv";
    const sDriver = document.createElement("span");
    sDriver.textContent = `${t("devices_driver_label")}: ${item.driver}`;
    const sTransport = document.createElement("span");
    sTransport.textContent = `${t("devices_transport_label")}: ${item.transport}`;
    const sVid = document.createElement("span");
    sVid.textContent = `${t("devices_vidpid_label")}: ${item.vidPid}`;
    kv.append(sDriver, sTransport, sVid);
    details.append(summary, kv);
    row.appendChild(details);

    frag.appendChild(row);
  });
  listEl.replaceChildren(frag);
}

async function performToggleMicMute(triggerBtn) {
  const guard = reqCoord.begin("mic", "toggle_mic_mute", "mic");
  if (!guard.allowed) return;
  if (triggerBtn) triggerBtn.disabled = true;
  renderOverviewQuickActions();
  try {
    const muted = Boolean(await invoke("toggle_mic_mute"));
    if (reqCoord.isCurrent("mic", guard.opSeq, "mic", guard.generation)) {
      reqCoord.complete(
        "mic",
        guard.opSeq,
        "mic",
        guard.generation,
        window.DeviceHubCore.RequestState.verified("toggle_mic_mute", "mic", guard.opSeq, muted)
      );
      state.micMuted = muted;
      renderMicMuteUI();
      renderOverview();
      showToast(muted ? t("toast_mic_muted") : t("toast_mic_unmuted"));
    }
  } catch (err) {
    reqCoord.complete(
      "mic",
      guard.opSeq,
      "mic",
      guard.generation,
      window.DeviceHubCore.RequestState.failed("toggle_mic_mute", "mic", guard.opSeq, String(err))
    );
    showToast(t("toast_audio_error", { err }));
  } finally {
    if (triggerBtn) triggerBtn.disabled = false;
    renderOverviewQuickActions();
  }
}

// --- P0 Global Sync Confirmation Dialog ---
function computeSyncTargetFingerprint() {
  const bank = Number(state.activeProfile) || 0;
  return [
    Boolean(state.presence?.tuf_connected),
    Boolean(state.presence?.mouse_connected),
    Boolean(state.presence?.motospeed_connected),
    (state.nativeRgbDevices || []).length,
    Boolean(state.openrgb?.connected),
    state.openrgb?.host || "127.0.0.1",
    state.openrgb?.port || 6742,
    bank,
  ].join("|");
}

function populateSyncDialogScope() {
  const ctx = state.syncDialogContext || {
    source: "overview",
    effect: state.kb.effect,
    color: state.kb.color,
    color2: state.kb.color2,
  };
  const effect = ctx.effect || state.kb.effect || "static";
  const c1Hex = rgbToHex(ctx.color || state.kb.color);
  const c2Hex = rgbToHex(ctx.color2 || state.kb.color2);
  const isDual = effect === "dual-fade" || effect === "dual-pulse" || effect === "audio-reactive";

  const modeEl = $("syncScopeModeVal");
  if (modeEl) {
    modeEl.textContent = isDual ? `${effect} · ${c1Hex} / ${c2Hex}` : `${effect} · ${c1Hex}`;
  }
  const bankEl = $("syncScopeBankVal");
  if (bankEl) {
    bankEl.textContent = `P${(Number(state.activeProfile) || 0) + 1}`;
  }

  const batteryNote = $("syncBatterySourceNote");
  if (batteryNote) {
    batteryNote.classList.toggle("hidden", ctx.source !== "mouse-battery");
  }

  const targetsList = $("syncScopeTargetsList");
  if (targetsList) {
    const items = [];
    const bankNum = (Number(state.activeProfile) || 0) + 1;
    if (state.presence?.tuf_connected) items.push(t("sync_target_tuf", { bank: bankNum }));
    if (state.presence?.mouse_connected) items.push(t("sync_target_mouse"));
    if (state.presence?.motospeed_connected) items.push(t("sync_target_motospeed"));
    if ((state.nativeRgbDevices || []).length > 0) {
      items.push(t("sync_target_native", { count: state.nativeRgbDevices.length }));
    }
    items.push(
      t("sync_target_openrgb", {
        host: state.openrgb?.host || "127.0.0.1",
        port: state.openrgb?.port || 6742,
      })
    );
    if (!state.presence?.tuf_connected && !state.presence?.mouse_connected && !state.presence?.motospeed_connected && !(state.nativeRgbDevices || []).length) {
      items.unshift(t("sync_target_none_known"));
    }
    const frag = document.createDocumentFragment();
    items.forEach((text) => {
      const li = document.createElement("li");
      li.textContent = text;
      frag.appendChild(li);
    });
    targetsList.replaceChildren(frag);
  }
}

function openSyncDialog(options = {}) {
  const dialog = $("modalSyncAll");
  if (!dialog) return;

  state.syncDialogContext = {
    triggerId: options.triggerId || document.activeElement?.id || null,
    source: options.source || "overview",
    effect: options.effect || state.kb.effect || "static",
    color: options.color || { ...state.kb.color },
    color2: options.color2 || { ...state.kb.color2 },
    targetFingerprint: computeSyncTargetFingerprint(),
    requiresReconfirm: false,
  };

  populateSyncDialogScope();
  const changedNotice = $("syncPresenceChangedNotice");
  if (changedNotice) changedNotice.classList.add("hidden");
  const resultBox = $("syncResultBox");
  if (resultBox) {
    resultBox.classList.add("hidden");
    resultBox.classList.remove("is-ok", "is-partial", "is-failed");
  }
  const confirmBtn = $("btnSyncDialogConfirm");
  if (confirmBtn) {
    confirmBtn.disabled = false;
    confirmBtn.textContent = t("sync_dialog_confirm");
  }

  routeCoord.openDialog("modalSyncAll", state.syncDialogContext.triggerId);
  if (!dialog.open && typeof dialog.showModal === "function") {
    dialog.showModal();
  }
  const cancelBtn = $("btnSyncDialogCancel");
  if (cancelBtn) {
    cancelBtn.focus();
    requestAnimationFrame(() => cancelBtn.focus());
  }
}

function closeSyncDialog() {
  const dialog = $("modalSyncAll");
  const { triggerId } = routeCoord.closeDialog();
  const restoreId = state.syncDialogContext?.triggerId || triggerId;
  if (dialog && dialog.open) {
    dialog.close();
  }
  state.syncDialogContext = null;
  if (restoreId) {
    const el = $(restoreId);
    if (el && !el.classList.contains("hidden")) {
      requestAnimationFrame(() => el.focus());
    }
  }
}

function notifySyncDialogIfPresenceChanged() {
  const dialog = $("modalSyncAll");
  if (!dialog || !dialog.open || !state.syncDialogContext) return;
  const nextFp = computeSyncTargetFingerprint();
  if (nextFp === state.syncDialogContext.targetFingerprint) return;

  state.syncDialogContext.targetFingerprint = nextFp;
  state.syncDialogContext.requiresReconfirm = true;
  populateSyncDialogScope();
  const notice = $("syncPresenceChangedNotice");
  if (notice) notice.classList.remove("hidden");
  const resultBox = $("syncResultBox");
  if (resultBox) resultBox.classList.add("hidden");
  const cancelBtn = $("btnSyncDialogCancel");
  if (cancelBtn) cancelBtn.focus();
}

function refreshSyncDialogTextIfOpen() {
  const dialog = $("modalSyncAll");
  if (!dialog || !dialog.open) return;
  populateSyncDialogScope();
}

async function confirmSyncDialog() {
  const ctx = state.syncDialogContext;
  if (!ctx) return;

  const confirmBtn = $("btnSyncDialogConfirm");
  const guard = reqCoord.begin("rgb-global", "sync_all_rgb", "all_compatible");
  if (!guard.allowed) return;

  if (confirmBtn) {
    confirmBtn.disabled = true;
    confirmBtn.textContent = t("sync_dialog_applying");
  }

  try {
    const res = await invoke("sync_all_rgb", {
      color: ctx.color,
      color2: ctx.color2,
      effect: ctx.effect,
    });
    const evaluated = reqCoord.evaluateSyncResult(res, {
      tufExpected: Boolean(state.presence?.tuf_connected),
      mouseExpected: Boolean(state.presence?.mouse_connected),
      openrgbExpected: Boolean(state.openrgb?.connected && state.openrgb?.devices?.length),
    });

    reqCoord.complete(
      "rgb-global",
      guard.opSeq,
      "all_compatible",
      guard.generation,
      evaluated.outcome === "verified"
        ? window.DeviceHubCore.RequestState.verified("sync_all_rgb", "all_compatible", guard.opSeq, evaluated)
        : evaluated.outcome === "partial"
          ? window.DeviceHubCore.RequestState.partial("sync_all_rgb", "all_compatible", guard.opSeq, evaluated)
          : window.DeviceHubCore.RequestState.failed("sync_all_rgb", "all_compatible", guard.opSeq, "no_targets_confirmed")
    );

    const resultBox = $("syncResultBox");
    const heading = $("syncResultHeading");
    const linesEl = $("syncResultLines");
    const detailsWrap = $("syncResultDetailsWrap");
    const detailsEl = $("syncResultDetails");

    if (resultBox && heading && linesEl) {
      resultBox.classList.remove("hidden", "is-ok", "is-partial", "is-failed");
      resultBox.classList.add(
        evaluated.outcome === "verified"
          ? "is-ok"
          : evaluated.outcome === "partial"
            ? "is-partial"
            : "is-failed"
      );
      heading.textContent =
        evaluated.outcome === "verified"
          ? t("sync_result_verified")
          : evaluated.outcome === "partial"
            ? t("sync_result_partial")
            : t("sync_result_failed");

      const lines = [];
      if (evaluated.tufOk) lines.push(t("sync_line_tuf_ok"));
      else if (state.presence?.tuf_connected) lines.push(t("sync_line_tuf_unconfirmed"));

      if (evaluated.mouseOk) lines.push(t("sync_line_mouse_ok"));
      else if (state.presence?.mouse_connected) lines.push(t("sync_line_mouse_unconfirmed"));

      lines.push(
        evaluated.openrgbCount > 0
          ? t("sync_line_openrgb_count", { count: evaluated.openrgbCount })
          : t("sync_line_openrgb_none")
      );

      const frag = document.createDocumentFragment();
      lines.forEach((line) => {
        const li = document.createElement("li");
        li.textContent = line;
        frag.appendChild(li);
      });
      linesEl.replaceChildren(frag);

      if (detailsWrap && detailsEl) {
        if (evaluated.details.length > 0) {
          detailsEl.textContent = evaluated.details.join("\n");
          detailsWrap.classList.remove("hidden");
        } else {
          detailsEl.textContent = "";
          detailsWrap.classList.add("hidden");
        }
      }
    }
    renderOverview();
  } catch (err) {
    reqCoord.complete(
      "rgb-global",
      guard.opSeq,
      "all_compatible",
      guard.generation,
      window.DeviceHubCore.RequestState.failed("sync_all_rgb", "all_compatible", guard.opSeq, String(err))
    );
    const resultBox = $("syncResultBox");
    const heading = $("syncResultHeading");
    const linesEl = $("syncResultLines");
    if (resultBox && heading && linesEl) {
      resultBox.classList.remove("hidden", "is-ok", "is-partial");
      resultBox.classList.add("is-failed");
      heading.textContent = t("sync_result_failed");
      const li = document.createElement("li");
      li.textContent = String(err);
      linesEl.replaceChildren(li);
    }
  } finally {
    if (confirmBtn) {
      confirmBtn.disabled = false;
      confirmBtn.textContent = t("sync_dialog_confirm");
    }
  }
}

function wireControlCenterControls() {
  document.querySelectorAll("#ccNavList .cc-nav-item").forEach((btn) => {
    btn.addEventListener("click", () => {
      navigateRoute(btn.dataset.route || "overview");
    });
  });

  const railToggle = $("btnToggleSidebarRail");
  if (railToggle) {
    railToggle.addEventListener("click", () => {
      const sb = $("ccSidebar");
      if (!sb) return;
      const expanded = sb.classList.toggle("is-rail-expanded");
      railToggle.setAttribute("aria-expanded", expanded ? "true" : "false");
    });
  }

  [$("btnOpenNavDrawer"), $("btnOpenNavDrawerSection")].forEach((btn) => {
    if (btn) btn.addEventListener("click", openNavDrawer);
  });
  const closeDrawerBtn = $("btnCloseNavDrawer");
  if (closeDrawerBtn) {
    closeDrawerBtn.addEventListener("click", () => closeNavDrawer({ restoreFocus: true }));
  }
  const backdrop = $("ccDrawerBackdrop");
  if (backdrop) {
    backdrop.addEventListener("click", () => closeNavDrawer({ restoreFocus: true }));
  }

  const backBtn = $("btnCcBack");
  if (backBtn) {
    backBtn.addEventListener("click", performCcBackNavigation);
  }

  [$("btnOpenWinPointerFromMouse"), $("btnOpenWinPointerFromBloody"), $("btnOpenWinPointerFromNativeMouse")].forEach((btn) => {
    if (btn) {
      btn.addEventListener("click", () => {
        navigateRoute("devices/pointer");
      });
    }
  });

  [$("btnOpenSupportedMiceFromDevices"), $("btnOpenSupportedMiceFromPointer")].forEach((btn) => {
    if (btn) {
      btn.addEventListener("click", () => {
        navigateRoute("devices/native-mouse");
      });
    }
  });

  const draftDlg = $("modalDraftGuard");
  if (draftDlg) {
    draftDlg.addEventListener("cancel", (e) => {
      e.preventDefault();
      closeDraftGuardDialog();
    });
  }
  [$("btnDraftGuardStay"), $("btnDraftGuardClose")].forEach((btn) => {
    if (btn) btn.addEventListener("click", closeDraftGuardDialog);
  });
  const draftDiscardBtn = $("btnDraftGuardDiscard");
  if (draftDiscardBtn) {
    draftDiscardBtn.addEventListener("click", () => {
      const ctx = draftGuardContext;
      if (!ctx) return;
      ctx.draftInfo.onDiscard();
      const proceed = ctx.proceedFn;
      closeDraftGuardDialog();
      proceed();
    });
  }
  const draftApplyBtn = $("btnDraftGuardApply");
  if (draftApplyBtn) {
    draftApplyBtn.addEventListener("click", async () => {
      const ctx = draftGuardContext;
      if (!ctx || ctx.draftInfo.disconnected) return;
      draftApplyBtn.disabled = true;
      try {
        const ok = await ctx.draftInfo.onApply();
        if (ok) {
          const proceed = ctx.proceedFn;
          closeDraftGuardDialog();
          proceed();
        } else {
          const errEl = $("draftGuardError");
          if (errEl && $("modalDraftGuard")?.open) {
            errEl.textContent = state.tufLastApplyFeedback?.text || t("tuf_status_error", { err: "Apply failed" });
            errEl.classList.remove("hidden");
          }
        }
      } finally {
        if ($("modalDraftGuard")?.open) {
          draftApplyBtn.disabled = Boolean(ctx.draftInfo.disconnected);
        }
      }
    });
  }

  const confirmDlg = $("modalConfirmAction");
  if (confirmDlg) {
    confirmDlg.addEventListener("cancel", (e) => {
      e.preventDefault();
      closeConfirmActionDialog();
    });
  }
  [$("btnConfirmActionCancel"), $("btnConfirmActionClose")].forEach((btn) => {
    if (btn) btn.addEventListener("click", closeConfirmActionDialog);
  });
  const confirmSecBtn = $("btnConfirmActionSecondary");
  if (confirmSecBtn) {
    confirmSecBtn.addEventListener("click", () => {
      const fn = confirmActionContext?.onSecondary;
      closeConfirmActionDialog();
      if (fn) fn();
    });
  }
  const confirmProcBtn = $("btnConfirmActionProceed");
  if (confirmProcBtn) {
    confirmProcBtn.addEventListener("click", async () => {
      const fn = confirmActionContext?.onProceed;
      closeConfirmActionDialog();
      if (fn) await fn();
    });
  }

  const compactBtn = $("btnToggleCompact");
  if (compactBtn) {
    compactBtn.addEventListener("click", () => {
      const cur = routeCoord.getSnapshot();
      routeCoord.setCompactMode(!cur.compactMode);
      syncControlCenterNavChrome();
      renderOverview();
    });
  }

  document.querySelectorAll("#ovStatusRow .ov-status-chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      let target = chip.dataset.route || "devices";
      if (chip.id === "ovStatMouse" && !state.presence?.mouse_connected) {
        if (state.presence?.bloody_connected) {
          target = "devices/bloody";
        } else if (getNonBloodyConfigurableMice().length > 0) {
          const firstNm = getNonBloodyConfigurableMice()[0];
          state.selectedNativeMouseId = firstNm.id;
          syncNativeMouseDraftFromDevice(firstNm, { force: true });
          target = "devices/native-mouse";
        } else if (state.capabilities?.pointerSettings?.kind === "writable") {
          target = "devices/pointer";
        } else {
          target = "devices";
        }
      } else if (chip.id === "ovStatKeyboard" && !state.presence?.tuf_connected) {
        target = state.presence?.motospeed_connected ? "rgb/motospeed" : "rgb/tuf";
      }
      navigateRoute(target, { fromOverviewCompact: routeCoord.getSnapshot().compactMode });
    });
  });

  const allDevicesBtn = $("btnOvAllDevices");
  if (allDevicesBtn) {
    allDevicesBtn.addEventListener("click", () => navigateRoute("devices"));
  }

  const openRgbStudioBtn = $("btnOvOpenRgbStudio");
  if (openRgbStudioBtn) {
    openRgbStudioBtn.addEventListener("click", () => navigateRoute("rgb/tuf"));
  }

  const profilesBtn = $("btnOvProfiles");
  if (profilesBtn) {
    profilesBtn.addEventListener("click", () => navigateRoute("profiles"));
  }

  const retryDevicesBtn = $("btnOvRetryDevices");
  if (retryDevicesBtn) {
    retryDevicesBtn.addEventListener("click", () => loadDevicesTab());
  }
  const emptyRefreshBtn = $("btnOvRefreshEmpty");
  if (emptyRefreshBtn) {
    emptyRefreshBtn.addEventListener("click", () => loadDevicesTab());
  }

  const ovAudioSel = $("ovAudioOutputSelect");
  if (ovAudioSel) {
    ovAudioSel.addEventListener("change", async () => {
      const deviceId = ovAudioSel.value;
      if (!deviceId) return;
      const prevDefault = (state.audioDevices || []).find((d) => d.is_default && d.kind === "output")?.id || "";
      const ok = await setDefaultAudioOutput(deviceId);
      if (!ok && prevDefault && Array.from(ovAudioSel.options).some((o) => o.value === prevDefault)) {
        ovAudioSel.value = prevDefault;
      }
    });
  }

  const ovProfileSel = $("ovProfileSelect");
  if (ovProfileSel) {
    ovProfileSel.addEventListener("change", () => {
      const idx = Number(ovProfileSel.value);
      if (Number.isInteger(idx) && idx >= 0 && idx <= 2) {
        selectProfileBank(idx);
      }
    });
  }

  const ovMicBtn = $("ovMicMuteBtn");
  if (ovMicBtn) {
    ovMicBtn.addEventListener("click", () => performToggleMicMute(ovMicBtn));
  }

  const ovBrightSlider = $("ovTufBrightSlider");
  const ovBrightVal = $("ovTufBrightVal");
  if (ovBrightSlider) {
    ovBrightSlider.addEventListener("input", () => {
      const val = Math.max(0, Math.min(100, Number(ovBrightSlider.value) || 0));
      ovBrightSlider.style.setProperty("--slider-pct", `${val}%`);
      if (ovBrightVal) ovBrightVal.textContent = `${val}%`;
      if (!isTufDraftDirty()) {
        state.kb.brightness = val;
        if (val > 0) state.lastNonzeroBrightness = val;
        setActiveInGroup("kbEffectGroup", val === 0 ? "off" : state.kb.effect);
        updateAccentUI();
      }
    });
    ovBrightSlider.addEventListener("change", async () => {
      const val = Math.max(0, Math.min(100, Number(ovBrightSlider.value) || 0));
      if (reqCoord.isPending("rgb-global")) {
        showToast(t("sync_dialog_applying"));
        return;
      }
      const guard = reqCoord.begin("tuf-bright", "set_tuf_brightness", "tuf");
      if (!guard.allowed) return;
      try {
        const applied = await invoke("set_tuf_brightness", { level: val });
        if (typeof applied === "number" && reqCoord.isCurrent("tuf-bright", guard.opSeq, "tuf", guard.generation)) {
          reqCoord.complete("tuf-bright", guard.opSeq, "tuf", guard.generation, RequestState.verified("set_tuf_brightness", "tuf", guard.opSeq, applied));
          state.kb.brightness = applied;
          if (applied > 0) state.lastNonzeroBrightness = applied;
          if (isTufDraftDirty()) {
            state.tufEdit = EditState.conflict(
              state.tufEdit.base,
              state.tufEdit.draft,
              createTufSnapshot(state.kb),
              state.tufEdit.dirtyFields
            );
            renderTufApplyBar();
          } else {
            syncTufEditFromConfirmed();
            setActiveInGroup("kbEffectGroup", applied === 0 ? "off" : state.kb.effect);
            updateAccentUI();
          }
          renderOverview();
        }
      } catch (err) {
        reqCoord.complete("tuf-bright", guard.opSeq, "tuf", guard.generation, RequestState.failed("set_tuf_brightness", "tuf", guard.opSeq, String(err)));
        showToast(t("toast_brightness_error", { err }));
      }
    });
  }

  [$("btnOvSyncAll"), $("btnRgbSyncOpen")].forEach((btn) => {
    if (btn) {
      btn.addEventListener("click", () => {
        openSyncDialog({ triggerId: btn.id, source: btn.id === "btnRgbSyncOpen" ? "rgb-studio" : "overview" });
      });
    }
  });

  document.querySelectorAll("#devicesFilterGroup .cc-filter-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.devicesFilter = btn.dataset.filter || "all";
      document.querySelectorAll("#devicesFilterGroup .cc-filter-btn").forEach((b) => {
        const active = b === btn;
        b.classList.toggle("active", active);
        b.setAttribute("aria-pressed", active ? "true" : "false");
      });
      renderConnectedPeripherals(state.peripherals);
      renderUnifiedDevicesInventory();
    });
  });

  const searchInput = $("devicesSearchInput");
  if (searchInput) {
    searchInput.addEventListener("input", () => {
      state.devicesSearch = searchInput.value || "";
      renderConnectedPeripherals(state.peripherals);
      renderUnifiedDevicesInventory();
    });
  }

  const syncDialog = $("modalSyncAll");
  if (syncDialog) {
    syncDialog.addEventListener("cancel", (e) => {
      e.preventDefault();
      closeSyncDialog();
    });
  }
  [$("btnSyncDialogCancel"), $("btnSyncDialogClose")].forEach((btn) => {
    if (btn) btn.addEventListener("click", closeSyncDialog);
  });
  const syncConfirmBtn = $("btnSyncDialogConfirm");
  if (syncConfirmBtn) {
    syncConfirmBtn.addEventListener("click", confirmSyncDialog);
  }
}

// --- Init (Parallelized startup eliminates sequential IPC waterfalls) ---
async function init() {
  syncShellMode();
  wireControlCenterControls();
  buildKeyboardSvg();
  buildKbTesterGrid();
  drawColorWheel();
  bindGamepadSvgButtons();
  wireGamepadControls();
  setGamepadSkin(state.gamepad.skin);
  drawGamepadSticksFromState();
  renderGamepadGyro(state.gamepad.lastState.gyro);
  renderInputTesterSnapshot(null);
  updateInputTesterCaptureUI();
  if (CONTROL_CENTER_ENABLED) {
    navigateRoute("overview", { pushHistory: false, skipLoad: true });
  }

  try {
    // Pre-fetch browser-guess translations in parallel with backend startup calls
    const guessLang = getBrowserPreferredLang();
    const [overviewRes, , winMouseRes, peripheralsRes, nativeRgbRes, miceRes] = await Promise.allSettled([
      invoke("get_overview"),
      loadTranslations(guessLang),
      invoke("get_windows_mouse_settings"),
      invoke("scan_connected_peripherals"),
      invoke("scan_native_rgb_devices"),
      safeInvoke("list_configurable_mice", undefined, null),
    ]);

    if (overviewRes.status !== "fulfilled") {
      state.overviewInitialLoading = false;
      state.overviewErrors.overview = String(overviewRes.reason);
      renderOverview();
      throw overviewRes.reason;
    }
    const overview = overviewRes.value;
    state.overviewInitialLoading = false;
    state.overviewErrors.overview = null;

    state.platform = overview.platform || "windows";
    document.body.dataset.platform = state.platform;
    state.hotkeyStatus = overview.hotkey_status || [];
    state.motherboard = overview.motherboard || null;
    state.systemModel = overview.system_model || null;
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

    await applyLoadedConfigToUI(overview.config, { isInitialStartup: true });
    if (state.presence.mouse_connected) {
      loadAttackSharkStatus(true, { preserveBattery: true }).catch(() => {});
    }
    if (overview.preferred_headset_id !== undefined && overview.preferred_headset_id !== null) {
      state.preferredHeadsetId = overview.preferred_headset_id;
    }
    $("prefAutostart").checked = Boolean(overview.autostart_enabled);

    const verEl = $("lblAppVersion");
    if (overview.app_version) {
      verEl.textContent = `v${overview.app_version}`;
      verEl.classList.remove("hidden");
    } else {
      verEl.textContent = "";
      verEl.classList.add("hidden");
    }

    if (winMouseRes.status === "fulfilled" && winMouseRes.value) {
      renderWindowsMouseUI(winMouseRes.value);
    } else {
      updateWinMouseLabels();
    }

    if (peripheralsRes.status === "fulfilled" && Array.isArray(peripheralsRes.value)) {
      state.overviewErrors.peripherals = null;
      renderConnectedPeripherals(peripheralsRes.value);
    } else if (peripheralsRes.status === "rejected") {
      state.overviewErrors.peripherals = String(peripheralsRes.reason);
    }

    if (nativeRgbRes.status === "fulfilled" && Array.isArray(nativeRgbRes.value)) {
      renderNativeRgbDevices(nativeRgbRes.value);
    } else {
      updateNativeRgbCountBadge(0);
    }

    if (miceRes.status === "fulfilled" && Array.isArray(miceRes.value)) {
      applyConfigurableMiceList(miceRes.value);
      renderNativeMouseUI();
    }

    if (overview.bloody_connected) {
      loadBloodyStatus().catch(() => {});
    }

    renderSystemModel(state.systemModel);
    applyPlatformUI();
    updateMotospeedLabels();
    renderActiveGameProfileBanner();
    renderMicMuteUI();
    if (state.headsetBattery) renderHeadsetBattery(state.headsetBattery);
    if (state.mouseBattery) renderMouseBattery(state.mouseBattery);
    renderOverview();
    renderUnifiedDevicesInventory();

    // Legacy Startup Auto-Tab (only when Control Center is disabled; Control Center opens Overview)
    if (!CONTROL_CENTER_ENABLED) {
      const initialTab = chooseSmartStartupTab(overview);
      if (initialTab !== "keyboard") {
        const skipLoad =
          (initialTab === "hub" &&
            peripheralsRes.status === "fulfilled" &&
            nativeRgbRes.status === "fulfilled") ||
          (initialTab === "mouse" && !overview.mouse_connected && winMouseRes.status === "fulfilled");
        setActiveTab(initialTab, { skipLoad, hubSub: "devices" });
      }
    }

    // Live sync events from Rust backend
    listen("brightness-changed", (event) => {
      const pct = Number(event.payload);
      if (!Number.isNaN(pct)) {
        const clamped = Math.max(0, Math.min(100, pct));
        state.kb.brightness = clamped;
        if (clamped > 0) state.lastNonzeroBrightness = clamped;
        if (CONTROL_CENTER_ENABLED && isTufDraftDirty()) {
          state.tufEdit = EditState.conflict(
            state.tufEdit.base,
            state.tufEdit.draft,
            createTufSnapshot(state.kb),
            state.tufEdit.dirtyFields
          );
          renderTufApplyBar();
        } else {
          if (CONTROL_CENTER_ENABLED) {
            syncTufEditFromConfirmed();
          }
          setActiveInGroup("kbEffectGroup", clamped === 0 ? "off" : state.kb.effect);
          updateAccentUI();
        }
        renderOverview();
      }
    });

    listen("battery-summary-changed", (event) => {
      if (event.payload?.headset) renderHeadsetBattery(event.payload.headset);
      if (event.payload?.mouse) renderMouseBattery(event.payload.mouse);
      renderOverview();
      renderUnifiedDevicesInventory();
    });

    listen("mouse-dpi-changed", (event) => {
      const payload = event.payload || {};
      const stage = Number(payload.current_stage);
      if (!Number.isInteger(stage) || stage < 0) return;
      if (state.mouse?.dpi) {
        state.mouse.dpi.current_stage = stage;
        if (
          typeof payload.dpi === "number" &&
          state.mouse.dpi.stages?.[stage] &&
          !state.mouseDpiDirty
        ) {
          state.mouse.dpi.stages[stage].dpi = payload.dpi;
        }
      }
      if (state.mouseConfirmed?.dpi) {
        state.mouseConfirmed.dpi.current_stage = stage;
      }
      const grid = $("dpiStagesGrid") || $("mouseDpiGrid");
      if (grid) {
        const cards = grid.querySelectorAll(".dpi-card");
        grid.querySelectorAll('input[name="activeDpiStage"]').forEach((radio, idx) => {
          const active = Number(radio.value) === stage;
          radio.checked = active;
          if (cards[idx]) cards[idx].classList.toggle("is-active", active);
        });
      }
      renderOverview();
      renderUnifiedDevicesInventory();
      syncMouseTileUI();
    });

    listen("mouse-status-changed", (event) => {
      const payload = event.payload;
      if (!payload) return;
      if (!hasDirtyMouseDraft()) {
        renderMouseUI(payload);
        renderOverview();
        renderUnifiedDevicesInventory();
      }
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
      renderOverview();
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
      renderOverview();
    });

    listen("preferences-updated", async () => {
      if (state.isApplyingImportedConfig) return;
      try {
        const freshOverview = await invoke("get_overview");
        if (freshOverview?.platform) {
          state.platform = freshOverview.platform;
          document.body.dataset.platform = state.platform;
        }
        if (freshOverview?.hotkey_status) state.hotkeyStatus = freshOverview.hotkey_status;
        if (freshOverview?.config) await applyLoadedConfigToUI(freshOverview.config);
        applyPlatformUI();
        renderOverview();
        renderUnifiedDevicesInventory();
      } catch (_) {}
    });

    // Non-blocking background load for preferred headset selector, mic status, active game profile, game mode & gamepad status
    loadAudioDevices().catch(() => {});
    refreshMicMuteStatus().catch(() => {});
    loadActiveGameProfile().catch(() => {});
    loadGameModeStatus().catch(() => {});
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
    showAlert(t("toast_init_error", { err }));
  }
}

init();
