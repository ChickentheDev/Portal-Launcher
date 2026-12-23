# Portal Launcher (v0.1.1 ALPHA)

Lightweight Minecraft Java Edition launcher built with **Rust**, **Tauri v2**, and **React (TypeScript + Vite)**, supporting **Linux** and **macOS**.

> **Disclaimer:** Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.

## Latest Update — v0.1.1 ALPHA (Dec 23, 2026)

Added appearance theme settings: a new **Appearance** section at the top of **Settings** lets you choose **Dark**, **White**, or **System** (the default). The theme applies immediately, is remembered between launches, and System follows your OS light/dark mode live.

Previously (v0.1.0 ALPHA): initial alpha release of Portal Launcher with a testable `launcher-core` Rust library, Tauri v2 desktop shell, and functional React UI ready for visual polish.

## Features

- **Version Manifest & Downloads:** Fetches Mojang `version_manifest_v2.json`, version JSONs, client JARs, OS/arch-filtered libraries (Linux & macOS), legacy native extraction, and asset objects with SHA-1 verification, bounded concurrency, and live progress bars.
- **Automatic Java Management:** Detects installed system Java runtimes (`JAVA_HOME`, `PATH`, `/usr/lib/jvm`, `/Library/Java/JavaVirtualMachines`) and automatically downloads the required Mojang Java runtime component (`java-runtime-delta`, `java-runtime-gamma`, `jre-legacy`, etc.) for `linux`, `mac-os`, and `mac-os-arm64`.
- **Isolated Instances:** Create, edit, and delete instances with separate `minecraft/` game directories (`mods/`, `config/`, `saves/`, `logs/`), per-instance RAM allocation, Java path overrides, and extra JVM arguments.
- **Mod Loaders:**
  - **Vanilla**
  - **Fabric** (via `meta.fabricmc.net` profile JSON + `inheritsFrom` merging)
  - **Quilt** (via `meta.quiltmc.org` profile JSON + `inheritsFrom` merging)
  - **NeoForge** (headless installer execution via `java -Djava.awt.headless=true -jar installer.jar --installClient`)
  - **Forge** (headless installer execution via `java -Djava.awt.headless=true -jar installer.jar --installClient`)
- **Mod Management & Browsing:**
  - **Modrinth:** Search mods filtered by Minecraft version and loader, inspect compatible versions, and install mods with automatic required-dependency resolution (no API key required).
  - **CurseForge:** Search and install mods via `api.curseforge.com` when a user-supplied API key is configured. Respects files where `downloadUrl` is `null` by displaying *"author disallows third-party download"* with a direct CurseForge link.
  - **Installed Mods:** List, enable/disable (via `.disabled` suffix rename), and remove installed mods.
  - **Modpacks:** Core support for importing Modrinth `.mrpack` archives.
- **Appearance Themes:** Settings → Appearance offers **Dark**, **White**, and **System**. System follows the OS appearance and updates live when it changes; your choice is saved and applied before the window paints, so there is no flash of the wrong theme.
- **Live Game Logs & Process Control:** Streams JVM `stdout`/`stderr` directly to the UI with a one-click **Kill Process** button.

## Platforms

Portal Launcher targets **Linux** and **macOS** only.

## Build Instructions

### Prerequisites

- **Rust** 1.85+ (`cargo`, `rustc`)
- **Node.js** 20+ and `npm`
- **Linux system libraries (Debian/Ubuntu):**
  ```bash
  sudo apt-get install -y pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev \
    libsoup-3.0-dev libjavascriptcoregtk-4.1-dev librsvg2-dev \
    libayatana-appindicator3-dev libssl-dev
  ```
- **macOS:** Xcode Command Line Tools

### Build & Run

```bash
# Install JS dependencies
npm install
npm --prefix ui install

# Run unit tests (Rust + UI)
cargo test --workspace
npm --prefix ui test

# Build the React frontend and Rust/Tauri app
npm run build:ui
cargo build --workspace

# Run in development mode
npx tauri dev
```

### Live Smoke Test (CLI)

To test live manifest resolution, Fabric profile merging, SHA-1 verified downloads, Mojang Java runtime installation, and JVM startup in a temporary directory:

```bash
cargo run -p launcher-core --bin smoke -- 1.21.4
```

## CurseForge API Key Setup

CurseForge's API requires a personal API key (free from [CurseForge for Studios](https://console.curseforge.com/)). Portal Launcher never bundles or commits an API key.

You can supply your key in either of two ways:
1. **In the app:** Open **Settings → CurseForge API Key**, paste your key, and click **Save Settings**. It is stored in your platform config directory (`settings.json`) with `0600` permissions and is never logged.
2. **Environment variable:** Set `CURSEFORGE_API_KEY` before launching the app.

When no key is configured, CurseForge browsing is disabled with a clear notice while Modrinth continues to work out of the box.

## Microsoft Account Login Status

**Currently offline profiles only.**

Microsoft sign-in for Minecraft Java Edition requires:
1. An **Azure AD (Microsoft Entra ID)** app registration with device-code flow enabled.
2. **Mojang approval** for that application to access the Minecraft Services API (which requires submitting an application form and can take days to weeks).

The full Microsoft OAuth device-code → Xbox Live → XSTS → Minecraft Services flow is scaffolded in `crates/launcher-core/src/auth.rs` behind an optional `msClientId` setting (empty by default). Until an approved Azure Client ID is configured, the **Sign in with Microsoft** button is disabled and you can create and switch between offline profiles (using deterministic Minecraft offline UUID v3).

## Known Limitations (v0.1.1 ALPHA)

- Microsoft account sign-in requires an approved Azure AD Client ID (offline profiles work today).
- NeoForge and Forge installation relies on running the official installer JAR headlessly with `--installClient`, which can take ~30–60 seconds on first install.
- `.mrpack` modpack import is implemented in the backend (`cmd_import_mrpack`), with file-picker UI wiring planned for a follow-up update.
- UI is intentionally clean and minimal so visual polish can be layered on separately.

## Changelog

- **v0.1.1 ALPHA (Dec 23, 2026):** Appearance settings with Dark / White / System themes, persisted across restarts and following the OS theme when set to System. See [CHANGELOG.md](CHANGELOG.md).
- **v0.1.0 ALPHA (Dec 23, 2026):** Initial Rust + Tauri v2 + React launcher with Vanilla, Fabric, Quilt, NeoForge, Forge, Modrinth, CurseForge, automatic Mojang Java runtimes, offline accounts, and live log streaming. See [CHANGELOG.md](CHANGELOG.md).

## License

MIT — Copyright (c) 2026 Sam Mingus. See [LICENSE](LICENSE).
