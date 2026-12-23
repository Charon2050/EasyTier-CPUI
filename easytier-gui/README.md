# EasyTier GUI (CPUI)

A pure-Rust cross-platform native GUI for EasyTier built with [CPUI](https://cpui.io/) — zero Node.js, zero WebView, and zero GPU context required.

## Features

- **Left Profile List + Right Live Workspace**: Resizable profile sidebar on desktop and slide-over sheet drawer on mobile (`< 760px`), with borderless tonal cards (light cards on gray canvas / dark obsidian cards on charcoal canvas).
- **Live Connection Dashboard & Traffic Chart**: When a profile is running, displays Virtual IPv4 (with one-click copy), connected P2P/Relay peer counts, cumulative RX/TX traffic, NAT & latency KPIs, a real-time 60-second RX/TX throughput curve, sortable peers table (bare virtual IP with inline copy icon), and selectable/copyable event logs.
- **Frameless Custom Windows Title Bar**: Native Windows decorations are replaced with an integrated draggable header and custom-drawn Minimize, Maximize/Restore (with Windows 11 Snap Layouts), and Close controls.
- **Zero-Dependency Single-File Portable & Installer Editions**: On Windows, the officially signed WireGuard `wintun.dll` is embedded directly inside `easytier-gui.exe` and provisioned automatically at runtime, enabling true single-file portable distribution alongside an NSIS installer (`easytier-gui/installer/windows.nsi`).
- **Full Configuration Editor + Raw TOML**: Edit basic identity, DHCP/static IP, public/manual peers, subnet proxy CIDRs, exit nodes, SOCKS5 proxy, port forwards, transport listeners, KCP/QUIC/FEC flags, and full raw TOML with real-time validation. Every setting uses clean hover `?` help tooltips instead of verbose inline captions.
- **Empty-State Onboarding**: Guides first-time users to create a new profile, paste TOML directly from the clipboard, import from a remote URL, or load a local `.toml` file.
- **Remote URL Import & Scheduled Auto-Sync**: Import EasyTier TOML from HTTP/HTTPS URLs, configure periodic refresh intervals (15m–24h), detect changes via ETag/SHA-256, and optionally hot-reload running networks on update.
- **System Tray Quick Start/Stop**: Right-click the Windows / macOS / Linux tray icon to start or stop any saved profile directly.
- **Light / Dark / System Themes & Bilingual UI**: Instant Light/Dark/System appearance switching and Chinese/English localization.

## Build from Source

### Prerequisites

- Rust 1.95+ (managed automatically via `rust-toolchain.toml`)
- `protoc` (Protocol Buffers compiler 35.1+)
- On Linux: `libx11-dev libx11-xcb-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev fontconfig libdbus-1-dev`
- On Windows: Visual Studio Build Tools (MSVC), `libclang` (for `kcp-sys`), `7z` (for `thunk-rs`)

### Desktop (Windows / macOS / Linux)

```bash
# Run in development (pass --no-elevate to skip UAC/sudo for UI testing)
cargo run -p easytier-gui -- --no-elevate

# Build release binary (standalone single-file portable on Windows/Linux)
cargo build --release -p easytier-gui

# Build Windows NSIS installer
makensis easytier-gui/installer/windows.nsi

# Package macOS / Linux installers (.dmg / .deb) via cargo-packager
cargo install cargo-packager --locked
cargo packager --release -p easytier-gui
```

### Android (APK)

```bash
# Install Android target & cargo-ndk
rustup target add aarch64-linux-android
cargo install cargo-ndk

# Build release APK (requires Android SDK 35 + NDK 27 + JDK 17)
cd easytier-gui/android
./gradlew assembleRelease -Pcpui.abis=arm64-v8a
```

### Regenerate UI Screenshots (Headless Offscreen)

```bash
cargo run -p easytier-gui --example render_screenshots -- ./target/screenshots
```
