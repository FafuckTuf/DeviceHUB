const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const I18N = {
  uk: {
    fx_dual_pulse: "Пульс 2 кольорів",
    fx_audio: "У такт музиці",
    fx_battery: "Заряд батареї",
    fx_off: "Вимкнути LED",
    dpi_title: "РІВНІ DPI (50 — 26 000 DPI)",
    save_dpi: "ЗАПИСАТИ DPI",
    mouse_buttons_title: "ПЕРЕНАЗНАЧЕННЯ КНОПОК МИШКИ",
    save_buttons: "ЗАПИСАТИ КНОПКИ",
    settings_title: "НАЛАШТУВАННЯ ASUSLIGHTHUB",
    check_updates: "↻ Перевірити оновлення",
    install_ota: "⬇ Оновити зараз (OTA)",
    lang_label: "МОВА ІНТЕРФЕЙСУ",
    theme_label: "ТЕМА ІНТЕРФЕЙСУ",
    pref_autostart: "Автозапуск разом із Windows",
    pref_autostart_sub: "Автоматично запускати ASUSlightHub при вході в систему",
    pref_tray_icons: "Іконки заряду в панелі задач Windows (біля годинника)",
    pref_tray_icons_sub: "Окремі цифрові іконки заряду гарнітури та мишки прямо в системному треї Windows",
    pref_hide_disc: "Приховувати відключені пристрої (авто-детекція)",
    pref_hide_disc_sub: "При відключенні мишки її вкладка автоматично зникає і з'являється при підключенні",
    pref_min_tray: "Згортати в системний трей при закритті",
    pref_min_tray_sub: "0% навантаження на CPU у фоні та активні хоткеї яскравості",
    pref_restore: "Відновлювати підсвітку при запуску",
    pref_restore_sub: "Автоматично застосовує активний профіль після старту",
    bloody_led_title: "ПІДСВІТКА МИШКИ A4TECH BLOODY (A80 / A70 / A90 / V / R / AL / J)",
    bloody_bright_lbl: "ЯСКРАВІСТЬ ПІДСВІТКИ (REPORT 0x07)",
    bloody_note: "Підтримуються всі мишки A4Tech Bloody (VID 0x09DA: A80, A70, A90, A60, V5/V7/V8/V8M, R3/R7/R8/R70, AL9/AL90, J95S тощо) напряму через USB HID без фірмового ПЗ Bloody 7.",
  },
  ru: {
    fx_dual_pulse: "Пульс 2 цветов",
    fx_audio: "В такт музыке",
    fx_battery: "Заряд батареи",
    fx_off: "Выключить LED",
    dpi_title: "УРОВНИ DPI (50 — 26 000 DPI)",
    save_dpi: "ЗАПИСАТЬ DPI",
    mouse_buttons_title: "ПЕРЕНАЗНАЧЕНИЕ КНОПОК МЫШКИ",
    save_buttons: "ЗАПИСАТЬ КНОПКИ",
    settings_title: "НАСТРОЙКИ ASUSLIGHTHUB",
    check_updates: "↻ Проверить обновления",
    install_ota: "⬇ Обновить сейчас (OTA)",
    lang_label: "ЯЗЫК ИНТЕРФЕЙСА",
    theme_label: "ТЕМА ИНТЕРФЕЙСА",
    pref_autostart: "Автозапуск вместе с Windows",
    pref_autostart_sub: "Автоматически запускать ASUSlightHub при входе в систему",
    pref_tray_icons: "Иконки заряда в панели задач Windows (возле часов)",
    pref_tray_icons_sub: "Отдельные цифровые иконки заряда гарнитуры и мышки прямо в системном трее Windows",
    pref_hide_disc: "Скрывать отключённые устройства (авто-детекция)",
    pref_hide_disc_sub: "При отключении мышки её вкладка автоматически скрывается и появляется при подключении",
    pref_min_tray: "Сворачивать в системный трей при закрытии",
    pref_min_tray_sub: "0% нагрузки на CPU в фоне и активные хоткеи яркости",
    pref_restore: "Восстанавливать подсветку при запуске",
    pref_restore_sub: "Автоматически применяет активный профиль после старта",
    bloody_led_title: "ПОДСВЕТКА МЫШКИ A4TECH BLOODY (A80 / A70 / A90 / V / R / AL / J)",
    bloody_bright_lbl: "ЯРКОСТЬ ПОДСВЕТКИ (REPORT 0x07)",
    bloody_note: "Поддерживаются все мышки A4Tech Bloody (VID 0x09DA: A80, A70, A90, A60, V5/V7/V8/V8M, R3/R7/R8/R70, AL9/AL90, J95S и др.) напрямую через USB HID без фирменного ПО Bloody 7.",
  },
  en: {
    fx_dual_pulse: "2-Color Pulse",
    fx_audio: "Music Reactive",
    fx_battery: "Battery Level",
    fx_off: "Turn LED Off",
    dpi_title: "DPI STAGES (50 — 26,000 DPI)",
    save_dpi: "APPLY DPI",
    mouse_buttons_title: "MOUSE BUTTON REMAPPING",
    save_buttons: "SAVE BUTTONS",
    settings_title: "ASUSLIGHTHUB SETTINGS",
    check_updates: "↻ Check Updates",
    install_ota: "⬇ Update Now (OTA)",
    lang_label: "INTERFACE LANGUAGE",
    theme_label: "INTERFACE THEME",
    pref_autostart: "Start with Windows",
    pref_autostart_sub: "Launch ASUSlightHub automatically on Windows login",
    pref_tray_icons: "Windows Taskbar Battery Icons (near clock)",
    pref_tray_icons_sub: "Separate crisp numeric battery icons for headset and mouse in the system tray",
    pref_hide_disc: "Hide disconnected devices (auto-detect)",
    pref_hide_disc_sub: "Automatically hides mouse tab when unplugged and shows it when reconnected",
    pref_min_tray: "Minimize to system tray on close",
    pref_min_tray_sub: "0% idle CPU usage in background with active global hotkeys",
    pref_restore: "Restore lighting on startup",
    pref_restore_sub: "Automatically applies your active RGB profile on launch",
    bloody_led_title: "A4TECH BLOODY MOUSE LIGHTING (A80 / A70 / A90 / V / R / AL / J)",
    bloody_bright_lbl: "BACKLIGHT BRIGHTNESS (REPORT 0x07)",
    bloody_note: "Supports all A4Tech Bloody mice (VID 0x09DA: A80, A70, A90, A60, V5/V7/V8/V8M, R3/R7/R8/R70, AL9/AL90, J95S, etc.) natively over USB HID without Bloody 7 software.",
  },
};

