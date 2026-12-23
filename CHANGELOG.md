# Changelog

## v0.1.0 ALPHA — Dec 23, 2026

- Created `launcher-core` Rust library crate and Tauri v2 + React desktop shell for Linux and macOS.
- Implemented Mojang `version_manifest_v2` fetching, OS/arch rule evaluation, legacy natives extraction, SHA-1 verified concurrent downloads, and progress events.
- Added system Java detection and automatic Mojang Java runtime component downloads (`linux`, `mac-os`, `mac-os-arm64`).
- Added isolated instance management (`mods/`, `config/`, `saves/`, RAM, Java override, JVM args).
- Added mod loader support for Vanilla, Fabric, Quilt, NeoForge, and Forge with `inheritsFrom` profile merging.
- Added offline account profiles (deterministic UUID v3) and scaffolded Microsoft device-code OAuth → Xbox Live → XSTS → Minecraft Services flow behind `msClientId` (stored with `0600` perms).
- Added Modrinth mod search/versions/install with required-dependency resolution, CurseForge search/install (with `CURSEFORGE_API_KEY` / settings support and null `downloadUrl` handling), installed mod enable/disable/remove, and `.mrpack` import.
- Added functional React UI (Instances, Instance Detail with Mods/Logs/Settings, Accounts, Settings) with Vitest tests and GitHub Actions CI.
