<div align="center">
  <img src="assets/usagi-island-256.png" alt="Usagi Island Icon" width="88" height="88" />
  <h1>Usagi Island</h1>
  <p>A lightweight Dynamic Island media player, audio visualizer, and WireGuard VPN widget for Windows 11.</p>
  <p>
    <a href="https://github.com/usagi-dead/usagi-island/releases/latest"><img src="https://img.shields.io/github/v/release/usagi-dead/usagi-island?style=flat-square&color=ef4444" alt="Latest Release" /></a>
    <img src="https://img.shields.io/badge/OS-Windows%2011-0078D6?style=flat-square&logo=windows11&logoColor=white" alt="Windows 11" />
    <img src="https://img.shields.io/badge/Built%20with-Rust-dea584?style=flat-square&logo=rust&logoColor=black" alt="Built with Rust" />
    <a href="LICENSE"><img src="https://img.shields.io/github/license/usagi-dead/usagi-island?style=flat-square&color=22c55e" alt="MIT License" /></a>
  </p>
  <p><b>English</b> &nbsp;|&nbsp; <a href="README.ru.md">Русский</a></p>
</div>

---

Usagi Island is a native Windows 11 desktop app written in Rust using Direct3D 11, Direct2D, and DirectComposition. It ships as a single executable without Electron or WebView, stays around 0.1% CPU at idle, and animates at up to 120 FPS.

<p align="center">
  <img src="assets/preview.webp" alt="Usagi Island Showcase" width="100%" />
</p>

<p align="center">
  <img src="assets/preview-mini.webp" alt="Mini-Player Keyboard HUD Demo" />
  <br />
  <sub>Controlling playback, volume, likes, and VPN using global hotkeys</sub>
</p>

---

## Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/popup-visualizer.webp" alt="Popup Player with Visualizer" width="300" /><br />
      <sub>Popup player with waveform visualizer, mini-player, and VPN toggle</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/popup-volume.webp" alt="Popup Player with Volume Slider" width="300" /><br />
      <sub>Popup player with vertical volume slider</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/fullscreen-split.webp" alt="Fullscreen Split Layout" width="100%" /><br />
      <sub>Fullscreen mode (Split layout with vinyl cover and SilkWaves)</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/fullscreen-center.webp" alt="Fullscreen Centered Layout" width="100%" /><br />
      <sub>Fullscreen mode (Centered layout)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/studio-hyperglass.webp" alt="Usagi Studio HyperGlass" width="100%" /><br />
      <sub>Settings window with HyperGlass backdrop</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/studio-mica.webp" alt="Usagi Studio Mica Alt" width="100%" /><br />
      <sub>Settings window with Mica Alt backdrop</sub>
    </td>
  </tr>
</table>

---

## Features

### Player modes
- **Mini-player:** sits on the taskbar or floats anywhere on screen. Shows spinning vinyl art, scrolling track titles, background progress fill, mouse-wheel volume, hover controls, and an optional always-visible Like button.
- **Popup player:** opens on click with a Fluent card layout (can be turned off), full transport controls (Like, Shuffle, Prev, Play/Pause, Next, Repeat, Volume), a vertical hover volume slider, and a switcher when multiple media apps are running.
- **Fullscreen mode:** comes in Split and Centered layouts with a rotating vinyl record (which can slide back into the sleeve on pause), audio visualizers, auto-hiding buttons, and crossfade cover transitions.

### In-place HUD notifications
Pressing global hotkeys for volume, mute, like/unlike, shuffle, or repeat shows a short animation directly inside the mini-player without opening extra popups or shifting the layout.

### Settings and RustyFiles integration
Most visual and behavioral options can be adjusted in **Usagi Studio** (layouts, sizes, offsets, animations, visualizer styles, hotkeys, and JSON config export/import):
- **Themes:** Dark, Light, and OLED Black.
- **Window materials:** Mica, Mica Alt, Acrylic, Solid, and GPU HyperGlass (`rf-glass`).
- **RustyFiles support:** syncs theme, accent color, backdrop material, font, and language from `look.json`, and supports `--theme`, `--lang`, and `--uninstall` CLI flags.
- **Multi-monitor:** pick any monitor, snap to any screen edge with 1 px precision (or drag freely), and auto-hide when fullscreen games or apps are active.
- **Languages:** English and Russian UI.

### MediaBridge (Like, Shuffle, Repeat, Volume)
- **Browser and PWA players:** includes a local WebSocket browser extension (extracted in one click from **Settings > System & Display**) for SoundCloud (tabs and Chrome PWA), Yandex Music Web, and Spotify Web.
- **Desktop players:** includes a one-click shortcut patcher for Yandex Music and Spotify desktop apps so controls keep working even when the window is minimized.

### Audio visualizer and VPN toggle
- **WASAPI Process Loopback:** reads audio only from the active media player, ignoring Discord, games, and system sounds.
- **Visualizer styles:** SilkWaves, Wave, Bars, Mirrored, Around Cover (with configurable vertical bleed/clipping), and Inside Fluent Card, with frequency presets (Beat Punch, Sub Bass, Vocal, Full Spectrum).
- **WireGuard / WireSock VPN pill:** one-click VPN toggle with split-tunneling support right next to the mini-player.

---

## Installation

1. **Standalone:** download the latest `usagi-island.exe` (or `.zip`) from [GitHub Releases](https://github.com/usagi-dead/usagi-island/releases/latest) and run it. No installer is needed.
2. **RustyFiles:** will also be available in the RustyFiles Add-ons Store with automatic theme sync and updates.
3. Right-click the mini-player (or click the gear icon in Popup/Fullscreen) to open **Usagi Studio**.
4. *(Optional)* To enable Like, Shuffle, and Repeat:
   - **SoundCloud / Web / Chrome PWA:** go to **Settings > System & Display > Integration**, click **Extension**, and load the extracted folder in `chrome://extensions` with Developer mode enabled.
   - **Desktop Yandex Music / Spotify:** click **Shortcuts** in the same section and restart your music app.

---

## Default hotkeys

| Action | Shortcut |
| :--- | :--- |
| Play / Pause | `Ctrl + Alt + Space` |
| Next / Previous track | `Ctrl + Alt + Right` / `Left` |
| Fullscreen mode | `Ctrl + Alt + F` |
| Volume Up / Down / Mute | `Ctrl + Alt + Up` / `Down` / `M` |
| Like / Shuffle / Repeat | `Ctrl + Alt + L` / `S` / `R` |

Any hotkey can be changed or disabled in **Settings > Hotkeys**.

---

## Building from source

Requires Windows 11 and the Rust toolchain (`cargo`):

```powershell
git clone https://github.com/usagi-dead/usagi-island.git
cd usagi-island
.\release.ps1
```

The compiled binary is written to `dist/usagi-island.exe`.

## License

[MIT](LICENSE)