function applyLanguage(lang) {
  const dict = I18N[lang] || I18N.uk;
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.dataset.i18n;
    if (dict[key]) el.textContent = dict[key];
  });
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
  hideDisconnected: true,
  activeSlot: 1, // 1 = Color 1, 2 = Color 2
  activeProfile: 0,
  presets: [],
  mouse: null,
  mouseButtons: [],
  latestReleaseUrl: "https://github.com/FafuckTuf/ASUSlightHub/releases",
  latestDownloadUrl: null,
  openrgb: { host: "127.0.0.1", port: 6742, devices: [] },
};

const $ = (id) => document.getElementById(id);

function showToast(msg) {
  const el = $("toast");
  el.textContent = msg;
  el.classList.remove("hidden");
  clearTimeout(showToast._t);
  showToast._t = setTimeout(() => el.classList.add("hidden"), 2500);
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
  let r = 0, g = 0, b = 0;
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
  const rn = r / 255, gn = g / 255, bn = b / 255;
  const max = Math.max(rn, gn, bn), min = Math.min(rn, gn, bn);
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

// --- Render SVG ASUS TUF F17 Keyboard Keys (every row sums to exactly 18.0 units) ---
function buildKeyboardSvg() {
  const g = $("kbKeysGroup");
  g.innerHTML = "";
  const rows = [
    [1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1],
    [1,1,1,1,1,1,1,1,1,1,1,1,1,2,1,1,1],
    [1.5,1,1,1,1,1,1,1,1,1,1,1,1,1.5,1,1,1],
    [1.75,1,1,1,1,1,1,1,1,1,1,1,2.25,1,1,1],
    [2.25,1,1,1,1,1,1,1,1,1,1,2.75,1,1,1],
    [1.25,1.1,1.1,1.15,5.4,1.1,1.1,1,1,1,1.8,1],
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

// --- Circular HSV Color Wheel ---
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

function pickFromWheel(evt, commit) {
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
  if (commit) applyKeyboardRgb();
}

let wheelDragging = false;
$("colorWheel").addEventListener("mousedown", (e) => {
  wheelDragging = true;
  pickFromWheel(e, false);
});
window.addEventListener("mousemove", (e) => {
  if (wheelDragging) pickFromWheel(e, false);
});
window.addEventListener("mouseup", () => {
  if (wheelDragging) {
    wheelDragging = false;
    applyKeyboardRgb();
  }
});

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
    ? "OFF"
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
    $(`tab-${btn.dataset.tab}`).classList.add("active");
    if (btn.dataset.tab === "mouse" && !state.mouse) loadMouseStatus();
    if (btn.dataset.tab === "bloody") loadBloodyStatus();
    if (btn.dataset.tab === "audio") loadAudioDevices();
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
async function applyKeyboardRgb() {
  updateAccentUI();
  try {
    await invoke("set_tuf_rgb", {
      color: state.kb.color,
      color2: state.kb.color2,
      effect: state.kb.effect,
      speed: state.kb.speed,
    });
  } catch (err) {
    showToast(`Помилка TUF RGB: ${err}`);
  }
}

$("btnApplyKbColor").addEventListener("click", () => {
  const rgb = hexToRgb($("kbHexInput").value);
  if (!rgb) return showToast("Невірний HEX-код");
  setActiveColor(rgb);
  applyKeyboardRgb();
  showToast("Колір застосовано");
});

["inR", "inG", "inB"].forEach((id) => {
  $(id).addEventListener("change", () => {
    const rgb = {
      r: Math.max(0, Math.min(255, Number($("inR").value) || 0)),
      g: Math.max(0, Math.min(255, Number($("inG").value) || 0)),
      b: Math.max(0, Math.min(255, Number($("inB").value) || 0)),
    };
    setActiveColor(rgb);
    applyKeyboardRgb();
  });
});

document.querySelectorAll("#quickSwatches .swatch").forEach((btn) => {
  btn.addEventListener("click", () => {
    const rgb = hexToRgb(btn.dataset.hex);
    if (rgb) {
      setActiveColor(rgb);
      applyKeyboardRgb();
    }
  });
});

let brightDebounce = null;
async function applyBrightnessSmooth(level) {
  state.kb.brightness = Math.max(0, Math.min(100, Number(level) || 0));
  updateAccentUI();
  clearTimeout(brightDebounce);
  brightDebounce = setTimeout(async () => {
    try {
      await invoke("set_tuf_brightness", { level: state.kb.brightness });
    } catch (err) {
      showToast(`Помилка яскравості: ${err}`);
    }
  }, 35);
}

$("kbBrightnessSlider").addEventListener("input", (e) => {
  applyBrightnessSmooth(Number(e.target.value));
});

document.querySelectorAll("#kbBrightQuick button").forEach((btn) => {
  btn.addEventListener("click", () => {
    applyBrightnessSmooth(Number(btn.dataset.val));
  });
});

document.querySelectorAll("#kbEffectGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const val = btn.dataset.val;
    setActiveInGroup("kbEffectGroup", val);
    if (val === "off") {
      applyBrightnessSmooth(0);
      return;
    }
    if (state.kb.brightness === 0) {
      state.kb.brightness = 100;
      await invoke("set_tuf_brightness", { level: 100 }).catch(() => {});
    }
    state.kb.effect = val;
    applyKeyboardRgb();
  });
});

