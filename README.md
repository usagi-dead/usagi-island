<div align="center">

<img src="logo.ico" width="72" height="72" alt="Usagi Island Logo" />

# Usagi Island

**Native Rust Media & VPN Island Overlay for Windows 11 & RustyFiles**

[![Latest Release](https://img.shields.io/github/v/release/usagi-dead/usagi-island?style=flat-square&color=f25c54&label=Release)](https://github.com/usagi-dead/usagi-island/releases/latest)
[![Platform](https://img.shields.io/badge/Platform-Windows%2011-1c1c1e?style=flat-square)](https://github.com/usagi-dead/usagi-island/releases/latest)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust%20%2B%20Direct2D-1c1c1e?style=flat-square)](#)

[English](README.md) · **[Русский](README.ru.md)**

</div>

---

## Preview

<div align="center">

<img src="screenshots/6.png" alt="Fullscreen Player" width="100%" />

<br /><br />

<table>
  <tr>
    <td align="center" valign="middle" width="46%">
      <img src="screenshots/1.png" alt="Expanded Popup Player" width="320" />
    </td>
    <td align="center" valign="middle" width="54%">
      <p><b>Mini-Bar (Idle & Hover Controls)</b></p>
      <p><img src="screenshots/4.png" alt="Mini-Bar Idle" width="320" /></p>
      <p><img src="screenshots/5.png" alt="Mini-Bar Hover Controls" width="320" /></p>
      <br />
      <p><b>WireGuard / AmneziaWG VPN Capsule</b></p>
      <p>
        <img src="screenshots/2.png" alt="VPN Off" height="44" />
        &nbsp;&nbsp;
        <img src="screenshots/3.png" alt="VPN On" height="44" />
      </p>
    </td>
  </tr>
</table>

</div>

---

## Features

- **Pure Native Direct2D / DirectWrite Engine** — 60+ FPS macOS spring physics, frosted-glass backdrop blur, zero Electron or WebView overhead.
- **RustyFiles & Windows 11 Aesthetic** — exact `#1C1C1E` (dark) and `#F5F5F7` (light) surfaces, concentric rounded corners, and `Force Topmost` support above custom docks.
- **Expanded Popup & Fullscreen Player**:
  - Exact 1:1 cover art with automatic background **HD cover fetching** (`500×500` / `600×600` via iTunes & Deezer APIs).
  - Real-time **Audio Visualizer** (Bars, Mirrored, Cubic Bezier Wave, and 8-lobe FFT Beat Aura).
  - Native **Per-App WASAPI Volume Slider** (controls SoundCloud, Yandex Music, Firefox, Chrome, Spotify independently).
  - Multi-session **Source Switcher** (`‹ SoundCloud • 1/2 ›`).
- **SoundCloud Desktop & Yandex Music Sync** — native UIAutomation bridge for Shuffle, Repeat (`Off` / `Playlist` / `One Track`), and live timeline progress.
- **WireGuard / AmneziaWG VPN Capsule** — one-click tunnel toggle with animated connecting/connected states, 4 badge styles, and optional emerald tint.
- **Usagi Studio** — built-in settings window (right-click the island → *Настройки*) with presets, global hotkeys, per-monitor targeting, and Windows autostart toggle.
- **Built-in Auto-Updater** — automatically checks GitHub Releases and updates `usagi-island.exe` in place with one click.

---

## Quick Start

1. Download **`usagi-island.exe`** from the [**Latest Release**](https://github.com/usagi-dead/usagi-island/releases/latest).
2. Run `usagi-island.exe` (no installation required).
3. Right-click the island or tray icon to open **Usagi Studio** and customize position, monitor, visuals, hotkeys, and Windows autostart.

### Interactions
- **Left-click cover art** — Play / Pause (configurable).
- **Mouse wheel over mini-bar** — Next / Previous track.
- **Left-click mini-bar** — Open / close the Expanded Player.
- **Right-click** — Fluent context menu.

---

## Building from Source

Requires Rust (`stable-x86_64-pc-windows-gnu` or `msvc`):

```powershell
.\release.ps1
```

The compiled executable with embedded `logo.ico` will be placed in `dist\usagi-island.exe`.
