<p align="center">
  <img src=".github/assets/banner.svg" alt="Aura Paper Banner" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/Bas1cVisuals/AuraPaper/actions/workflows/ci.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/Bas1cVisuals/AuraPaper/ci.yml?branch=main&style=for-the-badge&label=CI&color=0F3D2E&labelColor=141414" alt="CI Status" />
  </a>
  <a href="https://github.com/Bas1cVisuals/AuraPaper/releases/tag/v0.1.0">
    <img src="https://img.shields.io/github/v/release/Bas1cVisuals/AuraPaper?style=for-the-badge&label=Release&color=C9A646&labelColor=141414" alt="Latest Release" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-F9F4ED?style=for-the-badge&labelColor=141414" alt="MIT License" />
  </a>
  <img src="https://img.shields.io/badge/Rust-Native%201.13%20MB-0F3D2E?style=for-the-badge&labelColor=141414" alt="Rust Native 1.13 MB" />
  <img src="https://img.shields.io/badge/Arch-x86__64%20%7C%20ARM64-C9A646?style=for-the-badge&labelColor=141414" alt="Architectures" />
</p>

<p align="center">
  <strong>A feather-light, zero-bloat native wallpaper &amp; live video wallpaper engine.</strong><br/>
  Hardware-accelerated video playback, native static wallpapers with <code>0%</code> GPU usage, and an on-demand studio UI that frees memory the moment you close it to the tray.
</p>

---

## Download & Install