document.querySelectorAll("#kbSpeedGroup button").forEach((btn) => {
  btn.addEventListener("click", () => {
    state.kb.speed = btn.dataset.val;
    setActiveInGroup("kbSpeedGroup", state.kb.speed);
    applyKeyboardRgb();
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
      document.querySelectorAll("#profilePills .prof-btn").forEach((b) => {
        b.classList.toggle("active", Number(b.dataset.profile) === idx);
      });
      setActiveInGroup("kbEffectGroup", kb.brightness === 0 ? "off" : kb.effect);
      setActiveInGroup("kbSpeedGroup", kb.speed);
      updateAccentUI();
      showToast(`Профіль P${idx + 1} активовано`);
    } catch (err) {
      showToast(`Помилка профілю: ${err}`);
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
      showToast("Стани живлення оновлено");
    } catch (err) {
      showToast(`Помилка: ${err}`);
    }
  });
});

function renderPresets() {
  const list = $("presetList");
  list.innerHTML = "";
  state.presets.forEach((p) => {
    const hex1 = rgbToHex(p.color);
    const hex2 = rgbToHex(p.color2 || p.color);
    const isDual =
      p.effect === "dual-fade" ||
      p.effect === "dual-pulse" ||
      p.effect === "audio-reactive";
    const bg = isDual ? `linear-gradient(135deg, ${hex1}, ${hex2})` : hex1;
    const chip = document.createElement("div");
    chip.className = "preset-chip";
    const dot = document.createElement("span");
    dot.className = "preset-dot";
    dot.style.background = bg;
    const label = document.createElement("span");
    label.textContent = p.name;
    const delBtn = document.createElement("button");
    delBtn.className = "preset-del";
    delBtn.title = "Видалити";
    delBtn.textContent = "×";
    chip.append(dot, label, delBtn);

    chip.addEventListener("click", async (e) => {
      if (e.target === delBtn) return;
      state.kb.color = p.color;
      state.kb.color2 = p.color2 || p.color;
      state.kb.effect = p.effect;
      if (state.kb.brightness === 0) {
        state.kb.brightness = 100;
        await invoke("set_tuf_brightness", { level: 100 }).catch(() => {});
      }
      setActiveInGroup("kbEffectGroup", p.effect);
      applyKeyboardRgb();
      showToast(`Пресет «${p.name}» активовано`);
    });
    delBtn.addEventListener("click", async () => {
      try {
        state.presets = await invoke("delete_preset", { name: p.name });
        renderPresets();
      } catch (err) {
        showToast(`Помилка: ${err}`);
      }
    });
    list.appendChild(chip);
  });
}

$("btnSavePreset").addEventListener("click", async () => {
  const name = $("presetNameInput").value.trim();
  if (!name) return showToast("Введіть назву пресету");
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
    showToast(`Пресет «${name}» збережено`);
  } catch (err) {
    showToast(`Помилка: ${err}`);
  }
});

