# Security Policy

## Supported Versions

Only the latest release on `main` receives security fixes.

| Version | Supported |
| ------- | --------- |
| Latest (`main` / latest tag) | Yes |
| Older releases | No |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.
Instead, use GitHub's **Private Vulnerability Reporting** (Security → Advisories → Report a vulnerability) or contact the repository maintainer privately via GitHub.

Include:
- Affected version / commit hash
- Steps to reproduce or proof of concept
- Potential impact (e.g., privilege escalation, arbitrary file write, HID/ACPI misuse)

You can expect an initial acknowledgment within 7 days.

## OTA Update Integrity & SHA-256 Verification

- In-app updates only accept HTTPS URLs from the official GitHub repository (`github.com/FafuckTuf/DeviceHUB` or legacy `github.com/FafuckTuf/ASUSlightHub` / GitHub release asset hosts).
- Release workflows publish both `DeviceHUB.exe` and `DeviceHUB.exe.sha256` (standard `<sha256>  DeviceHUB.exe` format; legacy `ASUSlightHub.exe` entries remain supported for migration).
- Before replacing the running executable, the updater verifies the downloaded binary's SHA-256 checksum against the release checksum asset and performs an atomic swap with rollback on failure.
- **Limitation:** Because both `DeviceHUB.exe` and `DeviceHUB.exe.sha256` are hosted on the same GitHub Release without a detached Ed25519/Authenticode signature, SHA-256 protects against transport/CDN corruption rather than a compromised repository account. Detached signing is planned for a future release.

## Hardware & ACPI Trust Boundaries

- **ASUS TUF Keyboard (`\\.\ATKACPI`)**: Commands are serialized behind a process-wide mutex and sent via Win32 `DeviceIoControl` only to fixed ATKACPI method IDs for keyboard lighting, brightness, and power states. Kernel driver access is provided by the official ASUS System Control Interface.
- **USB HID Mice & Wireless Headsets (Attack Shark, A4Tech Bloody, 2.4 GHz Headsets)**: Device enumeration is scoped by vendor/product IDs and vendor usage pages; cached `HidApi` access is serialized to prevent colliding reports. `usb_headset.rs` reads battery and charging telemetry from SteelSeries, Logitech G, HyperX, Corsair, Razer, and standard HID Battery collections.
- **Bluetooth & Audio (Win32 SetupAPI / WASAPI)**: Read-only device telemetry (battery percentage, peak audio levels, endpoint names) uses native Win32/COM APIs with RAII guards (`DevInfoGuard`, `ComGuard`) and no PowerShell shelling. Windows Toast notifications and OTA HTTPS downloads invoke `%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe` by absolute path with environment variables (no string interpolation) and XML escaping.
- **OpenRGB SDK**: Connects to the user-configured OpenRGB endpoint (default `127.0.0.1:6742`; LAN hosts are supported when explicitly configured by the user).
- **Unsafe Rust**: All `unsafe` blocks are kept minimal and documented with `// SAFETY:` invariants, enforced by CI (`-D warnings -W clippy::undocumented_unsafe_blocks`).

---

## UA / RU (Коротко)

- **UA:** Про вразливості безпеки не створюйте публічні Issues — використовуйте приватний звіт GitHub Security Advisories. Оновлення OTA перевіряються за HTTPS (офіційний GitHub-репозиторій) і SHA-256 з автоматичним відкатом у разі помилки. Робота з `\\.\ATKACPI`, SetupAPI/WASAPI та USB HID виконується напряму через нативні Win32/COM API без запуску PowerShell.
- **RU:** Об уязвимостях безопасности не сообщайте в публичные Issues — используйте приватный отчёт GitHub Security Advisories. OTA-обновления проверяются по HTTPS (официальный репозиторий GitHub) и SHA-256 с автоматическим откатом при ошибке. Работа с `\\.\ATKACPI`, SetupAPI/WASAPI и USB HID выполняется напрямую через нативные Win32/COM API без вызова PowerShell.
