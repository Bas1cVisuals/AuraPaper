# Aura Paper

An ultra-lightweight, native **live & static wallpaper engine** written in Rust for **x86_64** and **ARM64** platforms (**Windows 10/11**, **Linux X11/Wayland**, and **macOS Apple Silicon**).

## Supported Platforms & Architectures

| OS | Architectures | Static Wallpapers | Live Video Wallpapers |
| --- | --- | --- | --- |
| **Windows 10 / 11 (24H2+)** | `x86_64`, `ARM64` (Snapdragon X / Copilot+ PC) | Native `IDesktopWallpaper` (`0%` GPU) | Native Direct3D 11 + DXGI + Media Foundation |
| **Linux (X11 & Wayland)** | `x86_64`, `ARM64` (Raspberry Pi, Asahi, etc.) | `gsettings`, `plasma`, `swww`, `swaybg`, `feh` | `mpvpaper` (Wayland) / `mpv` (X11) with `--hwdec=auto` |
| **macOS** | `ARM64` (Apple Silicon), `x86_64` | Native `osascript` desktop picture | Static supported; live video planned |

## Highlights
- **Tiny Footprint & Low Resource Usage**:
  - Single compact release binary (`~1.13 MB` on Windows) with size-optimized LTO (`opt-level = "z"`).
  - **On-Demand UI**: Closing the window destroys the WebView instance and trims working-set memory while the background engine runs quietly in the tray.
  - **Zero Idle Timers**: Frame and watcher timers stop completely when paused or using static wallpapers (`0%` GPU / near-zero CPU).
  - **Eco Mode (30 FPS)**: Optional 30 FPS cap halves composition wakeups on laptops, ARM SBCs, and integrated GPUs.
- **Smart Auto-Pause**:
  - Automatically pauses live video when a fullscreen app or game is active, when running on battery/Energy Saver, or when the session is locked.
- **Broad Format Support**:
  - **Live Video**: `MP4`, `WebM`, `MKV`, `MOV`, `WMV`, `AVI`, `M4V`
  - **Static Images**: `PNG`, `JPG`, `JPEG`, `WebP`, `BMP`
- **Multi-Monitor & Clean Studio UI**:
  - Dual **Obsidian** (dark) & **Ivory** (light) themes, drag-and-drop import, cached JPEG thumbnails, search/filter, and per-display assignment.

## Build from Source

### Windows (`x64` & `ARM64`)
Requires Rust toolchain and Visual Studio Build Tools (MSVC + Windows SDK). WebView2 is preinstalled on Windows 11 (and most Windows 10 systems).

```powershell
# Auto-detect host architecture (x64 or ARM64):
.\build.ps1

# Or explicitly cross-compile for Windows ARM64:
rustup target add aarch64-pc-windows-msvc
.\build.ps1 -Arch arm64
```

### Linux (`x86_64` & `ARM64` / Raspberry Pi)
```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev
# Optional runtime tools for live video, Wayland monitors, & thumbnails:
# sudo apt-get install -y mpv wlr-randr swaybg ffmpegthumbnailer
cargo build --release
```

### macOS (`ARM64` Apple Silicon)
```bash
cargo build --release
```

## License
MIT — see [LICENSE](LICENSE).
