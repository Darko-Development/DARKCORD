<div align="center">
  <img src="./browser/icon.png" width="96" height="96" alt="Darkcord logo">

# Darkcord

**A custom Discord client with a plugin-first experience and a clean, configurable interface.**

[![GitHub release](https://img.shields.io/github/v/release/Darko-Development/DARKCORD?style=flat-square)](https://github.com/Darko-Development/DARKCORD/releases)
[![License](https://img.shields.io/badge/license-GPL--3.0-a855f7?style=flat-square)](./LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-3b82f6?style=flat-square)](https://github.com/Darko-Development/DARKCORD)

</div>

Darkcord is a fork of [Equicord](https://github.com/Equicord/Equicord), built on the [Vencord](https://github.com/Vendicated/Vencord) ecosystem. It keeps the familiar plugin architecture while adding Darkcord-specific features, settings, translations, themes, and quality-of-life improvements.

## Highlights

- Built-in and community plugin support
- Darkcord settings, themes, translations, and compact UI modes
- Automatic update checks
- Settings import, export, and cloud synchronization
- Custom profile and notification features
- Windows, Linux, and macOS build scripts

## Installation

Clone or download this repository, then run the installer for your platform.

### Windows

```powershell
install.bat
```

### Linux or macOS

```bash
chmod +x install.sh
./install.sh
```

The scripts install dependencies, build Darkcord, and launch the installer.

## Build from source

### Requirements

- Git
- Node.js 18 or newer
- pnpm 10

### Clone and build

```bash
git clone https://github.com/Darko-Development/DARKCORD.git
cd DARKCORD
pnpm install
pnpm build
```

### Inject into Discord

```bash
pnpm inject
```

### Restore the stock Discord client

```bash
pnpm uninject
```

## Project structure

- `src/` — Darkcord and Vencord source
- `browser/` — browser extension files
- `installer-src/` — graphical installer source
- `scripts/` — build and maintenance scripts
- `assets/` — icons and project assets
- `plugins.json` — generated plugin list

## Contributing

Contributions are welcome. Before submitting a pull request:

1. Create a focused branch for your change.
2. Run `pnpm build` and `pnpm testTsc`.
3. Keep changes scoped and describe the behavior you changed.

## Credits

Darkcord would not exist without [Equicord](https://github.com/Equicord/Equicord) and [Vencord](https://github.com/Vendicated/Vencord). Darkcord builds on their work and credits their contributors.

## Disclaimer

Darkcord is not affiliated with Discord Inc.

Using third-party Discord client modifications may violate Discord's Terms of Service. Use Darkcord at your own risk.