// --- Mouse (Attack Shark X11) ---
function renderMouseUI(m) {
  state.mouse = m;
  $("dotMouse").classList.toggle("online", m.connected);
  $("badgeMouse").textContent = m.connected ? `Підключено (${m.connection_mode})` : "Не підключена";
  $("badgeMouse").classList.toggle("online", m.connected);

  if (m.battery_percent !== null && m.battery_percent !== undefined) {
    renderMouseBattery({ connected: m.connected, percent: m.battery_percent, state: m.battery_state });
  }

  setActiveInGroup("mousePollingGroup", m.polling_rate_hz);
  setActiveInGroup("mouseLodGroup", m.dpi.lift_off_distance);
  $("mouseAngleSnap").checked = m.dpi.angle_snap;
  $("mouseMotionSync").checked = m.dpi.motion_sync;
  $("mouseRipple").checked = m.dpi.ripple_control;

  $("mouseLightMode").value = m.lighting.mode;
  $("mouseLightColor").value = rgbToHex(m.lighting.color).toLowerCase();
  $("mouseBright").value = m.lighting.brightness;
  $("lblMouseBright").textContent = `${m.lighting.brightness}/8`;
  $("mouseSpeed").value = m.lighting.led_speed;
  $("lblMouseSpeed").textContent = `${m.lighting.led_speed}/5`;
  $("mouseDebounce").value = m.lighting.debounce_ms;
  $("lblMouseDebounce").textContent = `${m.lighting.debounce_ms} мс`;
  $("mouseSleep").value = m.lighting.sleep_minutes;
  $("lblMouseSleep").textContent = `${m.lighting.sleep_minutes.toFixed(1)} хв`;

  const grid = $("dpiStagesGrid");
  grid.innerHTML = "";
  m.dpi.stages.forEach((st, idx) => {
    const card = document.createElement("div");
    card.className = "dpi-card";
    card.innerHTML = `
      <div class="dpi-card-head">
        <label><input type="checkbox" data-role="en" ${st.enabled ? "checked" : ""} /> Stage ${st.stage}</label>
        <input type="color" data-role="col" value="${rgbToHex(st.color).toLowerCase()}" style="width:26px;height:22px" />
      </div>
      <input type="number" data-role="dpi" min="50" max="26000" step="50" value="${st.dpi}" />
    `;
    card.querySelector('[data-role="en"]').addEventListener("change", (e) => {
      state.mouse.dpi.stages[idx].enabled = e.target.checked;
    });
    card.querySelector('[data-role="col"]').addEventListener("input", (e) => {
      const rgb = hexToRgb(e.target.value);
      if (rgb) state.mouse.dpi.stages[idx].color = rgb;
    });
    card.querySelector('[data-role="dpi"]').addEventListener("change", (e) => {
      state.mouse.dpi.stages[idx].dpi = Math.max(50, Math.min(26000, Number(e.target.value) || 800));
    });
    grid.appendChild(card);
  });
}

const BUTTON_ACTIONS = [
  ["left-click", "Left Click"],
  ["right-click", "Right Click"],
  ["middle-click", "Middle Click"],
  ["forward", "Forward"],
  ["backward", "Backward"],
  ["dpi-cycle", "DPI Cycle"],
  ["dpi-plus", "DPI +"],
  ["dpi-minus", "DPI -"],
  ["double-click", "Double Click"],
  ["fire", "Rapid Fire"],
  ["play-pause", "Play / Pause"],
  ["mute", "Mute Audio"],
  ["volume-up", "Volume +"],
  ["volume-down", "Volume -"],
  ["polling-rate-cycle", "Polling Rate Cycle"],
  ["disabled", "Disabled"],
];

function renderMouseButtons(bindings) {
  state.mouseButtons = bindings;
  const grid = $("mouseButtonsGrid");
  if (!grid) return;
  grid.innerHTML = "";
  bindings.forEach((b, idx) => {
    const card = document.createElement("div");
    card.className = "dpi-card";
    const opts = BUTTON_ACTIONS.map(
      ([val, lbl]) => `<option value="${val}" ${b.action === val ? "selected" : ""}>${lbl}</option>`
    ).join("");
    card.innerHTML = `
      <div class="dpi-card-head"><span>${b.label}</span><small style="color:var(--muted)">#${b.slot}</small></div>
      <select data-idx="${idx}">${opts}</select>
    `;
    card.querySelector("select").addEventListener("change", (e) => {
      state.mouseButtons[idx].action = e.target.value;
    });
    grid.appendChild(card);
  });
}

async function loadMouseStatus() {
  try {
    renderMouseUI(await invoke("get_mouse_status"));
    const btns = await invoke("get_mouse_buttons", { profile: 1 });
    renderMouseButtons(btns);
  } catch (err) {
    showToast(`Помилка мишки: ${err}`);
  }
}

