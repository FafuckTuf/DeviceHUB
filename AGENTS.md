# AGENTS.md — DeviceHUB Agent & Harness Instructions

> Auto-loaded entry point for AI coding harnesses (Antigravity, Codex, OpenCode, Cursor, Windsurf, Copilot, etc.).
> For the full file map, hardware wire protocols, lock invariants, 73 Tauri IPC endpoints, and 249-test matrix, read **[AGENTS-INFO.md](./AGENTS-INFO.md)**.

## Project Snapshot
- **App**: DeviceHUB (`device-hub` / `DeviceHUB.exe` / `device_hub_lib`) **v2.0.0** (Device Control Center & Compact Mode per `docs/DeviceHUB_UI_UX_REDESIGN_PLAN.md`), cross-platform (**Windows**, **Linux** AppImage/deb, **macOS** Apple Silicon Stage 1) Rust (`edition = "2021"`, MSRV `1.88`) + Tauri v2 + Vanilla HTML/CSS/JS (`ui/index.html`, `ui/state.js`, `ui/app.js`, `ui/styles.css`) + Vite/React landing page (`landing/`).
- **Artifact target**: Single portable Windows `DeviceHUB.exe` (~**4.5 MB**), Linux `.AppImage` / `.deb`, macOS `.dmg`.
- **Quality baseline**: **249** Rust unit tests (**247** lib + **2** bin), **73** Tauri IPC commands, **978** i18n keys across `ui/i18n/{en,ru,uk}.json` (0 diff), 0 Clippy warnings across Windows/Linux/macOS, 0 `innerHTML`, 0 `var`, 0 `transition: all`, **14/14** automated `T01–T14` Control Center simulation checks passing.

## Non-Negotiable Rules
1. **Hardware wire bytes**: Never alter raw HID/ACPI/OpenRGB/ViGEm packet bytes, report IDs, CRC/checksums, `DPI_3311`, or IOCTL codes without real device traffic capture and synchronized golden-byte tests.
2. **Zero-bloat binary**: Keep `DeviceHUB.exe` near **~4.5 MB**; estimate and report binary delta before adding any dependency exceeding **0.5 MB**.
3. **Unsafe & Win32 hygiene**: Every `unsafe` block and `unsafe impl` MUST have a `// SAFETY:` comment (`-W clippy::undocumented_unsafe_blocks`). Wrap Win32/COM/GDI handles in RAII guards and always restore previous `SelectObject` handles before `DeleteObject`. Never load non-KnownDLLs via unqualified `LoadLibraryW` — resolve absolute paths under `%SystemRoot%\System32` (or trusted vendor dirs).
4. **Lock ordering**: Never nest `AppState::config` → `AppState::battery_summary`, never hold `config` across `keyboard_apply_lock` / disk / hardware I/O, and never acquire `GamepadRuntime::virtual_pad` while holding `GamepadRuntimeInner`. Use `lock_unpoisoned`.
5. **No PowerShell hardware polling**: Hardware telemetry uses native Win32 APIs (`SetupAPI`, `WASAPI`, `ATKACPI`, `dxva2.dll`, `powrprof.dll`, `nvml.dll`, `Registry`, `USB HID`). PowerShell is invoked only by absolute `%SystemRoot%` path with env vars (no string interpolation) for Toast notifications, browser URL launch, and OTA downloads.
6. **Frontend hygiene (`ui/`)**: Strictly **0** `innerHTML` (use `createElement` / `DocumentFragment` / `textContent`), **0** `var`, **0** `transition: all`, **0** Cyrillic in `ui/state.js`, `ui/app.js`, and `ui/i18n/en.json`, exact key parity across `en.json` / `ru.json` / `uk.json`.
7. **CI security**: Pin all third-party GitHub Actions to full 40-char commit SHAs and set explicit `permissions` and `timeout-minutes`.

## Verification Commands
```powershell
# From src-tauri/
cargo fmt --all -- --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings -W clippy::undocumented_unsafe_blocks
cargo build --release --locked

# From repo root
node --check ui/state.js
node --check ui/app.js
```

## Full Technical Reference
@AGENTS-INFO.md
