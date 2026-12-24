# Changelog

All notable changes to AVD Manager will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [3.0.0](https://github.com/dcryptoniun/avd-manager/compare/v2.0.0...v3.0.0) (2026-12-24)


### ⚠ BREAKING CHANGES

* rebuild AVD Manager v2.0.0 in pure Rust + GPUI Kit

### Features

* Add auto-updater and signing keys ([67a0d57](https://github.com/dcryptoniun/avd-manager/commit/67a0d57af54bcb3b32ca374defdced6a7384ca95))
* Add AVD settings editor and fix data wipe path resolution (v1.0.7) ([6eaacd6](https://github.com/dcryptoniun/avd-manager/commit/6eaacd617e8ba036802f0891f69084b272a2e1b3))
* Add direct cold boot option for emulators (v1.0.8) ([d04d6fb](https://github.com/dcryptoniun/avd-manager/commit/d04d6fb1a1201c9135bfffd877166464e5ece2f7))
* global terminal tabs and layout adjustments ([7b7ffdf](https://github.com/dcryptoniun/avd-manager/commit/7b7ffdff28b3276a9ad5e9c382d5998bec034ab7))
* make version dynamic and add github repo link ([732b41a](https://github.com/dcryptoniun/avd-manager/commit/732b41aed085fa1aa13758803f2ad4041ec86d6f))
* rebuild AVD Manager v2.0.0 in pure Rust + GPUI Kit ([ba65f1b](https://github.com/dcryptoniun/avd-manager/commit/ba65f1bc8940ffeb403c53e4fd8bae769c2f72d4))


### Bug Fixes

* dynamic version in sidebar and correct updater endpoint ([04cc8d8](https://github.com/dcryptoniun/avd-manager/commit/04cc8d80aa891adb99d8956bfe8dd9f9aa694617))
* Resolve unused TS variable and macOS identifier warning ([a487644](https://github.com/dcryptoniun/avd-manager/commit/a487644164edaa8bf94ec531fe49af8b491e34c7))
* use openUrl and ExternalLink ([9b00a4d](https://github.com/dcryptoniun/avd-manager/commit/9b00a4d6fd7783ef1251189303ef6c7198afcfcc))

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