$("btnApplyMouseButtons").addEventListener("click", async () => {
  if (!state.mouseButtons.length) return;
  try {
    await invoke("apply_mouse_buttons", { profile: 1, bindings: state.mouseButtons });
    showToast("Призначення кнопок мишки збережено");
  } catch (err) {
    showToast(`Помилка кнопок: ${err}`);
  }
});

$("btnRefreshMouse").addEventListener("click", loadMouseStatus);

document.querySelectorAll("#mousePollingGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const hz = Number(btn.dataset.val);
    setActiveInGroup("mousePollingGroup", hz);
    try {
      await invoke("apply_mouse_polling", { profile: 1, hz });
      showToast(`Polling rate: ${hz} Hz`);
    } catch (err) {
      showToast(`Помилка: ${err}`);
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
  $(id).addEventListener("input", () => {
    $("lblMouseBright").textContent = `${$("mouseBright").value}/8`;
    $("lblMouseSpeed").textContent = `${$("mouseSpeed").value}/5`;
    $("lblMouseDebounce").textContent = `${$("mouseDebounce").value} мс`;
    $("lblMouseSleep").textContent = `${Number($("mouseSleep").value).toFixed(1)} хв`;
  });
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
      showToast(res.details.join(" · ") || "Режим заряду батареї застосовано");
    } catch (err) {
      showToast(`Помилка: ${err}`);
    }
    return;
  }
  const rgb = hexToRgb($("mouseLightColor").value) || { r: 255, g: 100, b: 0 };
  try {
    await invoke("apply_mouse_lighting", {
      config: {
        profile: 1,
        mode: modeVal,
        led_speed: Number($("mouseSpeed").value),
        brightness: Number($("mouseBright").value),
        color: rgb,
        sleep_minutes: Number($("mouseSleep").value),
        deep_sleep_minutes: 10,
        debounce_ms: Number($("mouseDebounce").value),
      },
    });
    showToast("Підсвітку та таймери мишки збережено");
  } catch (err) {
    showToast(`Помилка: ${err}`);
  }
});

$("btnApplyMouseDpi").addEventListener("click", async () => {
  if (!state.mouse) return;
  state.mouse.dpi.angle_snap = $("mouseAngleSnap").checked;
  state.mouse.dpi.motion_sync = $("mouseMotionSync").checked;
  state.mouse.dpi.ripple_control = $("mouseRipple").checked;
  try {
    await invoke("apply_mouse_dpi", { config: state.mouse.dpi });
    showToast("DPI та параметри сенсора записано");
  } catch (err) {
    showToast(`Помилка DPI: ${err}`);
  }
});

// --- A4Tech Bloody Mouse ---
async function loadBloodyStatus() {
  try {
    const st = await invoke("get_bloody_status");
    $("dotBloody").classList.toggle("online", st.connected);
    $("bloodyModelTitle").textContent = st.model || "A4Tech Bloody";
    $("lblBloodyTile").textContent = (st.model || "A4Tech Bloody").slice(0, 16);
    $("bloodyPidTag").textContent = st.pid_hex || "VID 09DA";
    $("badgeBloody").textContent = st.connected ? "Підключено (USB HID)" : "Не підключена";
    $("badgeBloody").classList.toggle("online", st.connected);
    if (st.brightness !== null && st.brightness !== undefined) {
      setActiveInGroup("bloodyBrightGroup", st.brightness);
      $("lblBloodyBright").textContent = `${[0, 33, 66, 100][st.brightness] ?? 100}%`;
    }
  } catch (err) {
    showToast(`Помилка Bloody: ${err}`);
  }
}

$("btnRefreshBloody").addEventListener("click", loadBloodyStatus);

document.querySelectorAll("#bloodyBrightGroup button").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const level = Number(btn.dataset.val);
    setActiveInGroup("bloodyBrightGroup", level);
    $("lblBloodyBright").textContent = `${[0, 33, 66, 100][level] ?? 100}%`;
    try {
      await invoke("set_bloody_brightness", { level });
      showToast(`Bloody підсвітка: ${[0, 33, 66, 100][level]}%`);
    } catch (err) {
      showToast(`Помилка Bloody: ${err}`);
    }
  });
});

// --- Audio ---
async function loadAudioDevices() {
  try {
    const devices = await invoke("list_audio_devices");
    const outList = $("audioOutputsList");
    const inList = $("audioInputsList");
    outList.innerHTML = "";
    inList.innerHTML = "";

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
        defPill.textContent = "DEFAULT";
        head.appendChild(defPill);
      }

      const controls = document.createElement("div");
      controls.className = "audio-controls";
      const muteBtn = document.createElement("button");
      muteBtn.className = "f-btn ghost";
      muteBtn.textContent = dev.muted ? "🔇" : "🔊";
      const volSlider = document.createElement("input");
      volSlider.type = "range";
      volSlider.min = "0";
      volSlider.max = "100";
      volSlider.value = String(dev.volume_percent);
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
            showToast(`Помилка гучності: ${err}`);
          }
        }, 35);
      });

      let muted = dev.muted;
      muteBtn.addEventListener("click", async () => {
        const nextMuted = !muted;
        try {
          await invoke("set_audio_mute", { deviceId: dev.id, muted: nextMuted });
          muted = nextMuted;
          muteBtn.textContent = muted ? "🔇" : "🔊";
        } catch (err) {
          showToast(`Помилка mute: ${err}`);
        }
      });

      (dev.kind === "output" ? outList : inList).appendChild(item);
    });
  } catch (err) {
    showToast(`Помилка аудіо: ${err}`);
  }
}

