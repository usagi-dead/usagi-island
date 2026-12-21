# Usagi Island

> **Language:** English | [Русский](README.ru.md)

**Usagi Island** is a lightweight, GPU-accelerated **Dynamic Island** media controller, live audio visualizer, and WireGuard / WireSock VPN widget for **Windows 11**, written in native **Rust** with **Direct3D 11 + Direct2D + DirectComposition**.

No Electron, no WebView, no heavy background runtimes — just a single ~1.7 MB native `.exe` that runs at ~0.1% CPU and 120 FPS spring physics.

---

## Highlights

### 🎵 Three Synchronized Player Modes
- **Mini-Player (Taskbar Island):** Compact floating capsule with spinning vinyl cover art, marquee titles, background progress fill, optional Like (`❤️`) button, and hover-reveal transport controls.
- **Popup Player:** Frosted-glass acrylic card with Fluent Design layout, symmetric 7-icon transport bar (`Like`, `Shuffle`, `Prev`, `Play/Pause`, `Next`, `Repeat`, `Volume`), vertical hover volume capsule, and smooth source switcher (`‹ Source • 1/2 ›`).
- **Fullscreen Stage:** Immersive album showcase with rotating vinyl sleeve + fixed directional studio lighting, `SilkWaves` / `Wave` / `Bars` audio visualizers, auto-hiding top-right controls, and seamless Play/Pause geometric morph.

### 🔗 MediaBridge — Like, Shuffle & Repeat (v1.4.0)
- **Desktop Players (CDP):** 1-click shortcut patcher in Settings for **Yandex Music** and **Spotify** — works even when the player window is minimized, and automatically disables Shuffle/Repeat on Yandex Music's *My Wave*.
- **Browser & PWA Players (WebSocket Extension):** Built-in browser extension (auto-extracted with 1 click from Settings → System & Display) for **SoundCloud** (tabs & Chrome PWA), **Yandex Music Web**, and **Spotify Web**.
- **Isolated Channels:** Browser WebSocket and Desktop CDP run in completely isolated slots with smart auto-follow when a new source starts playing.

### ✨ macOS Dynamic Island Live HUD
- Global hotkeys (**Volume +/-**, **Mute**, **Like**, **Shuffle**, **Repeat**) trigger a smooth spring-animated HUD right inside the mini-player capsule — zero extra windows and zero layout shifts.
- Immersive Like animations with elastic spring pop, crimson glow, and 6-spark radial burst across Mini, Popup, and Fullscreen players.

### 🌊 Real-Time Audio Visualizer
- **WASAPI Process Loopback:** Captures audio strictly from the active media player (ignores Discord voices, games, and system notifications).
- **Styles:** `SilkWaves`, `Wave`, `Bars`, `Mirrored`, `Around Cover`, and `Inside Fluent Card` with frequency presets (`Beat Punch`, `Sub Bass`, `Vocal`, `Full Spectrum`) and per-player gain controls.

### ⚡ Hardware GPU Acceleration & Studio Settings
- **Direct3D 11 + DirectComposition** rendering with live GPU Gaussian blur (`CLSID_D2D1GaussianBlur`) and adaptive FPS throttling.
- **Settings Studio:** WinUI 3 / RustyFiles-inspired settings window with 120 Hz inertial smooth scrolling, full Dark & Light theme support, multi-monitor targeting (`Monitor 1/2/...`), pixel-exact positioning (`±1 px`), and 1-click GitHub auto-updater.
- **WireGuard / WireSock VPN Pill:** One-click VPN toggle badge with split-tunneling support right next to the media capsule.

---

## Installation

1. Download the latest **`usagi-island.exe`** from [GitHub Releases](https://github.com/usagi-dead/usagi-island/releases/latest).
2. Run `usagi-island.exe` — no installer required.
3. Right-click the island (or click the gear icon in the Popup/Fullscreen player) to open **Settings Studio**.
4. *(Optional)* To enable **Like, Shuffle & Repeat**:
   - **Desktop Yandex Music / Spotify:** Open **Settings → System & Display → Integration** and click **Shortcuts**, then restart your music app.
   - **SoundCloud / Web / Chrome PWA:** Click **Extension** in the same card — Usagi Island automatically extracts the extension + setup guide and copies the folder path to your clipboard. Load it in `chrome://extensions` with *Developer mode* enabled.

---

## Default Global Hotkeys

| Action | Default Shortcut |
| :--- | :--- |
| Play / Pause | `Ctrl + Alt + Space` |
| Next / Previous Track | `Ctrl + Alt + Right` / `Left` |
| Fullscreen Player | `Ctrl + Alt + F` |
| Volume Up / Down / Mute | `Ctrl + Alt + Up` / `Down` / `M` |
| Like / Shuffle / Repeat | `Ctrl + Alt + L` / `S` / `R` |

All hotkeys can be customized or disabled in **Settings → Hotkeys**.

---

## Building from Source

Requires **Windows 11** and the **Rust** toolchain (`cargo`):

```powershell
git clone https://github.com/usagi-dead/usagi-island.git
cd usagi-island
.\release.ps1
```

The compiled standalone binary will be placed in `dist/usagi-island.exe`.
