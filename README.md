<div align="center">
  <img src="./browser/icon.png" width="96" height="96" alt="Darkcord Logo">

# Darkcord

**A custom Discord client built for performance, privacy, and reliability.**

[![License](https://img.shields.io/badge/license-GPL%20v3-a855f7)](./LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-3b82f6.svg?logo=windows\&logoColor=white)](https://github.com/Darko-Development/DARKCORD)

</div>

---

Darkcord is a fork of Equicord and Vencord focused on speed, stability, privacy hardening, and low resource usage. It includes both the standard Electron Discord mod and an experimental native Rust/GPUI **Phoenix** client in `phoenix/`.

---

## Key Features

* **Low Resource Mode (On by Default)** — Automatically enables `FastDiscord` and `UI Optimisations`, pauses heavy background profiling/animations/blur effects, caps Chromium/V8 threads and memory, and keeps the client smooth on low-end PCs. Toggleable anytime under **Darkcord Settings → Low Resource Mode**.
* **WebCordHardened (Always On)** — Built-in privacy & security hardening enabled by default even in Low Resource Mode: blocks Discord telemetry, Sentry, and third-party trackers; strips `Authorization` headers on non-Discord requests; strips tracking query parameters (`utm_*`, `fbclid`, `gclid`, etc.); blocks unsafe external protocols; and enforces WebRTC relay/fingerprinting protections.
* **Persistent Injection & Auto-Update Protection** — Blocks Squirrel `Update.exe` host updates, neutralizes pending `.nupkg`/`RELEASES` packages, hardens Windows Startup Run keys and Desktop/Start Menu/Taskbar shortcuts to launch `Discord.exe` directly, and auto-repatches new `app-*` folders so Darkcord stays installed across restarts and reboots.
* **Crash & UI Recovery Fallbacks** — Built-in safe-mode crash-loop guard, renderer/GPU crash recovery, and click-guard protection (`Ctrl+Shift+Alt+R` to unblock UI / reset themes, `Ctrl+Shift+Alt+S` for Safe Mode, `Ctrl+Shift+H` for Stealth Mode).
* **Plugin & Audio Enhancements** — Full Vencord/Equicord plugin compatibility alongside Darkcord plugins (`VoiceHighQuality`, `DynamicIslande`, `AutoStealAvatar`, `VoiceSessions`, `Darko's Link & File Checker`, `StaffDetector`, etc.).

---

## Installation (Windows)

### Option 1: GUI Installer (`install.bat`)
1. Download or clone the repository.
2. Run **`install.bat`** (automatically elevates to Administrator, installs dependencies, builds Darkcord, and launches `Darkcord-Installer.exe`).
3. Select your Discord installation (and/or Phoenix) and click **Install**. Discord will launch automatically once patched.

### Option 2: Building from Source

#### Requirements
* Git
* Node.js (18+ / LTS)
* pnpm (`npm install -g pnpm`)

```bash
git clone https://github.com/Darko-Development/DARKCORD.git
cd DARKCORD
pnpm install
pnpm build
```

#### Inject / Repair / Uninject
```bash
pnpm inject
pnpm repair
pnpm uninject
```

---

## Emergency Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + Shift + H` | Toggle **Stealth Mode** (hide Darkcord UI elements) |
| `Ctrl + Shift + G` | Toggle **StreamProof** (hide window from screen capture) |
| `Ctrl + Shift + Alt + R` | Emergency UI unblock & theme reset |
| `Ctrl + Shift + Alt + S` | Reload into **Safe Mode** |
| `Ctrl + Shift + Alt + X` | Exit **Safe Mode** |

---

## Repository

https://github.com/Darko-Development/DARKCORD

---

## Credits

Darkcord builds on [Equicord](https://github.com/Equicord/Equicord) and [Vencord](https://github.com/Vendicated/Vencord). Big thanks to everyone who contributed to both projects.

---

## Disclaimer

*Darkcord is not affiliated with Discord Inc. in any way.*

Using third-party clients is against Discord's Terms of Service. Use at your own risk.