For everyday users (no coding or build tools required), download the installer for your device from the [**v0.1.0 Releases page**](https://github.com/Bas1cVisuals/AuraPaper/releases/tag/v0.1.0):

| Platform | Architecture | Recommended Installer | Portable Binary |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11 (24H2+)** | `x86_64` *(Most PCs)* | [**`AuraPaper-Setup-x86_64.exe`**](https://github.com/Bas1cVisuals/AuraPaper/releases/download/v0.1.0/AuraPaper-Setup-x86_64.exe) | [`aurapaper-windows-x86_64.exe`](https://github.com/Bas1cVisuals/AuraPaper/releases/download/v0.1.0/aurapaper-windows-x86_64.exe) |
| **Windows 11 on ARM** | `ARM64` *(Snapdragon X)* | [**`AuraPaper-Setup-arm64.exe`**](https://github.com/Bas1cVisuals/AuraPaper/releases/download/v0.1.0/AuraPaper-Setup-arm64.exe) | [`aurapaper-windows-arm64.exe`](https://github.com/Bas1cVisuals/AuraPaper/releases/download/v0.1.0/aurapaper-windows-arm64.exe) |
| **Ubuntu / Debian** | `x86_64` | [**`aurapaper_0.1.0_amd64.deb`**](https://github.com/Bas1cVisuals/AuraPaper/releases/download/v0.1.0/aurapaper_0.1.0_amd64.deb) | [`aurapaper-linux-x86_64.tar.gz`](https://github.com/Bas1cVisuals/AuraPaper/releases/download/v0.1.0/aurapaper-linux-x86_64.tar.gz) |
| **Linux ARM64 / Raspberry Pi** | `ARM64` | [**`aurapaper_0.1.0_arm64.deb`**](https://github.com/Bas1cVisuals/AuraPaper/releases/download/v0.1.0/aurapaper_0.1.0_arm64.deb) | [`aurapaper-linux-arm64.tar.gz`](https://github.com/Bas1cVisuals/AuraPaper/releases/download/v0.1.0/aurapaper-linux-arm64.tar.gz) |
| **macOS** | `ARM64` *(Apple Silicon)* | [**`AuraPaper-macOS-arm64.dmg`**](https://github.com/Bas1cVisuals/AuraPaper/releases/download/v0.1.0/AuraPaper-macOS-arm64.dmg) | [`aurapaper-macos-arm64.tar.gz`](https://github.com/Bas1cVisuals/AuraPaper/releases/download/v0.1.0/aurapaper-macos-arm64.tar.gz) |

### Quick Install Steps
- **Windows**: Download `AuraPaper-Setup-x86_64.exe` (or `arm64.exe` on Snapdragon laptops) and double-click to install. *(If Windows SmartScreen shows "Windows protected your PC" for a new unsigned app, click **More info → Run anyway**.)*
- **Ubuntu / Debian / Raspberry Pi OS**: Download the `.deb` file and double-click it, or run `sudo apt install ./aurapaper_0.1.0_amd64.deb`.
- **macOS (Apple Silicon)**: Open `AuraPaper-macOS-arm64.dmg` and drag **Aura Paper** into **Applications**.

---

## Why Aura Paper?

Most wallpaper engines keep a heavy browser engine running in RAM 24/7. **Aura Paper** is engineered to stay invisible to your CPU, GPU, and battery:

- **~1.13 MB Standalone Binary** — Built in pure Rust with size-optimized LTO (`opt-level = "z"`) and zero external runtime bundles.
- **On-Demand UI + Memory Trim** — Closing the window destroys the WebView instance and trims working-set memory while your wallpaper runs quietly in the tray.
- **Zero Idle Timers** — Both frame ticks and fullscreen/battery watchers stop completely when paused or using static wallpapers (`0%` GPU).
- **Hardware-Accelerated Live Video** — Uses **Direct3D 11 + DXGI SwapChain + Media Foundation** on Windows (supporting both classic `WorkerW` and **Windows 11 24H2+ `Progman`** raised-desktop layering) and hardware-decoded **`mpvpaper` / `mpv`** on Linux.
- **Smart Auto-Pause** — Automatically pauses live playback when a fullscreen app or game is active, when on battery / Energy Saver, or when the session is locked (`Win+L`).
- **Eco Mode (30 FPS Cap)** — Optional toggle halves desktop composition wakeups for maximum laptop and ARM SBC battery life.
- **Multi-Monitor & Fit Control** — Apply one wallpaper across all displays or assign independently per monitor (`Fill`, `Fit`, `Stretch`), with automatic display hot-plug recovery.
- **Obsidian & Ivory Studio UI** — Dual theme (**Obsidian Black** & **Warm Ivory**), drag-and-drop import, cached JPEG thumbnails, search/filters, mute & volume controls, and Launch on Startup (`--minimized`).

---

## Supported Formats & Platform Matrix

| Feature | Windows (`x64` / `ARM64`) | Linux (`x64` / `ARM64`) | macOS (`ARM64`) |
| :--- | :---: | :---: | :---: |
| **Static Wallpapers** (`PNG`, `JPG`, `WebP`, `BMP`) | Native `IDesktopWallpaper` | `gsettings`, `plasma`, `swww`, `swaybg`, `feh` | Native `osascript` |
| **Live Video** (`MP4`, `WebM`, `MKV`, `MOV`, `WMV`, `AVI`) | D3D11 + Media Foundation | `mpvpaper` (Wayland) / `mpv` (X11) | Planned |
| **Auto-Pause on Battery** | `GetSystemPowerStatus` | `/sys/class/power_supply` | `pmset -g batt` |
| **Auto-Pause on Fullscreen / Lock** | Native Win32 + WTS | — | — |
| **System Tray & Autostart** | `Shell_NotifyIconW` + Registry | XDG `.desktop` autostart | — |

---

## Design Language

Aura Paper pairs an editorial, distraction-free studio interface with two signature themes:

| Role | Name | Hex |
| :--- | :--- | :--- |
| Primary Canvas | **Obsidian Black** | `#000000` |
| Card Surface | **Charcoal Slate** | `#141414` |
| Hairline Divider | **Hairline Border** | `#262626` |
| Primary Accent | **Deep Forest Green** | `#0F3D2E` |
| Highlight / Active Ring | **Antique Gold** | `#C9A646` |
| Light Canvas | **Warm Ivory** | `#F9F4ED` |
| Primary Ink / Light Cards | **Pure White** | `#FFFFFF` |
| Muted Labels | **Ash Gray** | `#8E8E93` |

---

## Build from Source

### Windows (`x64` & `ARM64`)
Requires the Rust toolchain, MSVC Build Tools, and Windows 10/11 SDK (WebView2 is preinstalled on Windows 11 and most Windows 10 PCs):

```powershell
# Auto-detect host architecture (x64 or ARM64)
.\build.ps1

# Cross-compile for Windows ARM64
rustup target add aarch64-pc-windows-msvc
.\build.ps1 -Arch arm64
```

### Linux (`x86_64` & `ARM64` / Raspberry Pi)
```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev

# Optional runtime tools for live video, Wayland outputs, and thumbnails:
# sudo apt-get install -y mpv wlr-randr swaybg ffmpegthumbnailer

cargo build --release
```

### macOS (`ARM64` Apple Silicon)
```bash
cargo build --release
```

---

## License

Released under the [MIT License](LICENSE).
