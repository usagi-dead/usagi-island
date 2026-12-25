<p align="center">
  <img src="assets/usagi-island-256.png" alt="Usagi Island Icon" width="96" height="96" />
</p>

<h1 align="center">Usagi Island</h1>

<p align="center">
  <b>A native GPU-accelerated Dynamic Island media player, live audio visualizer &amp; WireGuard VPN widget for Windows 11.</b>
</p>

<p align="center">
  <a href="https://github.com/usagi-dead/usagi-island/releases/latest">
    <img src="https://img.shields.io/github/v/release/usagi-dead/usagi-island?style=flat-square&color=ef4444" alt="Latest Release" />
  </a>
  <img src="https://img.shields.io/badge/OS-Windows%2011-0078D6?style=flat-square&logo=windows11&logoColor=white" alt="Windows 11" />
  <img src="https://img.shields.io/badge/Built%20with-Rust-dea584?style=flat-square&logo=rust&logoColor=black" alt="Built with Rust" />
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/usagi-dead/usagi-island?style=flat-square&color=22c55e" alt="MIT License" />
  </a>
</p>

<p align="center">
  <b>English</b> &nbsp;|&nbsp; <a href="README.ru.md">Русский</a>
</p>

---

**Usagi Island** is built in native **Rust** with **Direct3D 11 + Direct2D + DirectComposition**. No Electron, no WebView, no heavy background runtimes — just a single native `.exe` running at ~0.1% CPU with 120 FPS spring physics.

<p align="center">
  <img src="assets/preview.webp" alt="Usagi Island Showcase" width="100%" />
</p>

<p align="center">
  <img src="assets/preview-mini.webp" alt="Mini-Player Keyboard HUD Demo" />
  <br />
  <sub>Keyboard-only control with live Dynamic Island HUD animations (volume, like/unlike, track switch, VPN)</sub>
</p>

---

## Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/popup-visualizer.webp" alt="Popup Player with Visualizer" width="300" /><br />
      <sub><b>Popup Player + Mini-Player</b> (live waveform &amp; VPN pill)</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/popup-volume.webp" alt="Popup Player with Volume Slider" width="300" /><br />
      <sub><b>Popup Player</b> (vertical hover volume capsule)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/fullscreen-split.webp" alt="Fullscreen Split Layout" width="100%" /><br />
      <sub><b>Fullscreen Stage — Split</b> (vinyl sleeve + SilkWaves)</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/fullscreen-center.webp" alt="Fullscreen Centered Layout" width="100%" /><br />
      <sub><b>Fullscreen Stage — Centered</b> (vinyl sleeve + SilkWaves)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/studio-hyperglass.webp" alt="Usagi Studio HyperGlass" width="100%" /><br />
      <sub><b>Usagi Studio</b> — live GPU <b>HyperGlass</b> backdrop</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/studio-mica.webp" alt="Usagi Studio Mica Alt" width="100%" /><br />
      <sub><b>Usagi Studio</b> — native Windows 11 <b>Mica Alt</b></sub>
    </td>
  </tr>
</table>

---

## Highlights

### 🎵 Three Synchronized Player Modes
- **Mini-Player (Taskbar Island):** Compact floating capsule with spinning vinyl cover art, marquee titles, background progress fill, mouse-wheel volume, smart hover controls, and optional persistent Like (`❤️`) button.
- **Popup Player:** Frosted-glass Fluent Design card (toggleable), symmetric 7-icon transport bar (`Like`, `Shuffle`, `Prev`, `Play/Pause`, `Next`, `Repeat`, `Volume`), vertical hover volume slider, and smooth multi-source switcher (`‹ Source • 1/2 ›`).
- **Fullscreen Stage:** Immersive album showcase in **Split** or **Centered** layouts with rotating vinyl sleeve (including optional smooth **retract-on-pause**), live audio visualizers, auto-hiding controls, and smooth cover crossfades across all modes.

