# AVD Manager

<p align="center">
  <strong>A fast, native cross-platform Android Virtual Device Manager built with Rust & GPUI</strong>
</p>

<p align="center">
  <a href="#features">Features</a> •
  <a href="#installation">Installation</a> •
  <a href="#development">Development</a> •
  <a href="#architecture">Architecture</a> •
  <a href="#releases">Releases</a> •
  <a href="#license">License</a>
</p>

---

Manage Android Virtual Devices (AVDs), emulators, and Android SDK packages without needing Android Studio.

Version **2.0** is a complete rebuild in **pure Rust (edition 2024)** using **[GPUI](https://github.com/zed-industries/zed)** and **[GPUI Kit](https://gpui-kit.com/)** — removing the WebView, Node.js, and React runtime completely for instant startup, smooth GPU-accelerated rendering, and low memory usage.

## Features

### Virtual Device Management
- **Create AVDs** with live name validation, device definitions, and installed system images
- **Launch & Cold Boot** emulators with persisted options (GPU mode, snapshot control, audio, boot animation, optional window-position reset)
- **Live Running Status** tracking (`Stopped`, `Starting…`, `Booting`, `Running`) with safe zombie-free process reaping
- **Edit Hardware Config** (`ramSize`, CPU cores, internal storage, SD card, front/back camera, GPU mode, hardware keyboard, device frame) with atomic `config.ini` updates and **Save & Cold Boot**
- **Rename, Duplicate, Open Folder, Wipe Data, and Delete** (with confirmation dialogs for destructive actions and running-AVD guards)

### SDK Package Management
- **SDK Platforms**, **System Images**, and **SDK Tools** views powered by virtualized tables
- **Merged Update Badges** (`installed → available`) instead of duplicate rows
- **Independent Search & Status Filters** (`All`, `Installed`, `Updates`, `Available`) per section
- **Streaming Operations** for Install, Uninstall, Update All, and Accept Licenses — with live console logs, per-row busy states, and Cancel support

### Smart Auto-Detection & Setup
- Honors persisted custom SDK path, `ANDROID_HOME`, `ANDROID_SDK_ROOT`, Homebrew, Android Studio, and common OS SDK paths
- Supports `cmdline-tools/latest`, versioned `cmdline-tools/<version>` (newest first), `cmdline-tools/bin`, and legacy `tools/bin`
- Detects **Java/JDK 17+** (`JAVA_HOME` first, then `PATH`/OS locations) and warns on incompatible versions
- Native OS folder picker for selecting the Android SDK directory

### Native Desktop Experience
- **Light, Dark, and System** themes powered by GPUI Kit
- **Docked Console Panel** (collapsible, resizable, multi-tab) for emulator and SDK logs with timestamps, Clear, Copy All, Close Tab, and auto-scroll toggle
- **Keyboard Shortcuts**: `Cmd/Ctrl+R` refresh, `Cmd/Ctrl+N` new AVD, `Cmd/Ctrl+K` focus search, `Cmd/Ctrl+J` toggle console, `Cmd/Ctrl+,` settings
- **GitHub Releases Update Checker** with SemVer comparison and matching platform asset link
- **Persistent Settings** stored as JSON in the OS config directory

## Installation

Download the latest release for your platform from [GitHub Releases](https://github.com/dcryptoniun/avd-manager/releases/latest):

| Platform | Artifacts |
|----------|-----------|
| macOS (Apple Silicon) | `.dmg`, `.tar.gz` |
| macOS (Intel) | `.dmg`, `.tar.gz` |
| Linux (x86_64) | `.deb`, `.AppImage`, `.tar.gz` |
| Windows (x86_64) | `.msi`, `-setup.exe`, `.zip` |

Every release includes `SHA256SUMS.txt` for checksum verification.

### Runtime Prerequisites
- **Java/JDK 17+** (OpenJDK, Temurin, or Oracle JDK)
- **Android SDK Command-line Tools** ([Download](https://developer.android.com/studio#command-line-tools-only))
- On Linux: a Wayland or X11 session with a Vulkan-capable GPU driver

## Development

### Prerequisites
- **Rust `1.100+`** via [rustup](https://rustup.rs/)
- Platform libraries:
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`)
  - **Windows**: Visual Studio 2022 Build Tools (C++ workload, MSVC toolchain)
  - **Linux (Ubuntu/Debian)**:
    ```bash
    sudo apt-get install -y gcc g++ clang pkg-config \
      libfontconfig-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
      libx11-xcb-dev libxcb1-dev libxcb-randr0-dev libxcb-xkb-dev \
      libxcb-cursor-dev libxcb-shape0-dev libxcb-xfixes0-dev libxcb-render0-dev \
      libfreetype-dev libssl-dev libzstd-dev libvulkan1 libglib2.0-dev \
      libgtk-3-dev libasound2-dev
    ```

### Commands

```bash
# Run in development mode
cargo run

# Format, lint, and run tests
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test

# Build release binary
cargo build --release --locked

# Package native installers (requires cargo-packager)
cargo install cargo-packager --locked
cargo packager --release --out-dir dist
```

## Architecture

```text
avd-manager/
├── src/
│   ├── main.rs            # GPUI entry point
│   ├── lib.rs             # Crate exports
│   ├── app.rs             # Root view state, async tasks, shortcuts
│   ├── settings.rs        # Persistent JSON config
│   ├── updater.rs         # GitHub Releases SemVer update checker
│   ├── core/              # Pure domain core (zero GUI dependency)
│   │   ├── env.rs         # SDK, cmdline-tools, Java 17+ detection
│   │   ├── avd.rs         # AVD CRUD, duplicate, wipe, atomic INI editor
│   │   ├── sdk.rs         # SDK package parsing, update merging, streaming ops
│   │   ├── emulator.rs    # Launch/stop, ADB polling, log streaming
│   │   ├── process.rs     # Cross-platform Command builder & reaper
│   │   └── error.rs       # Typed errors (thiserror)
│   └── ui/                # GPUI Kit views & components
│       ├── theme.rs       # Light / Dark / System theme sync
│       ├── sidebar.rs     # Navigation & SDK status
│       ├── setup_wizard.rs# Guided setup with native folder picker
│       ├── devices_view.rs# Virtual device cards & actions
│       ├── sdk_view.rs    # Filterable SDK packages tables
│       ├── settings_view.rs# Preferences, environment & updates
│       ├── dialogs.rs     # Create, config, rename, duplicate, confirm
│       └── console_dock.rs# Tabbed streaming log dock
├── assets/icons/          # App icons (PNG, ICNS, ICO)
├── Packager.toml          # cargo-packager configuration
└── .github/workflows/     # CI, Release Please, and Release Build pipelines
```

## Releases

AVD Manager uses **Release Please** with [Conventional Commits](https://www.conventionalcommits.org/):

1. Merge commits (`feat:`, `fix:`, `feat!:`) to `main`.
2. `.github/workflows/release-please.yml` automatically opens/updates a Release PR bumping `Cargo.toml`, `Packager.toml`, and `CHANGELOG.md`.
3. Merging the Release PR creates tag `vX.Y.Z` and triggers `.github/workflows/release.yml`, which builds, tests, packages all platforms, generates `SHA256SUMS.txt`, and publishes the GitHub Release.
4. Manual builds can also be triggered via `workflow_dispatch` or by pushing a `v*` tag.

> The legacy Tauri v1.0.8 source is preserved on the `v1-tauri` branch/tag history.

## License

MIT License — see [LICENSE](LICENSE).

## Acknowledgments
- Built with [GPUI](https://github.com/zed-industries/zed) and [GPUI Kit](https://gpui-kit.com/)
- Icons by [Lucide](https://lucide.dev/)
- Inspired by [vscode-avdmanager](https://github.com/toroxx/vscode-avdmanager)
