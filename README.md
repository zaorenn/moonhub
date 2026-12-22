# MoonHub

> **Retired.** Its work is done by the Apps page of [FoolMoon](https://github.com/zaorenn/foolmoon-launcher) now. The code is kept here to read.

Modular desktop storefront, update center, shared theme studio, and system integration controller for the **FoolMoon Ecosystem**.

Install only the apps you want — every product works standalone and harmonizes automatically when installed side by side:

- **FoolMoon Launcher** — Adaptive command bar, live Alt+Space previews (including 3D, folders & archives), standalone `Win`-key replacement (preserving all `Win+*` chords), and Notch Studio.
- **MoonFiles + Peek** — Multi-threaded file explorer, Ethernet-first multi-gigabit LAN sharing, Named Pipe search bridge, and **Peek** instant previewer (images, 3D models, video, audio, PDF, Office, archives, code).
- **MoonTask** — Low-RAM process & telemetry monitor with optional `Ctrl+Shift+Esc` interception (AGPL-3.0).
- **MoonBrowser** — Nebula-Minimal hardened Zen/Firefox layer with Firefox Account (FxA) Sync and 3-layer MB-budget RAM management.

## Highlights
- **100% Local & Modular:** Install or update individual apps directly from GitHub Releases (supports optional local token while repositories are private; works anonymously once public).
- **Unified Theme & Material Sync:** Publishes changes atomically to `%APPDATA%\FoolMoon\shared\theme.json` across Blood Moon Velvet, Editorial Cream Paper, Nebula Matte Indigo, Forest Archival Matte, and Midnight Ink Slate.
- **`.moonpack v2` Sharing:** Export and import `foolmoon://pack/...` codes in one click.
- **System Integration Toggles:** Safely manage `Win` key -> Launcher, `Ctrl+Shift+Esc` -> MoonTask, and `MoonBrowser` RAM guard from `%APPDATA%\FoolMoon\shared\system.json`.

## Usage
```powershell
moonhub            # Opens MoonHub in a standalone desktop window
moonhub --serve    # Runs the local API & UI server on 127.0.0.1:47891
```
