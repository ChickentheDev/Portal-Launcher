# Changelog

## v0.1.2 ALPHA — Dec 23, 2026

- **Modrinth-style UI redesign with true neutral black & orange palette:**
  - Switched the dark theme to true neutral blacks and greys with zero blue tint (`#0b0b0b` background, `#141414` surface, `#1c1c1c` raised, `#262626` buttons, `#2b2b2b` borders) and paired it with a vibrant orange accent (`#ff7a1a`, hover `#ff8f3d`, pressed `#e86a0f`) with high-contrast dark text on orange buttons.
  - Updated the White (light) theme to neutral whites and greys (zero blue tint) with the same orange accent.
  - Added a slim 68px left icon rail (Instances, Browse Mods, Accounts, Settings, quick `+` button, `v0.1.2` label) and a 58px top bar with breadcrumbs and active account pill.
  - Redesigned Instances into large rounded cards (`16px` radius) with loader avatars, badges, search + loader filter pills, and orange Play pill buttons.
  - Added a standalone **Browse Mods** view with Modrinth / CurseForge source pills, debounced search, loader/instance selectors, and Modrinth-style result rows.
  - Redesigned **Instance Detail** with a header card and **Content / Logs / Settings** pill tabs, toggle switches for installed mods, and custom inline SVG icons (zero CSS blur / `backdrop-filter`).
  - Synced the native Tauri window background color with the active Dark / White theme (`cmd_set_window_background`) so White mode avoids flashing a dark frame edge.
- **UI & Rust performance optimizations:**
  - Lazy-loaded heavy UI views (`React.lazy` + `Suspense`), reducing initial JS chunk size from 172.07 kB to 165.22 kB while splitting 5 route/modal chunks.
  - Memoized list rows, debounced mod search (300 ms), throttled download progress updates to ~10/s with rAF alignment, and replaced unbounded log arrays with a 5,000-line `LogRingBuffer` + rAF batching.
  - Added `loading="lazy"` + explicit dimensions on mod icons and in-memory caching for the version manifest and loader version lists.
  - Reused a single process-wide pooled `reqwest::Client`, added a 30-minute disk cache with TTL (and stale fallback) for Mojang's `version_manifest_v2.json`, moved SHA-1 hashing and ZIP extractions (legacy natives + `.mrpack`) onto `tokio::task::spawn_blocking`, and parallelized `.mrpack` file downloads with a bounded semaphore (8).
  - Optimized Cargo `[profile.release]` (`opt-level = "s"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`), cutting the Linux release binary from 9.75 MiB (10.22 MB) to 5.80 MiB (6.08 MB) — a 40.6% reduction.
  - Added unit tests for `LogRingBuffer`, rAF batching, throttled progress updates, and disk-cached manifest reads.

## v0.1.1 ALPHA — Dec 23, 2026

- Added an **Appearance** section at the top of Settings with a Dark / White / System segmented control (default: System).
- System follows the OS light/dark appearance live via `prefers-color-scheme` and updates immediately if the OS theme changes.
- Theme changes apply instantly and persist across restarts in `localStorage`; a small early `theme-init.js` (CSP-safe external script) applies the saved theme before first paint to avoid flashing.
- Refactored `styles.css` into CSS variable palettes for `[data-theme="dark"]` and `[data-theme="light"]`, with readable light styling for the sidebar, cards, modals, inputs, buttons, badges, logs, notices, and error banners. Zero CSS blur / no `backdrop-filter`.
- Added Vitest coverage for theme resolution and persistence.

## v0.1.0 ALPHA — Dec 23, 2026

- Created `launcher-core` Rust library crate and Tauri v2 + React desktop shell for Linux and macOS.
- Implemented Mojang `version_manifest_v2` fetching, OS/arch rule evaluation, legacy natives extraction, SHA-1 verified concurrent downloads, and progress events.
- Added system Java detection and automatic Mojang Java runtime component downloads (`linux`, `mac-os`, `mac-os-arm64`).
- Added isolated instance management (`mods/`, `config/`, `saves/`, RAM, Java override, JVM args).
- Added mod loader support for Vanilla, Fabric, Quilt, NeoForge, and Forge with `inheritsFrom` profile merging.
- Added offline account profiles (deterministic UUID v3) and scaffolded Microsoft device-code OAuth → Xbox Live → XSTS → Minecraft Services flow behind `msClientId` (stored with `0600` perms).
- Added Modrinth mod search/versions/install with required-dependency resolution, CurseForge search/install (with `CURSEFORGE_API_KEY` / settings support and null `downloadUrl` handling), installed mod enable/disable/remove, and `.mrpack` import.
- Added functional React UI (Instances, Instance Detail with Mods/Logs/Settings, Accounts, Settings) with Vitest tests and GitHub Actions CI.
