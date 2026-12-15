# Usagi Island

A standalone, lightweight, native Rust media & WireGuard/AmneziaWG VPN island overlay for **Windows 11** (designed to match **RustyFiles** and macOS-style Fluent UI).

## Features

- **Native Direct2D / DirectWrite UI** — 60+ FPS macOS spring animations, frosted-glass backdrop blur, zero Electron/WebView overhead.
- **Media Island & Expanded Player** — 1:1 cover art, HD cover fetching, per-app WASAPI volume slider, multi-session source switcher (`‹ Source • 1/2 ›`), and live audio visualizer (Bars / Mirrored / Wave / Beat Aura).
- **SoundCloud Desktop & Yandex Music Support** — native UIAutomation bridge for Shuffle, Repeat (`Off` / `Playlist` / `One Track`), and live timeline sync.
- **WireGuard / AmneziaWG VPN Capsule** — one-click tunnel toggle with animated connecting/connected states and customizable badge styles.
- **Usagi Studio** — built-in settings window (right-click the island → *Настройки*) with presets, global hotkeys, light/dark RustyFiles themes (`#1C1C1E` / `#F5F5F7`), and Windows autostart toggle.
- **Auto-Updates** — checks GitHub Releases automatically and updates in place with one click.

## Download & Install

1. Download **`usagi-island.exe`** from the [Latest Release](https://github.com/usagi-dead/usagi-island/releases/latest).
2. Run `usagi-island.exe`.
3. Right-click the island (or tray icon) to open **Usagi Studio** and customize position, monitor, style, and autostart.

## Building from Source

```powershell
.\release.ps1
```
