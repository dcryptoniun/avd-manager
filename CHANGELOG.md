# Changelog

All notable changes to AVD Manager will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.0.0] - 2026-12-24

### Added
- Complete rebuild in pure Rust (edition 2024) using GPUI (`0.3.0`) and GPUI Kit (`1.1.0`), replacing Tauri v2, React, Vite, and Node.js.
- Persistent JSON settings (`settings.json`) for theme, custom SDK path, emulator launch defaults, and console preferences.
- Native OS folder picker (`rfd`) in Setup Wizard and Settings.
- AVD Duplicate and Open Folder actions, plus confirmation dialogs before destructive Delete and Wipe Data operations.
- Multi-tab, collapsible, resizable Console Dock integrated into layout with timestamps, Clear, Copy All, Close Tab, and auto-scroll toggle.
- SDK Manager enhancements: merged update rows (`installed → available`), independent search & status filters (`All` / `Installed` / `Updates` / `Available`), separate System Images view, per-package busy indicators, and streaming install/uninstall/update/license output with Cancel support.
- Java/JDK 17+ detection checking `JAVA_HOME/bin/java` first and surfacing compatibility warnings.
- Versioned `cmdline-tools/<version>/bin/` discovery sorted newest-first, plus Homebrew and Linux distro default paths.
- GitHub Releases update checker with SemVer comparison and matching platform asset resolution.
- Cross-platform CI (`ci.yml`), automated versioning (`release-please.yml`), and multi-platform installer packaging (`release.yml` with `cargo-packager` + `SHA256SUMS.txt`).

### Fixed
- Eliminated zombie emulator processes by reaping spawned children on a dedicated background thread.
- Fixed `ANDROID_AVD_HOME` and `path.rel=` resolution in AVD `.ini` files.
- Fixed `list_device_definitions` splitting bug on device IDs containing `"or"` (e.g., `motorola`, `portrait`).
- Fixed `extract_api_level` string slicing fragility.
- Fixed `wipe_avd_data` silently ignoring deletion errors and missing lock/cache/encryption image files; now refuses to wipe running AVDs.
- Fixed `update_avd_config` truncating trailing newlines and non-atomic writes.
- Fixed `install_package`/`update_all_packages` only writing `"y\n"` once to `sdkmanager`.
- Fixed `accept_licenses` ignoring process exit status.
- Fixed `emulator-user.ini` being deleted unconditionally on every launch (now opt-in).
- Fixed `adb emu avd name` error/offline lines being misinterpreted as AVD names.
- Removed unsafe global `env::set_var` mutation in favor of explicit per-command environment passing.
- Removed accidental `src-tauri/2` file and updated `.gitignore` for Rust.