function renderMouseBattery(info) {
  if (!info) return;
  const sub = $("lblMouseTileSub");
  const badge = $("badgeBattery");
  const detail = $("mouseBattDetail");
  const stEl = $("mouseBattState");

  if (info.percent !== null && info.percent !== undefined) {
    const isChg = info.state === "charging";
    const isFull = info.state === "full";
    const chg = isChg ? " ⚡" : "";
    const stateLabel = isChg ? "Заряджається ⚡" : isFull ? "Повністю заряджена" : "Робота від акумулятора";
    const color = info.percent <= 20 ? "var(--danger)" : info.percent <= 45 ? "var(--fusion)" : "var(--ok)";

    sub.textContent = `🔋 ${info.percent}%${chg}`;
    badge.classList.remove("hidden");
    badge.textContent = `🔋 ${info.percent}%${chg}`;
    stEl.textContent = stateLabel;
    detail.innerHTML = `Attack Shark X11 — заряд: <strong style="color:${color}">${info.percent}%</strong> (${stateLabel})`;
  } else if (info.connected) {
    sub.textContent = "USB HID";
    badge.classList.remove("hidden");
    badge.textContent = "🔋 Очікування...";
    stEl.textContent = "Підключено (2.4GHz / USB)";
    detail.textContent =
      "Мишка підключена. Очікування телеметрії заряду від донгла (мишка надсилає % автоматично при русі, зарядці або натисканні кнопки DPI).";
  } else {
    sub.textContent = "Відключено";
    badge.textContent = "🔋 --";
    stEl.textContent = "Відключено";
    detail.textContent = "Мишка Attack Shark X11 не підключена.";
  }
}

function renderHeadsetBattery(info) {
  if (!info) return;
  const badge = $("badgeHeadsetBatt");
  const status = $("headsetBattStatus");
  const sub = $("lblAudioTileSub");
  if (info.detected && info.percent !== null && info.percent !== undefined) {
    const dev = info.device_name || "Гарнітура";
    badge.textContent = `🔋 ${info.percent}%`;
    sub.textContent = `🔋 ${info.percent}% · Bluetooth`;
    status.textContent = "";
    const devStrong = document.createElement("strong");
    devStrong.textContent = dev;
    const pctStrong = document.createElement("strong");
    pctStrong.style.color = info.percent <= 20 ? "var(--danger)" : "var(--ok)";
    pctStrong.textContent = `${info.percent}%`;
    status.append(devStrong, " — заряд: ", pctStrong, " (оновлюється автоматично кожні 25 с)");
  } else {
    badge.textContent = "🔋 Немає даних";
    sub.textContent = "WASAPI Audio";
    status.textContent =
      "Заряд Bluetooth-гарнітури не знайдено. Переконайтесь, що навушники підключені через Bluetooth (у режимі 2.4GHz USB-донгла Windows не отримує % заряду).";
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
    showToast(info.detected ? `Заряд гарнітури: ${info.percent}%` : "Bluetooth-заряд не виявлено");
  } catch (err) {
    showToast(`Помилка: ${err}`);
  }
});

$("btnTestBattNotif").addEventListener("click", async () => {
  try {
    await invoke("test_low_battery_notification");
    showToast("Тестове сповіщення Windows надіслано");
  } catch (err) {
    showToast(`Помилка сповіщення: ${err}`);
  }
});

