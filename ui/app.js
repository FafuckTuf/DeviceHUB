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
  audio_batt_charging: "Charging ⚡",
  toast_error: "Error: {err}",
  toast_prefs_saved: "Settings saved",
  toast_init_error: "Initialization error: {err}",
};

const VALID_LANGS = new Set(["uk", "ru", "en"]);
const LANG_OVERRIDE_KEY = "devicehub_lang_explicit";
const LEGACY_LANG_OVERRIDE_KEY = "asuslighthub_lang_explicit";
const PRESENCE_POLL_MS = 6000;
const WHEEL_APPLY_THROTTLE_MS = 80;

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
  // Respect non-default language already stored in config
  if (cfgLanguage && cfgLanguage !== "uk" && VALID_LANGS.has(cfgLanguage)) {
    return cfgLanguage;
  }
  const nav = (navigator.language || "en").toLowerCase();
  if (nav.startsWith("uk")) return "uk";
  if (nav.startsWith("ru")) return "ru";
  return "en";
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
    syncPresenceUI(state.presence);
    if (state.systemModel) renderSystemModel(state.systemModel);
    if (state.mouse) renderMouseUI(state.mouse);
    if (state.mouseButtons.length) renderMouseButtons(state.mouseButtons);
    if (state.mouseBattery) renderMouseBattery(state.mouseBattery);
    if (state.headsetBattery) renderHeadsetBattery(state.headsetBattery);
    if (state.bloodyStatus) renderBloodyUI(state.bloodyStatus);
    if (state.motospeedStatus) renderMotospeedUI(state.motospeedStatus);
    updateMotospeedLabels();
    if (state.audioDevices.length) {
      renderAudioDevices(state.audioDevices);
      renderPreferredHeadsetOptions(state.audioDevices);
    }
    if (state.openrgb && state.openrgb.message !== undefined) {
      renderOpenRgbUI(state.openrgb);
    }
    updateMouseSliderLabels();
  }
}

function applyTheme(theme) {
  document.body.dataset.theme = theme || "fusion";
}

const state = {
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
  presets: [],
  presence: {
    tuf_connected: false,
    motospeed_connected: false,
    motospeed_model: "",
    mouse_connected: false,
    bloody_connected: false,
    headset_name: null,
  },
  systemModel: null,
  motospeedStatus: null,
  motospeedDirection: 0,
  mouse: null,
  mouseLoadedOnce: false,
  mouseButtons: [],
  mouseBattery: null,
  headsetBattery: null,
  bloodyStatus: null,
  audioDevices: [],
  preferredHeadsetId: "",
  hotkeyStatus: [],
  latestReleaseUrl: "https://github.com/FafuckTuf/ASUSlightHub/releases",
  latestDownloadUrl: null,
  openrgb: { host: "127.0.0.1", port: 6742, connected: false, devices: [] },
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

// --- Render SVG ASUS TUF Keyboard Keys ---
function buildKeyboardSvg() {
  const g = $("kbKeysGroup");
  g.replaceChildren();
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
      g.appendChild(rect);
      x += w + gap;
    });
    y += h + 4;
  });
}

// --- Circular HSV Color Wheel (Pointer Events + Live Throttled Apply) ---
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
  $("wheelCursor").style.left = `${x}px`;
  $("wheelCursor").style.top = `${y}px`;
  $("wheelCursor").style.background = rgbToHex(rgb);
}

let wheelPointerId = null;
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
  const rect = canvas.getBoundingClientRect();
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
  scheduleLiveWheelApply(true);
}

