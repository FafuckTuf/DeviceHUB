// DeviceHUB v2.0.0 — Core State, Capability Matrix, Request Guard & Route Coordinator
// Vanilla JS + JSDoc module loaded before app.js. Zero DOM HTML injection, zero var.

(function initDeviceHubCore(globalScope) {
  "use strict";

  /**
   * @typedef {"unknown"|"windows"|"linux"|"macos"} PlatformKind
   * @typedef {"unknown"|"unsupported"|"readOnly"|"writable"} SupportKind
   * @typedef {{ kind: SupportKind, reason?: string, recoveryHint?: string, constraints?: Record<string, unknown> }} SupportState
   * @typedef {{ kind: "unknown" } | { kind: "cached", value: unknown, updatedAt: number } | { kind: "observed", value: unknown, observedAt: number } | { kind: "configured", value: unknown }} ReadingState
   * @typedef {{ kind: "clean", base: unknown } | { kind: "dirty", base: unknown, draft: unknown, dirtyFields: string[] } | { kind: "conflict", base: unknown, draft: unknown, current: unknown, dirtyFields: string[] }} EditState
   * @typedef {{ kind: "idle"|"pending"|"accepted"|"verified"|"partial"|"failed"|"uncertain", op?: string, target?: string, opSeq?: number, generation?: number, details?: unknown, reason?: string, value?: unknown, startedAt?: number }} RequestState
   */

  function getAdapter() {
    const custom = globalScope.__DEVICEHUB_ADAPTER__;
    if (custom && typeof custom.invoke === "function" && typeof custom.listen === "function") {
      return custom;
    }
    const tauri = globalScope.__TAURI__;
    if (tauri && tauri.core && typeof tauri.core.invoke === "function" && tauri.event && typeof tauri.event.listen === "function") {
      return {
        invoke: (cmd, args) => tauri.core.invoke(cmd, args),
        listen: (eventName, handler) => tauri.event.listen(eventName, handler),
      };
    }
    return {
      invoke: (cmd) => Promise.reject(new Error(`DeviceHUB adapter unavailable for command: ${cmd}`)),
      listen: () => Promise.resolve(() => {}),
    };
  }

  /**
   * Invoke a backend command through the active adapter (mock or Tauri IPC).
   * @param {string} cmd
   * @param {Record<string, unknown>} [args]
   * @returns {Promise<unknown>}
   */
  function invoke(cmd, args) {
    return getAdapter().invoke(cmd, args);
  }

  /**
   * Subscribe to a backend event through the active adapter (mock or Tauri events).
   * @param {string} eventName
   * @param {(event: { payload: unknown }) => void} handler
   * @returns {Promise<() => void>}
   */
  function listen(eventName, handler) {
    return getAdapter().listen(eventName, handler);
  }

  // --- Type-Driven Domain Constructors (Section 6.1) ---

  const Support = Object.freeze({
    /** @param {string} [reason] @returns {SupportState} */
    unknown(reason = "pending_platform") {
      return { kind: "unknown", reason };
    },
    /** @param {string} reason @param {string} [recoveryHint] @returns {SupportState} */
    unsupported(reason, recoveryHint = "") {
      return { kind: "unsupported", reason, recoveryHint };
    },
    /** @param {string} reason @param {string} [recoveryHint] @returns {SupportState} */
    readOnly(reason, recoveryHint = "") {
      return { kind: "readOnly", reason, recoveryHint };
    },
    /** @param {Record<string, unknown>} [constraints] @returns {SupportState} */
    writable(constraints = {}) {
      return { kind: "writable", constraints };
    },
    /** @param {SupportState | null | undefined} state @returns {boolean} */
    isWritable(state) {
      return Boolean(state && state.kind === "writable");
    },
  });

  const Reading = Object.freeze({
    /** @returns {ReadingState} */
    unknown() {
      return { kind: "unknown" };
    },
    /** @param {unknown} value @param {number} [updatedAt] @returns {ReadingState} */
    cached(value, updatedAt = Date.now()) {
      return { kind: "cached", value, updatedAt };
    },
    /** @param {unknown} value @param {number} [observedAt] @returns {ReadingState} */
    observed(value, observedAt = Date.now()) {
      return { kind: "observed", value, observedAt };
    },
    /** @param {unknown} value @returns {ReadingState} */
    configured(value) {
      return { kind: "configured", value };
    },
    /**
     * Strictly preserves numeric 0 while treating null/undefined/NaN as unknown.
     * @param {unknown} value
     * @param {"observed"|"cached"|"configured"} [kind]
     * @param {number} [ts]
     * @returns {ReadingState}
     */
    fromValue(value, kind = "observed", ts = Date.now()) {
      if (value === null || value === undefined) {
        return { kind: "unknown" };
      }
      if (typeof value === "number" && Number.isNaN(value)) {
        return { kind: "unknown" };
      }
      if (kind === "cached") return { kind: "cached", value, updatedAt: ts };
      if (kind === "configured") return { kind: "configured", value };
      return { kind: "observed", value, observedAt: ts };
    },
    /** @param {ReadingState | null | undefined} reading @returns {boolean} */
    hasValue(reading) {
      return Boolean(reading && reading.kind !== "unknown");
    },
    /** @param {ReadingState | null | undefined} reading @param {unknown} [fallback] @returns {unknown} */
    getValue(reading, fallback = null) {
      if (!reading || reading.kind === "unknown") return fallback;
      return reading.value;
    },
  });

  const EditState = Object.freeze({
    /** @param {unknown} base @returns {EditState} */
    clean(base) {
      return { kind: "clean", base };
    },
    /** @param {unknown} base @param {unknown} draft @param {string[]} [dirtyFields] @returns {EditState} */
    dirty(base, draft, dirtyFields = []) {
      return { kind: "dirty", base, draft, dirtyFields: [...dirtyFields] };
    },
    /** @param {unknown} base @param {unknown} draft @param {unknown} current @param {string[]} [dirtyFields] @returns {EditState} */
    conflict(base, draft, current, dirtyFields = []) {
      return { kind: "conflict", base, draft, current, dirtyFields: [...dirtyFields] };
    },
  });

  const RequestState = Object.freeze({
    /** @returns {RequestState} */
    idle() {
      return { kind: "idle" };
    },
    /** @param {string} op @param {string} target @param {number} opSeq @param {number} generation @param {number} [startedAt] @returns {RequestState} */
    pending(op, target, opSeq, generation, startedAt = Date.now()) {
      return { kind: "pending", op, target, opSeq, generation, startedAt };
    },
    /** @param {string} op @param {string} target @param {number} opSeq @param {unknown} [details] @returns {RequestState} */
    accepted(op, target, opSeq, details = null) {
      return { kind: "accepted", op, target, opSeq, details };
    },
    /** @param {string} op @param {string} target @param {number} opSeq @param {unknown} [value] @returns {RequestState} */
    verified(op, target, opSeq, value = null) {
      return { kind: "verified", op, target, opSeq, value };
    },
    /** @param {string} op @param {string} target @param {number} opSeq @param {unknown} details @returns {RequestState} */
    partial(op, target, opSeq, details) {
      return { kind: "partial", op, target, opSeq, details };
    },
    /** @param {string} op @param {string} target @param {number} opSeq @param {string} reason @returns {RequestState} */
    failed(op, target, opSeq, reason) {
      return { kind: "failed", op, target, opSeq, reason };
    },
    /** @param {string} op @param {string} target @param {number} opSeq @param {unknown} lastKnown @param {string} reason @returns {RequestState} */
    uncertain(op, target, opSeq, lastKnown, reason) {
      return { kind: "uncertain", op, target, opSeq, details: lastKnown, reason };
    },
  });

  // --- Platform Capabilities Matrix (Section 8.1) ---

  /**
   * Computes explicit Support states per platform without defaulting to Windows before overview resolves.
   * @param {PlatformKind | string} platform
   * @param {{ tufConnected?: boolean }} [context]
   */
  function PlatformCapabilities(platform, context = {}) {
    const p = platform === "windows" || platform === "linux" || platform === "macos" ? platform : "unknown";

    if (p === "unknown") {
      const unk = Support.unknown("platform_unresolved");
      return {
        platform: "unknown",
        pointerSettings: unk,
        audioOutputSwitch: unk,
        perAppMixer: unk,
        monitorsDdc: unk,
        gameAutomation: unk,
        win32StripAndOverlay: unk,
        stickyKeys: unk,
        trayBatteryWidget: unk,
        gamepadEmulation: unk,
        tufPowerStates: unk,
      };
    }

    const isWin = p === "windows";
    const isLinux = p === "linux";
    const isMac = p === "macos";

    return {
      platform: p,
      pointerSettings: isWin
        ? Support.writable({ speed: [1, 20], scrollLines: [1, 20], doubleClickMs: [200, 900] })
        : Support.unsupported("windows_only", "os_pointer_unavailable"),
      audioOutputSwitch: isWin || isLinux
        ? Support.writable({ backend: isWin ? "wasapi" : "pulse_pipewire" })
        : Support.unsupported("macos_deferred", "audio_switch_macos_unsupported"),
      perAppMixer: isWin || isLinux
        ? Support.writable({ backend: isWin ? "wasapi" : "pulse_pipewire" })
        : Support.unsupported("macos_deferred", "app_mixer_macos_unsupported"),
      monitorsDdc: isWin || isLinux
        ? Support.writable({ backend: isWin ? "dxva2" : "ddcutil" })
        : Support.unsupported("macos_deferred", "monitors_macos_unsupported"),
      gameAutomation: isWin || isLinux
        ? Support.writable({ activeWindowWatcher: true })
        : Support.unsupported("macos_no_active_watcher", "game_automation_macos_manual"),
      win32StripAndOverlay: isWin
        ? Support.writable({ win32Overlay: true })
        : Support.unsupported("windows_only"),
      stickyKeys: isWin
        ? Support.writable({ win32Accessibility: true })
        : Support.unsupported("windows_only"),
      trayBatteryWidget: isMac
        ? Support.unsupported("macos_no_win32_widget")
        : Support.writable({}),
      gamepadEmulation: isWin
        ? Support.writable({ backend: "vigem" })
        : isLinux
          ? Support.writable({ backend: "uinput" })
          : Support.unsupported("macos_no_virtual_gamepad"),
      tufPowerStates: isMac && !context.tufConnected
        ? Support.unsupported("tuf_not_connected")
        : Support.writable({}),
    };
  }

  // --- Request Coordinator (Concurrency Locks, Generations & Stale Rejection) ---

  const RGB_RESOURCES = new Set(["tuf", "motospeed", "native-rgb", "openrgb", "mouse-lighting"]);

  /**
   * Coordinates operation sequences, target connection generations, and conflicting writes.
   */
  function createRequestCoordinator() {
    /** @type {Map<string, number>} */
    const generations = new Map();
    /** @type {Map<string, number>} */
    const seqs = new Map();
    /** @type {Map<string, RequestState>} */
    const requests = new Map();

    function getGeneration(target) {
      return generations.get(target) || 1;
    }

    function bumpGeneration(target) {
      const next = getGeneration(target) + 1;
      generations.set(target, next);
      return next;
    }

    function getRequest(resource) {
      return requests.get(resource) || RequestState.idle();
    }

    function isPending(resource) {
      return getRequest(resource).kind === "pending";
    }

    /**
     * Checks whether a write operation on a resource can begin right now.
     * Blocks individual RGB writes while rgb-global is pending and prevents concurrent duplicate writes.
     * @param {string} resource
     * @param {SupportState | null} [support]
     * @returns {{ allowed: boolean, reason?: string }}
     */
    function canStart(resource, support = null) {
      if (support && support.kind !== "writable") {
        return { allowed: false, reason: support.reason || `support_${support.kind}` };
      }
      if (isPending(resource)) {
        return { allowed: false, reason: "operation_already_pending" };
      }
      if (RGB_RESOURCES.has(resource) && isPending("rgb-global")) {
        return { allowed: false, reason: "global_rgb_sync_pending" };
      }
      if (resource === "rgb-global") {
        for (const res of RGB_RESOURCES) {
          if (isPending(res)) {
            return { allowed: false, reason: `rgb_target_pending:${res}` };
          }
        }
      }
      return { allowed: true };
    }

    /**
     * Attempts to enter pending state for a resource and target.
     * @param {string} resource
     * @param {string} op
     * @param {string} target
     * @param {SupportState | null} [support]
     * @returns {{ allowed: boolean, opSeq: number, generation: number, reason?: string }}
     */
    function begin(resource, op, target, support = null) {
      const check = canStart(resource, support);
      if (!check.allowed) {
        return { allowed: false, opSeq: 0, generation: getGeneration(target), reason: check.reason };
      }
      const opSeq = (seqs.get(resource) || 0) + 1;
      seqs.set(resource, opSeq);
      const generation = getGeneration(target);
      requests.set(resource, RequestState.pending(op, target, opSeq, generation));
      return { allowed: true, opSeq, generation };
    }

    /**
     * Returns true iff this response belongs to the latest opSeq and current target generation.
     * @param {string} resource
     * @param {number} opSeq
     * @param {string} target
     * @param {number} generation
     * @returns {boolean}
     */
    function isCurrent(resource, opSeq, target, generation) {
      const cur = requests.get(resource);
      if (!cur || cur.opSeq !== opSeq) return false;
      return getGeneration(target) === generation;
    }

    /**
     * Finalizes a pending request only if opSeq and generation are still current.
     * @param {string} resource
     * @param {number} opSeq
     * @param {string} target
     * @param {number} generation
     * @param {RequestState} nextState
     * @returns {boolean}
     */
    function complete(resource, opSeq, target, generation, nextState) {
      if (!isCurrent(resource, opSeq, target, generation)) {
        return false;
      }
      requests.set(resource, nextState);
      return true;
    }

    /**
     * Classifies a Rust SyncResult into verified, partial, or failed without hiding missing/failed targets.
     * @param {{ tuf_ok?: boolean, mouse_ok?: boolean, openrgb_count?: number, details?: string[] } | null | undefined} res
     * @param {{ tufExpected?: boolean, mouseExpected?: boolean, openrgbExpected?: boolean }} [expected]
     * @returns {{ outcome: "verified"|"partial"|"failed", tufOk: boolean, mouseOk: boolean, openrgbCount: number, details: string[] }}
     */
    function evaluateSyncResult(res, expected = {}) {
      const tufOk = Boolean(res && res.tuf_ok);
      const mouseOk = Boolean(res && res.mouse_ok);
      const openrgbCount = Math.max(0, Number(res && res.openrgb_count) || 0);
      const details = Array.isArray(res && res.details) ? res.details.map(String) : [];

      const anySuccess = tufOk || mouseOk || openrgbCount > 0;
      const missingExpected =
        (Boolean(expected.tufExpected) && !tufOk) ||
        (Boolean(expected.mouseExpected) && !mouseOk) ||
        (Boolean(expected.openrgbExpected) && openrgbCount === 0);

      if (!anySuccess) {
        return { outcome: "failed", tufOk, mouseOk, openrgbCount, details };
      }
      if (
        missingExpected ||
        details.some((d) =>
          /error|fail|denied|refused|timeout|timed out|not found|disconnected|unavailable|unreachable|unable|cannot|exception|aborted|reset/i.test(
            d
          )
        )
      ) {
        return { outcome: "partial", tufOk, mouseOk, openrgbCount, details };
      }
      return { outcome: "verified", tufOk, mouseOk, openrgbCount, details };
    }

    return {
      getGeneration,
      bumpGeneration,
      getRequest,
      isPending,
      canStart,
      begin,
      isCurrent,
      complete,
      evaluateSyncResult,
    };
  }

  // --- Route Coordinator (Section 3 & 3.1) ---

  const TOP_SECTIONS = Object.freeze([
    "overview",
    "devices",
    "rgb",
    "audio",
    "profiles",
    "lab",
    "settings",
  ]);

  /** @type {Record<string, { section: string, legacyTab: string, legacyHubSub: string | null, focusId: string | null, titleKey: string }>} */
  const ROUTE_TABLE = Object.freeze({
    "overview": { section: "overview", legacyTab: "overview", legacyHubSub: null, focusId: "ovPageTitle", titleKey: "cc_nav_overview" },
    "overview/compact": { section: "overview", legacyTab: "overview", legacyHubSub: null, focusId: "ovPageTitle", titleKey: "cc_nav_overview" },
    "devices": { section: "devices", legacyTab: "hub", legacyHubSub: "devices", focusId: "devicesGrid", titleKey: "cc_nav_devices" },
    "devices/tuf": { section: "devices", legacyTab: "keyboard", legacyHubSub: null, focusId: "powerStatesCard", titleKey: "cc_nav_devices" },
    "devices/mouse": { section: "devices", legacyTab: "mouse", legacyHubSub: null, focusId: "btnRefreshMouse", titleKey: "cc_nav_devices" },
    "devices/pointer": { section: "devices", legacyTab: "mouse", legacyHubSub: null, focusId: "cardWinMouse", titleKey: "cc_sub_pointer" },
    "devices/bloody": { section: "devices", legacyTab: "bloody", legacyHubSub: null, focusId: "bloodyBrightGroup", titleKey: "cc_nav_devices" },
    "devices/native-mouse": { section: "devices", legacyTab: "native-mouse", legacyHubSub: null, focusId: "nmPageTitle", titleKey: "cc_sub_native_mouse" },
    "devices/monitors": { section: "devices", legacyTab: "hub", legacyHubSub: "monitors", focusId: "monitorsList", titleKey: "hub_sub_monitors" },
    "devices/gamepad": { section: "devices", legacyTab: "hub", legacyHubSub: "gamepad", focusId: "gpDeviceSelect", titleKey: "gp_tile_default" },
    "rgb": { section: "rgb", legacyTab: "keyboard", legacyHubSub: null, focusId: "kbEffectGroup", titleKey: "cc_nav_rgb" },
    "rgb/tuf": { section: "rgb", legacyTab: "keyboard", legacyHubSub: null, focusId: "kbEffectGroup", titleKey: "cc_nav_rgb" },
    "rgb/presets": { section: "rgb", legacyTab: "keyboard", legacyHubSub: null, focusId: "presetList", titleKey: "cc_nav_rgb" },
    "rgb/motospeed": { section: "rgb", legacyTab: "motospeed", legacyHubSub: null, focusId: "motoMode", titleKey: "cc_nav_rgb" },
    "rgb/native": { section: "rgb", legacyTab: "hub", legacyHubSub: "devices", focusId: "cardNativeRgb", titleKey: "cc_sub_native_rgb" },
    "rgb/openrgb": { section: "rgb", legacyTab: "hub", legacyHubSub: "openrgb", focusId: "openrgbHost", titleKey: "cc_nav_rgb" },
    "audio": { section: "audio", legacyTab: "audio", legacyHubSub: null, focusId: "audioOutputsList", titleKey: "cc_nav_audio" },
    "audio/outputs": { section: "audio", legacyTab: "audio", legacyHubSub: null, focusId: "audioOutputsList", titleKey: "cc_nav_audio" },
    "audio/inputs": { section: "audio", legacyTab: "audio", legacyHubSub: null, focusId: "audioInputsList", titleKey: "cc_nav_audio" },
    "audio/apps": { section: "audio", legacyTab: "audio", legacyHubSub: null, focusId: "appAudioMixerCard", titleKey: "cc_nav_audio" },
    "audio/headset": { section: "audio", legacyTab: "audio", legacyHubSub: null, focusId: "btnCheckHeadsetBatt", titleKey: "cc_nav_audio" },
    "profiles": { section: "profiles", legacyTab: "hub", legacyHubSub: "games", focusId: "gameProfilesCard", titleKey: "cc_nav_profiles" },
    "profiles/system": { section: "profiles", legacyTab: "hub", legacyHubSub: "games", focusId: "gameModeCard", titleKey: "cc_nav_profiles" },
    "lab": { section: "lab", legacyTab: "hub", legacyHubSub: "tester", focusId: "btnResetInputTester", titleKey: "cc_nav_lab" },
    "lab/mouse": { section: "lab", legacyTab: "hub", legacyHubSub: "tester", focusId: "btnResetInputTester", titleKey: "cc_nav_lab" },
    "lab/keyboard": { section: "lab", legacyTab: "hub", legacyHubSub: "tester", focusId: "btnResetKbTester", titleKey: "cc_nav_lab" },
    "lab/gamepad": { section: "lab", legacyTab: "hub", legacyHubSub: "gamepad", focusId: "gpDeviceSelect", titleKey: "cc_nav_lab" },
    "settings": { section: "settings", legacyTab: "settings", legacyHubSub: null, focusId: "prefLanguage", titleKey: "cc_nav_settings" },
    "settings/general": { section: "settings", legacyTab: "settings", legacyHubSub: null, focusId: "prefLanguage", titleKey: "cc_nav_settings" },
    "settings/shortcuts": { section: "settings", legacyTab: "settings", legacyHubSub: null, focusId: "hotkeyStatusList", titleKey: "cc_nav_settings" },
    "settings/tray": { section: "settings", legacyTab: "settings", legacyHubSub: null, focusId: "prefTaskbarStripRow", titleKey: "cc_nav_settings" },
    "settings/overlay": { section: "settings", legacyTab: "settings", legacyHubSub: null, focusId: "telemetryOverlaySection", titleKey: "cc_nav_settings" },
    "settings/data": { section: "settings", legacyTab: "settings", legacyHubSub: null, focusId: "btnExportConfig", titleKey: "cc_nav_settings" },
    "settings/about": { section: "settings", legacyTab: "settings", legacyHubSub: null, focusId: "btnCheckUpdates", titleKey: "cc_nav_settings" },
  });

  function resolveRouteMeta(rawRoute) {
    const cleaned = String(rawRoute || "overview").trim().replace(/^\/+|\/+$/g, "") || "overview";
    if (ROUTE_TABLE[cleaned]) {
      return { baseRoute: cleaned, param: null, meta: ROUTE_TABLE[cleaned] };
    }
    const parts = cleaned.split("/");
    if (parts.length >= 3) {
      const candidate = `${parts[0]}/${parts[1]}`;
      if (ROUTE_TABLE[candidate]) {
        return { baseRoute: candidate, param: parts.slice(2).join("/"), meta: ROUTE_TABLE[candidate] };
      }
    }
    if (parts.length >= 2 && ROUTE_TABLE[parts[0]]) {
      return { baseRoute: parts[0], param: parts.slice(1).join("/"), meta: ROUTE_TABLE[parts[0]] };
    }
    return { baseRoute: "overview", param: null, meta: ROUTE_TABLE.overview };
  }

  function createRouteCoordinator(initialRoute = "overview") {
    const initial = resolveRouteMeta(initialRoute);
    const navState = {
      route: initial.baseRoute,
      param: initial.param,
      section: initial.meta.section,
      compactMode: initial.baseRoute === "overview/compact",
      returnToCompact: false,
      history: [],
      activeDialog: null,
      navDrawerOpen: false,
    };

    function getSnapshot() {
      return {
        ...navState,
        history: navState.history.map((h) => ({ ...h })),
        meta: resolveRouteMeta(navState.route).meta,
      };
    }

    /**
     * Navigate to a logical route while recording Back history cleanly.
     * @param {string} nextRoute
     * @param {{ pushHistory?: boolean, focusId?: string | null, scrollTop?: number, fromOverviewCompact?: boolean }} [options]
     */
    function navigate(nextRoute, options = {}) {
      const resolved = resolveRouteMeta(nextRoute);
      const pushHistory = options.pushHistory !== false;
      const isOverviewTarget = resolved.meta.section === "overview";

      if (pushHistory && resolved.baseRoute !== navState.route) {
        navState.history.push({
          route: navState.route,
          param: navState.param,
          focusId: options.focusId || null,
          scrollTop: Number(options.scrollTop) || 0,
        });
        if (navState.history.length > 24) {
          navState.history.shift();
        }
      }

      if (resolved.baseRoute === "overview/compact") {
        navState.compactMode = true;
        navState.returnToCompact = false;
      } else if (resolved.baseRoute === "overview") {
        navState.compactMode = false;
        navState.returnToCompact = false;
      } else if (navState.section === "overview" && navState.compactMode) {
        navState.returnToCompact = true;
      } else if (options.fromOverviewCompact) {
        navState.returnToCompact = true;
      }

      if (isOverviewTarget && navState.returnToCompact && resolved.baseRoute === "overview") {
        navState.route = "overview/compact";
        navState.compactMode = true;
        navState.returnToCompact = false;
      } else {
        navState.route = resolved.baseRoute;
      }

      navState.param = resolved.param;
      navState.section = resolved.meta.section;
      return getSnapshot();
    }

    function setCompactMode(enabled) {
      navState.compactMode = Boolean(enabled);
      navState.returnToCompact = false;
      if (navState.section === "overview") {
        navState.route = navState.compactMode ? "overview/compact" : "overview";
      }
      return getSnapshot();
    }

    function canGoBack() {
      return navState.history.length > 0 || navState.section !== "overview";
    }

    function goBack() {
      const prev = navState.history.pop();
      if (prev) {
        let targetRoute = prev.route;
        if (targetRoute === "overview" && navState.returnToCompact) {
          targetRoute = "overview/compact";
        }
        const resolved = resolveRouteMeta(targetRoute);
        navState.route = resolved.baseRoute;
        navState.param = prev.param || null;
        navState.section = resolved.meta.section;
        if (resolved.baseRoute === "overview/compact") {
          navState.compactMode = true;
          navState.returnToCompact = false;
        } else if (resolved.baseRoute === "overview") {
          navState.compactMode = false;
          navState.returnToCompact = false;
        }
        return {
          snapshot: getSnapshot(),
          restoreFocusId: prev.focusId || null,
          restoreScrollTop: prev.scrollTop || 0,
        };
      }

      const fallback = navState.returnToCompact ? "overview/compact" : "overview";
      const snap = navigate(fallback, { pushHistory: false });
      return { snapshot: snap, restoreFocusId: null, restoreScrollTop: 0 };
    }

    function openDialog(dialogId, triggerId = null) {
      navState.activeDialog = { id: dialogId, triggerId };
      return getSnapshot();
    }

    function closeDialog() {
      const closed = navState.activeDialog;
      navState.activeDialog = null;
      return { snapshot: getSnapshot(), triggerId: closed ? closed.triggerId : null };
    }

    function setNavDrawerOpen(open) {
      navState.navDrawerOpen = Boolean(open);
      return getSnapshot();
    }

    /**
     * Layered Escape handling per Section 3.1:
     * recordingHotkey -> activeDialog -> unsavedDraft -> navDrawer -> settings -> compact/overview
     * @param {{ recordingHotkey?: boolean, hasUnsavedPrompt?: boolean }} [ctx]
     * @returns {{ layer: "hotkey"|"dialog"|"unsaved"|"drawer"|"settings"|"back"|"none", triggerId?: string|null }}
     */
    function handleEscape(ctx = {}) {
      if (ctx.recordingHotkey) {
        return { layer: "hotkey" };
      }
      if (navState.activeDialog) {
        const res = closeDialog();
        return { layer: "dialog", triggerId: res.triggerId };
      }
      if (ctx.hasUnsavedPrompt) {
        return { layer: "unsaved" };
      }
      if (navState.navDrawerOpen) {
        setNavDrawerOpen(false);
        return { layer: "drawer" };
      }
      if (navState.section === "settings") {
        const back = goBack();
        return { layer: "settings", triggerId: back.restoreFocusId };
      }
      return { layer: "none" };
    }

    return {
      getSnapshot,
      navigate,
      setCompactMode,
      canGoBack,
      goBack,
      openDialog,
      closeDialog,
      setNavDrawerOpen,
      handleEscape,
    };
  }

  /**
   * Computes requested vs applied DPI stage differences returned by apply_mouse_dpi.
   * @param {Array<{ stage?: number, dpi?: number }>} requested
   * @param {Array<{ stage?: number, dpi?: number }>} applied
   * @returns {Array<{ stage: number, requested: number, applied: number }>}
   */
  function diffDpiStages(requested, applied) {
    if (!Array.isArray(requested) || !Array.isArray(applied)) return [];
    const diffs = [];
    applied.forEach((item, idx) => {
      const req = requested[idx];
      if (!req || typeof item?.dpi !== "number" || typeof req?.dpi !== "number") return;
      if (req.dpi !== item.dpi) {
        diffs.push({
          stage: Number(item.stage) || idx + 1,
          requested: req.dpi,
          applied: item.dpi,
        });
      }
    });
    return diffs;
  }

  globalScope.DeviceHubCore = Object.freeze({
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
    TOP_SECTIONS,
    ROUTE_TABLE,
  });
})(typeof window !== "undefined" ? window : globalThis);