// --- OpenRGB & Sync All ---
async function scanOpenRgb() {
  const host = $("openrgbHost").value.trim() || "127.0.0.1";
  const port = Number($("openrgbPort").value) || 6742;
  const status = await invoke("scan_openrgb", { host, port });
  state.openrgb = status;

  $("dotOpenRgb").classList.toggle("online", status.connected);
  $("badgeOpenRgb").textContent = status.connected ? status.message : "Не підключено";
  $("badgeOpenRgb").classList.toggle("online", status.connected);

  const list = $("openrgbList");
  list.innerHTML = "";
  if (!status.connected || status.devices.length === 0) {
    const p = document.createElement("p");
    p.className = "muted-text";
    p.textContent = status.message;
    list.appendChild(p);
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
    solidBtn.className = "f-btn ghost";
    solidBtn.textContent = "Колір 1";
    const splitBtn = document.createElement("button");
    splitBtn.className = "f-btn primary";
    splitBtn.textContent = "Split 1 + 2";
    actions.append(solidBtn, splitBtn);
    head.append(title, actions);
    row.appendChild(head);

    solidBtn.addEventListener("click", async () => {
      try {
        await invoke("set_openrgb_color", {
          host, port, deviceIndex: dev.index, ledCount: dev.led_count, color: state.kb.color,
        });
        showToast(`Колір 1 застосовано до ${dev.name}`);
      } catch (err) {
        showToast(`OpenRGB помилка: ${err}`);
      }
    });
    splitBtn.addEventListener("click", async () => {
      try {
        await invoke("set_openrgb_split_color", {
          host, port, deviceIndex: dev.index, ledCount: dev.led_count,
          color1: state.kb.color, color2: state.kb.color2,
        });
        showToast(`Split 2-Color застосовано до ${dev.name}`);
      } catch (err) {
        showToast(`OpenRGB помилка: ${err}`);
      }
    });
    list.appendChild(row);
  });
}

$("btnScanOpenRgb").addEventListener("click", scanOpenRgb);

$("btnSyncAll").addEventListener("click", async () => {
  try {
    const res = await invoke("sync_all_rgb", {
      color: state.kb.color,
      color2: state.kb.color2,
      effect: state.kb.effect,
    });
    showToast(res.details.join(" · ") || "Синхронізовано");
  } catch (err) {
    showToast(`Помилка: ${err}`);
  }
});

// --- Preferences & Live Device Visibility ---
function syncDeviceTiles(overview) {
  $("dotTuf").classList.toggle("online", overview.tuf_connected);
  $("badgeTuf").textContent = overview.tuf_connected ? "ATKACPI Підключено" : "ATKACPI не знайдено (не ASUS)";
  $("badgeTuf").classList.toggle("online", overview.tuf_connected);
  $("lblKbTileSub").textContent = overview.tuf_connected ? "ASUS ACPI" : "Без ATKACPI";
  if ($("tufZoneNote")) {
    $("tufZoneNote").classList.toggle("hidden", !overview.tuf_connected);
  }
  if (overview.system_model) {
    $("lblKbTile").textContent = overview.system_model.short_name || "Клавіатура";
    $("kbModelTitle").textContent = overview.system_model.display_name || "Клавіатура ПК";
    if (overview.system_model.model_code) {
      $("kbModelCode").textContent = overview.system_model.model_code;
      $("kbModelCode").classList.remove("hidden");
    } else {
      $("kbModelCode").classList.add("hidden");
    }
  }

  $("dotMouse").classList.toggle("online", overview.mouse_connected);
  const hideMouse = state.hideDisconnected && !overview.mouse_connected;
  $("tileMouse").classList.toggle("hidden", hideMouse);
  if (hideMouse && $("tab-mouse").classList.contains("active")) {
    document.querySelector('.dev-tile[data-tab="keyboard"]').click();
  }

  $("dotBloody").classList.toggle("online", Boolean(overview.bloody_connected));
  const hideBloody = state.hideDisconnected && !overview.bloody_connected;
  $("tileBloody").classList.toggle("hidden", hideBloody);
  if (hideBloody && $("tab-bloody").classList.contains("active")) {
    document.querySelector('.dev-tile[data-tab="keyboard"]').click();
  }

  if (overview.headset_name) {
    const clean = overview.headset_name
      .replace(/^Headphones\s*\((.+)\)$/i, "$1")
      .replace(/^Headset\s*\((.+)\)$/i, "$1")
      .trim();
    $("lblAudioTile").textContent = clean.slice(0, 18);
    $("audioHeaderTitle").textContent = `${clean} та Аудіо`;
    const isGt808 = /gt808|onikuma/i.test(overview.headset_name);
    $("gt808InfoBanner").classList.toggle("hidden", !isGt808);
  } else {
    $("lblAudioTile").textContent = "Аудіо / Навушники";
    $("audioHeaderTitle").textContent = "Гарнітура та Аудіо";
    $("gt808InfoBanner").classList.add("hidden");
  }
  if (overview.headset_battery) {
    renderHeadsetBattery(overview.headset_battery);
  }
  if (overview.mouse_battery) {
    renderMouseBattery(overview.mouse_battery);
  }
}

async function savePrefs() {
  state.hideDisconnected = $("prefHideDisconnected").checked;
  const lang = $("prefLanguage").value;
  const theme = $("prefTheme").value;
  applyLanguage(lang);
  applyTheme(theme);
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
    });
    const overview = await invoke("get_overview");
    syncDeviceTiles(overview);
    showToast("Налаштування збережено");
  } catch (err) {
    showToast(`Помилка: ${err}`);
  }
}

$("prefAutostart").addEventListener("change", async () => {
  const enabled = $("prefAutostart").checked;
  try {
    await invoke("set_autostart", { enabled });
    showToast(enabled ? "Автозапуск із Windows увімкнено" : "Автозапуск вимкнено");
  } catch (err) {
    showToast(`Помилка автозапуску: ${err}`);
  }
});