const wheelCanvas = $("colorWheel");
wheelCanvas.addEventListener("pointerdown", (e) => {
  if (e.button !== 0 && e.pointerType === "mouse") return;
  wheelPointerId = e.pointerId;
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

// --- Navigation ---
document.querySelectorAll(".dev-tile").forEach((btn) => {
  btn.addEventListener("click", () => {
    document.querySelectorAll(".dev-tile").forEach((b) => b.classList.remove("active"));
    document.querySelectorAll(".tab-panel").forEach((p) => p.classList.remove("active"));
    btn.classList.add("active");
    const target = btn.dataset.tab;
    const panel = $(`tab-${target}`) || $(`panel-${target}`);
    if (panel) panel.classList.add("active");
    if (target === "motospeed") loadMotospeedStatus();
    if (target === "mouse" && !state.mouseLoadedOnce) loadMouseStatus(false);
    if (target === "bloody") loadBloodyStatus();
    if (target === "audio" || target === "settings") loadAudioDevices();
  });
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

// --- Presets (accessible non-nested <button> elements) ---
function renderPresets() {
  const list = $("presetList");
  list.replaceChildren();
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
    list.appendChild(wrap);
  });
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

// --- Mouse (Attack Shark X11) ---
function updateMouseSliderLabels() {
  $("lblMouseBright").textContent = `${$("mouseBright").value}/8`;
  $("lblMouseSpeed").textContent = `${$("mouseSpeed").value}/5`;
  $("lblMouseDebounce").textContent = `${$("mouseDebounce").value} ${t("mouse_ms")}`;
  $("lblMouseSleep").textContent = `${Number($("mouseSleep").value).toFixed(1)} ${t("mouse_min")}`;
}

function renderDpiStages(dpiConfig) {
  const grid = $("dpiStagesGrid");
  grid.replaceChildren();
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
    const labelText = document.createTextNode(` ${t("dpi_stage_label", { stage: st.stage })}`);
    label.append(chk, labelText);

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
    grid.appendChild(card);
  });
}

function renderMouseUI(m) {
  state.mouse = m;
  $("dotMouse").classList.toggle("online", Boolean(m.connected));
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
  grid.replaceChildren();
  bindings.forEach((b, idx) => {
    const card = document.createElement("div");
    card.className = "dpi-card";

    const head = document.createElement("div");
    head.className = "dpi-card-head";
    const lbl = document.createElement("span");
    lbl.textContent = b.label;
    const slotTag = document.createElement("small");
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
    grid.appendChild(card);
  });
}

async function loadMouseStatus(refresh = false) {
  try {
    const status = await invoke("get_mouse_status", { refresh: Boolean(refresh) });
    state.mouseLoadedOnce = true;
    renderMouseUI(status);
    const profile = getMouseProfile();
    const btns = await invoke("get_mouse_buttons", { profile, refresh: Boolean(refresh) });
    renderMouseButtons(btns);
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

$("btnRefreshMouse").addEventListener("click", () => loadMouseStatus(true));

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
  $("lblMotospeedTile").textContent = modelName.slice(0, 18);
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
  $("bloodyModelTitle").textContent = st.model || "A4Tech Bloody";
  $("lblBloodyTile").textContent = (st.model || "A4Tech Bloody").slice(0, 16);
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

// --- Audio & Preferred Headset Selector (C5) ---
function renderPreferredHeadsetOptions(devices) {
  const sel = $("settingPreferredHeadset");
  if (!sel) return;
  const savedId = state.preferredHeadsetId || "";
  sel.replaceChildren();

  const autoOpt = document.createElement("option");
  autoOpt.value = "";
  autoOpt.textContent = t("preferred_headset_auto");
  sel.appendChild(autoOpt);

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
    sel.appendChild(opt);
  });

  if (!foundSaved && savedId) {
    const missingOpt = document.createElement("option");
    missingOpt.value = savedId;
    missingOpt.textContent = `${t("preferred_headset_saved")} (${savedId.slice(0, 18)})`;
    sel.appendChild(missingOpt);
  }
  sel.value = savedId;
}

function renderAudioDevices(devices) {
  const outList = $("audioOutputsList");
  const inList = $("audioInputsList");
  outList.replaceChildren();
  inList.replaceChildren();

  devices.forEach((dev) => {
    const item = document.createElement("div");
    item.className = `audio-item ${dev.is_headset_match ? "headset" : ""}`;

    const head = document.createElement("div");
    head.className = "audio-head";
    const nameSpan = document.createElement("span");
    nameSpan.textContent = `${dev.is_headset_match ? "🎧 " : ""}${dev.name}`;
    head.appendChild(nameSpan);
    if (dev.is_default) {
      const defPill = document.createElement("span");
      defPill.className = "zone-pill";
      defPill.textContent = t("audio_default_pill");
      head.appendChild(defPill);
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
    lbl.style.cssText = "width:36px;text-align:right;font-size:12px";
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

    (dev.kind === "output" ? outList : inList).appendChild(item);
  });
}

async function loadAudioDevices() {
  try {
    const devices = await invoke("list_audio_devices");
    state.audioDevices = devices;
    renderAudioDevices(devices);
    renderPreferredHeadsetOptions(devices);
  } catch (err) {
    showToast(t("toast_audio_error", { err }));
  }
}

function renderMouseBattery(info) {
  if (!info) return;
  state.mouseBattery = info;
  const sub = $("lblMouseTileSub");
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

    sub.textContent = `🔋 ${info.percent}%${chg}`;
    badge.classList.remove("hidden");
    badge.textContent = `🔋 ${info.percent}%${chg}`;
    stEl.textContent = stateLabel;

    const pctStrong = document.createElement("strong");
    pctStrong.style.color = color;
    pctStrong.textContent = `${info.percent}%`;
    detail.replaceChildren(
      document.createTextNode(t("mouse_batt_detail_prefix")),
      pctStrong,
      document.createTextNode(` (${stateLabel})`)
    );
  } else if (info.connected) {
    sub.textContent = t("mouse_tile_sub_usb");
    badge.classList.remove("hidden");
    badge.textContent = t("mouse_batt_waiting_pill");
    stEl.textContent = t("mouse_batt_connected_mode");
    detail.textContent = t("mouse_batt_connected_detail");
  } else {
    sub.textContent = t("mouse_tile_sub_disc");
    badge.textContent = t("mouse_batt_na_pill");
    stEl.textContent = t("mouse_disconnected");
    detail.textContent = t("mouse_batt_disconnected_detail");
  }
}

function renderHeadsetBattery(info) {
  if (!info) return;
  state.headsetBattery = info;
  const badge = $("badgeHeadsetBatt");
  const status = $("headsetBattStatus");
  const sub = $("lblAudioTileSub");
  if (info.detected && info.percent !== null && info.percent !== undefined) {
    const dev = info.device_name || t("audio_header_default");
    const isChg = Boolean(info.is_charging);
    const chgIcon = isChg ? " ⚡" : "";
    const connType =
      info.connection_type || (info.source === "usb_hid" ? "2.4GHz USB HID" : "Bluetooth");
    badge.textContent = `🔋 ${info.percent}%${chgIcon}`;
    sub.textContent = t("audio_tile_sub_bt", {
      percent: info.percent,
      conn: connType,
      chg: chgIcon,
    });
    const devStrong = document.createElement("strong");
    devStrong.textContent = dev;
    const pctStrong = document.createElement("strong");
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
  } else {
    badge.textContent = t("audio_batt_no_data");
    sub.textContent = t("audio_tile_sub_wasapi");
    status.textContent = t("audio_batt_not_found");
  }
}

$("btnRefreshAudio").addEventListener("click", async () => {
  await loadAudioDevices();
  try {
    renderHeadsetBattery(await invoke("get_headset_battery"));
  } catch (_) {}
});

$("btnCheckHeadsetBatt").addEventListener("click", async () => {
  try {
    const info = await invoke("get_headset_battery");
    renderHeadsetBattery(info);
    showToast(
      info.detected
        ? t("toast_headset_batt", { percent: info.percent })
        : t("toast_headset_batt_missing")
    );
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

// --- OpenRGB & Sync All ---
function renderOpenRgbUI(status) {
  const host = $("openrgbHost").value.trim() || "127.0.0.1";
  const port = Number($("openrgbPort").value) || 6742;

  $("dotOpenRgb").classList.toggle("online", Boolean(status.connected));
  $("badgeOpenRgb").textContent = status.connected ? status.message : t("openrgb_disconnected");
  $("badgeOpenRgb").classList.toggle("online", Boolean(status.connected));

  const list = $("openrgbList");
  list.replaceChildren();
  if (!status.connected || !status.devices || status.devices.length === 0) {
    if (status.message) {
      const p = document.createElement("p");
      p.className = "muted-text";
      p.textContent = status.message;
      list.appendChild(p);
    }
    return;
  }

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
    list.appendChild(row);
  });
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

// --- Hotkey Status (C7) ---
function renderHotkeyStatus(items) {
  const list = $("hotkeyStatusList");
  if (!list) return;
  list.replaceChildren();
  const entries = Array.isArray(items) ? items : [];
  if (!entries.length) {
    const empty = document.createElement("span");
    empty.className = "muted-text";
    empty.textContent = t("hotkey_none");
    list.appendChild(empty);
    return;
  }

  entries.forEach((hk) => {
    const badge = document.createElement("span");
    badge.className = `hotkey-badge ${hk.registered ? "active" : "conflict"}`;
    if (hk.error) badge.title = hk.error;

    const dot = document.createElement("span");
    dot.className = "hotkey-badge-dot";
    dot.setAttribute("aria-hidden", "true");

    const code = document.createElement("code");
    code.textContent = hk.shortcut;

    const status = document.createElement("span");
    status.className = "hotkey-badge-state";
    status.textContent = hk.registered ? t("hotkey_active") : t("hotkey_conflict");

    badge.append(dot, code, status);
    list.appendChild(badge);
  });
}

// --- System Model & Presence Sync ---
function renderSystemModel(model) {
  if (!model) return;
  state.systemModel = model;
  $("lblKbTile").textContent = model.short_name || t("kb_tile_default");
  $("kbModelTitle").textContent = model.display_name || t("kb_model_default");
  if (model.model_code) {
    $("kbModelCode").textContent = model.model_code;
    $("kbModelCode").classList.remove("hidden");
  } else {
    $("kbModelCode").classList.add("hidden");
  }
}

function syncPresenceUI(presence) {
  if (!presence) return;
  state.presence = presence;

  $("dotTuf").classList.toggle("online", Boolean(presence.tuf_connected));
  $("badgeTuf").textContent = presence.tuf_connected
    ? t("tuf_connected")
    : t("tuf_disconnected");
  $("badgeTuf").classList.toggle("online", Boolean(presence.tuf_connected));
  $("lblKbTileSub").textContent = presence.tuf_connected
    ? t("kb_tile_sub_asus")
    : t("kb_tile_sub_no_acpi");
  if ($("tufZoneNote")) {
    $("tufZoneNote").classList.toggle("hidden", !presence.tuf_connected);
  }

  $("dotMouse").classList.toggle("online", Boolean(presence.mouse_connected));
  const hideMouse = state.hideDisconnected && !presence.mouse_connected;
  $("tileMouse").classList.toggle("hidden", hideMouse);
  if (hideMouse && $("tab-mouse").classList.contains("active")) {
    document.querySelector('.dev-tile[data-tab="keyboard"]').click();
  }

  const motoConnected = Boolean(presence.motospeed_connected);
  $("dotMotospeed").classList.toggle("online", motoConnected);
  const motoName = presence.motospeed_model || t("moto_tile_default");
  $("lblMotospeedTile").textContent = motoName.slice(0, 18);
  const hideMoto = state.hideDisconnected && !motoConnected;
  $("navMotospeed").classList.toggle("hidden", hideMoto);
  if (hideMoto && $("panel-motospeed").classList.contains("active")) {
    document.querySelector('.dev-tile[data-tab="keyboard"]').click();
  }

  $("dotBloody").classList.toggle("online", Boolean(presence.bloody_connected));
  const hideBloody = state.hideDisconnected && !presence.bloody_connected;
  $("tileBloody").classList.toggle("hidden", hideBloody);
  if (hideBloody && $("tab-bloody").classList.contains("active")) {
    document.querySelector('.dev-tile[data-tab="keyboard"]').click();
  }

  if (presence.headset_name) {
    const clean = presence.headset_name
      .replace(/^Headphones\s*\((.+)\)$/i, "$1")
      .replace(/^Headset\s*\((.+)\)$/i, "$1")
      .trim();
    $("lblAudioTile").textContent = clean.slice(0, 18);
    $("audioHeaderTitle").textContent = t("audio_header_named", { name: clean });
    const isGt808 = /gt808|onikuma/i.test(presence.headset_name);
    $("gt808InfoBanner").classList.toggle("hidden", !isGt808);
  } else {
    $("lblAudioTile").textContent = t("audio_tile_default");
    $("audioHeaderTitle").textContent = t("audio_header_default");
    $("gt808InfoBanner").classList.add("hidden");
  }
}

// --- Preferences ---
async function savePrefs(options = {}) {
  state.hideDisconnected = $("prefHideDisconnected").checked;
  const lang = $("prefLanguage").value;
  const theme = $("prefTheme").value;
  const preferredHeadsetId = $("settingPreferredHeadset")
    ? $("settingPreferredHeadset").value
    : state.preferredHeadsetId;
  state.preferredHeadsetId = preferredHeadsetId;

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
      language: lang,
      theme: theme,
      preferredHeadsetId: preferredHeadsetId,
    });
    const presence = await invoke("get_presence");
    syncPresenceUI(presence);
    if (options.headsetChanged) {
      try {
        renderHeadsetBattery(await invoke("get_headset_battery"));
      } catch (_) {}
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

// --- Open Logs Folder (E1) ---
$("btnOpenLogs").addEventListener("click", async () => {
  try {
    await invoke("open_logs_folder");
    showToast(t("toast_logs_opened"));
  } catch (err) {
    showToast(t("toast_logs_error", { err }));
  }
});

// --- OTA Updates (A2: no downloadUrl arg!) ---
async function runUpdateCheck(silent = false) {
  const msg = $("updateStatusMsg");
  if (!silent) {
    msg.classList.remove("hidden");
    msg.textContent = t("toast_checking_updates");
  }
  try {
    const res = await invoke("check_updates");
    state.latestReleaseUrl = res.release_url;
    state.latestDownloadUrl = res.download_url || null;
    if (res.update_available || !silent) {
      msg.classList.remove("hidden");
      msg.textContent = res.message;
    }
    $("btnOpenUpdate").classList.toggle("hidden", !res.update_available);
    if (res.update_available) {
      $("btnTabSettings").style.borderColor = "var(--fusion)";
      showToast(t("toast_update_available_hint", { msg: res.message }));
    } else if (!silent) {
      showToast(res.message);
    }
  } catch (err) {
    if (!silent) msg.textContent = t("toast_error", { err });
  }
}

$("btnCheckUpdates").addEventListener("click", () => runUpdateCheck(false));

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
    const isChecksumErr = /sha-?256|checksum/i.test(errStr);
    const displayMsg = isChecksumErr ? t("toast_ota_no_checksum") : t("toast_ota_error", { err: errStr });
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
$("prefLanguage").addEventListener("change", () => savePrefs({ explicitLangChange: true }));
$("prefTheme").addEventListener("change", () => savePrefs());
$("settingPreferredHeadset").addEventListener("change", () => savePrefs({ headsetChanged: true }));

// --- Lightweight Presence Polling & Visibility Pause (B2) ---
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
}

document.addEventListener("visibilitychange", () => {
  handleVisibilityChange(isAppVisible());
});

// --- Init ---
async function init() {
  buildKeyboardSvg();
  drawColorWheel();
  try {
    const overview = await invoke("get_overview");
    state.hideDisconnected = overview.config.hide_disconnected ?? true;
    state.preferredHeadsetId =
      overview.preferred_headset_id ?? overview.config.preferred_headset_id ?? "";
    state.hotkeyStatus = overview.hotkey_status || [];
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
    };

    const lang = detectInitialLanguage(overview.config.language);
    const theme = overview.config.theme || "fusion";
    $("prefLanguage").value = lang;
    $("prefTheme").value = theme;
    applyTheme(theme);
    await applyLanguage(lang, false);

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
    $("prefAutostart").checked = Boolean(overview.autostart_enabled);

    // E4: strictly display version from backend overview (no hardcoded fallback)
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

    renderSystemModel(state.systemModel);
    syncPresenceUI(state.presence);
    updateAccentUI();
    updateMotospeedLabels();
    if (!overview.tuf_connected && overview.motospeed_connected) {
      const motoNav = $("navMotospeed");
      if (motoNav) motoNav.click();
    }
    renderPresets();
    renderHotkeyStatus(state.hotkeyStatus);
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

    // Live sync when brightness changes via global hotkeys or system tray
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

    listen("window-visibility-changed", (event) => {
      windowVisible = Boolean(event.payload);
      handleVisibilityChange(isAppVisible());
    });

    // Non-blocking background load for preferred headset selector
    loadAudioDevices().catch(() => {});

    // Quiet background OTA update check 4s after launch
    setTimeout(() => runUpdateCheck(true), 4000);

    // Start lightweight 6s presence polling when visible
    if (isAppVisible()) startPresencePolling();
  } catch (err) {
    showToast(t("toast_init_error", { err }));
  }
}

init();