### ✨ Dynamic Island Live HUD
- Global hotkeys (**Volume +/-**, **Mute**, **Like / Unlike**, **Shuffle**, **Repeat**) trigger a smooth spring-animated HUD right inside the mini-player — zero extra windows and zero layout shifts.
- Immersive Like & Unlike animations across Mini, Popup, and Fullscreen players.

### 🎨 Deep Customization & RustyFiles Integration
Almost every detail is freely configurable in **Usagi Studio** — layouts, sizes, offsets, animations, visualizer styles, hotkeys, and behavior — with one-click JSON **Export / Import**:
- **Themes:** **Dark**, **Light**, and **OLED Black** with unified semantic palettes.
- **Window Backdrops:** **Mica**, **Mica Alt**, **Acrylic**, **Solid**, and live GPU **HyperGlass** (`rf-glass`).
- **RustyFiles Ready:** Live sync with RustyFiles (`look.json` theme, accent color, material, font, and language), plus `--theme`, `--lang`, and `--uninstall` CLI flags.
- **Multi-Monitor & Smart Auto-Hide:** Target any monitor (`Monitor 1/2/...`), snap to any screen edge with `±1 px` offsets or drag freely, and automatically hide in fullscreen games/apps.
- **Bilingual UI:** Full **English** and **Russian** interface.

### 🔗 MediaBridge — Like, Shuffle, Repeat & Volume Sync
- **Browser & PWA Players (Local WebSocket Extension):** Built-in extension (1-click extract from **Settings → System & Display**) for **SoundCloud** (tabs & Chrome PWA), **Yandex Music Web**, and **Spotify Web**.
- **Desktop Players (CDP):** 1-click shortcut patcher for **Yandex Music** and **Spotify** — works even when minimized.

### 🌊 Real-Time Audio Visualizer & VPN Pill
- **WASAPI Process Loopback:** Captures audio strictly from the active media player (ignores Discord, games, and system sounds).
- **Styles:** `SilkWaves`, `Wave`, `Bars`, `Mirrored`, `Around Cover` (with configurable vertical bleed/clipping), and `Inside Fluent Card`, plus frequency presets (`Beat Punch`, `Sub Bass`, `Vocal`, `Full Spectrum`).
- **WireGuard / WireSock VPN Pill:** One-click VPN toggle badge with split-tunneling support right next to the media capsule.

---

## Installation

1. **Standalone:** Download the latest **`usagi-island.exe`** (or `.zip`) from [GitHub Releases](https://github.com/usagi-dead/usagi-island/releases/latest) and run it — no installer required.
2. **RustyFiles:** Install directly from the **RustyFiles Add-ons Store** *(coming soon)* for automatic theme/material sync and updates.
3. Right-click the island (or click the gear icon in Popup/Fullscreen) to open **Usagi Studio**.
4. *(Optional)* To enable **Like, Shuffle & Repeat**:
   - **SoundCloud / Web / Chrome PWA:** Open **Settings → System & Display → Integration** and click **Extension**, then load the extracted folder in `chrome://extensions` with *Developer mode* enabled.
   - **Desktop Yandex Music / Spotify:** Click **Shortcuts** in the same card and restart your music app.

---

## Default Global Hotkeys

| Action | Default Shortcut |
| :--- | :--- |
| Play / Pause | `Ctrl + Alt + Space` |
| Next / Previous Track | `Ctrl + Alt + Right` / `Left` |
| Fullscreen Player | `Ctrl + Alt + F` |
| Volume Up / Down / Mute | `Ctrl + Alt + Up` / `Down` / `M` |
| Like / Shuffle / Repeat | `Ctrl + Alt + L` / `S` / `R` |

Every hotkey can be rebound or disabled in **Settings → Hotkeys**.

---

## Building from Source

Requires **Windows 11** and the **Rust** toolchain (`cargo`):

```powershell
git clone https://github.com/usagi-dead/usagi-island.git
cd usagi-island
.\release.ps1
```

The compiled standalone binary will be placed in `dist/usagi-island.exe`.

## License

[MIT](LICENSE)