async function runUpdateCheck(silent = false) {
  const msg = $("updateStatusMsg");
  if (!silent) {
    msg.classList.remove("hidden");
    msg.textContent = "Перевірка OTA-оновлень...";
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
      showToast(`${res.message} — відкрийте ⚙ Налаштування`);
    } else if (!silent) {
      showToast(res.message);
    }
  } catch (err) {
    if (!silent) msg.textContent = `Помилка: ${err}`;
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
  msg.textContent = "Завантаження OTA-оновлення... Програма автоматично перезапуститься.";
  showToast("Завантаження OTA-оновлення...");
  try {
    await invoke("install_ota_update", { downloadUrl: state.latestDownloadUrl });
  } catch (err) {
    btn.disabled = false;
    msg.textContent = `Помилка OTA: ${err}`;
    showToast(`Помилка OTA: ${err}`);
  }
});

$("prefMinimizeTray").addEventListener("change", savePrefs);
$("prefRestoreStartup").addEventListener("change", savePrefs);
$("prefHideDisconnected").addEventListener("change", savePrefs);
$("prefHeadsetLowNotify").addEventListener("change", savePrefs);
$("prefHeadsetLowThreshold").addEventListener("change", savePrefs);
$("prefShowWidget").addEventListener("change", savePrefs);
$("prefLanguage").addEventListener("change", savePrefs);
$("prefTheme").addEventListener("change", savePrefs);

// --- Init ---
async function init() {
  buildKeyboardSvg();
  drawColorWheel();
  try {
    const overview = await invoke("get_overview");
    state.hideDisconnected = overview.config.hide_disconnected ?? true;
    $("prefHideDisconnected").checked = state.hideDisconnected;
    syncDeviceTiles(overview);

    state.kb = overview.config.keyboard;
    state.activeProfile = overview.config.active_profile || 0;
    state.presets = overview.config.presets;
    $("openrgbHost").value = overview.config.openrgb_host;
    $("openrgbPort").value = overview.config.openrgb_port;
    $("prefMinimizeTray").checked = overview.config.minimize_to_tray;
    $("prefRestoreStartup").checked = overview.config.restore_on_startup;
    $("prefHeadsetLowNotify").checked = overview.config.headset_low_battery_notify ?? true;
    $("prefHeadsetLowThreshold").value = String(overview.config.headset_low_battery_threshold ?? 20);
    $("prefShowWidget").checked = overview.config.show_taskbar_widget ?? true;
    $("prefAutostart").checked = Boolean(overview.autostart_enabled);
    $("lblAppVersion").textContent = `v${overview.app_version || "0.2.0"}`;
    const lang = overview.config.language || "uk";
    const theme = overview.config.theme || "fusion";
    $("prefLanguage").value = lang;
    $("prefTheme").value = theme;
    applyLanguage(lang);
    applyTheme(theme);

    $("pwrAwake").checked = state.kb.power.awake;
    $("pwrBoot").checked = state.kb.power.boot;
    $("pwrSleep").checked = state.kb.power.sleep;
    $("pwrShutdown").checked = state.kb.power.shutdown;

    document.querySelectorAll("#profilePills .prof-btn").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.profile) === state.activeProfile);
    });
    setActiveInGroup("kbEffectGroup", state.kb.brightness === 0 ? "off" : state.kb.effect);
    setActiveInGroup("kbSpeedGroup", state.kb.speed);
    updateAccentUI();
    renderPresets();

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
      });
      if (overview.config.mouse.buttons) {
        renderMouseButtons(overview.config.mouse.buttons);
      }
    }

    // Live sync when brightness changes via global hotkeys (Ctrl+Alt+Up/Down/L) or system tray
    listen("brightness-changed", (event) => {
      const pct = Number(event.payload);
      if (!Number.isNaN(pct)) {
        state.kb.brightness = Math.max(0, Math.min(100, pct));
        setActiveInGroup("kbEffectGroup", state.kb.brightness === 0 ? "off" : state.kb.effect);
        updateAccentUI();
      }
    });

    // Live battery updates for BOTH mouse and headset
    listen("battery-summary-changed", (event) => {
      if (event.payload?.headset) renderHeadsetBattery(event.payload.headset);
      if (event.payload?.mouse) renderMouseBattery(event.payload.mouse);
    });
    listen("widget-visibility-changed", (event) => {
      $("prefShowWidget").checked = Boolean(event.payload);
    });

    // Quiet background OTA update check 4s after launch
    setTimeout(() => runUpdateCheck(true), 4000);

    // Live device plug/unplug polling every 3s while window is visible
    setInterval(async () => {
      if (document.hidden) return;
      try {
        const fresh = await invoke("get_overview");
        syncDeviceTiles(fresh);
      } catch (_) {}
    }, 3000);
  } catch (err) {
    showToast(`Помилка ініціалізації: ${err}`);
  }
}

init();
