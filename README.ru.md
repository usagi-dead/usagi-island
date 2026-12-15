<div align="center">

<img src="logo.ico" width="72" height="72" alt="Usagi Island Logo" />

# Usagi Island

**Нативный Rust медиа- и VPN-островок для Windows 11 и RustyFiles**

[![Последний релиз](https://img.shields.io/github/v/release/usagi-dead/usagi-island?style=flat-square&color=f25c54&label=Релиз)](https://github.com/usagi-dead/usagi-island/releases/latest)
[![Платформа](https://img.shields.io/badge/Платформа-Windows%2011-1c1c1e?style=flat-square)](https://github.com/usagi-dead/usagi-island/releases/latest)
[![Сделано на Rust](https://img.shields.io/badge/Сделано%20на-Rust%20%2B%20Direct2D-1c1c1e?style=flat-square)](#)

[English](README.md) · **[Русский](README.ru.md)**

</div>

---

## Скриншоты

<div align="center">

<img src="screenshots/6.png" alt="Полноэкранный плеер" width="100%" />

<br /><br />

<table>
  <tr>
    <td align="center" valign="middle" width="46%">
      <img src="screenshots/1.png" alt="Большой плеер" width="320" />
    </td>
    <td align="center" valign="middle" width="54%">
      <p><b>Мини-плеер (обычный вид и при наведении)</b></p>
      <p><img src="screenshots/4.png" alt="Мини-плеер" width="320" /></p>
      <p><img src="screenshots/5.png" alt="Мини-плеер при наведении" width="320" /></p>
      <br />
      <p><b>Капсула WireGuard / AmneziaWG VPN</b></p>
      <p>
        <img src="screenshots/2.png" alt="VPN выключен" height="44" />
        &nbsp;&nbsp;
        <img src="screenshots/3.png" alt="VPN включён" height="44" />
      </p>
    </td>
  </tr>
</table>

</div>

---

## Возможности

- **Нативный движок Direct2D / DirectWrite** — плавные 60+ FPS пружинные анимации в стиле macOS, настоящее размытие фона (frosted glass) и минимальное потребление ресурсов без Electron и WebView.
- **Дизайн под RustyFiles и Windows 11** — точные цвета поверхностей `#1C1C1E` (тёмная) и `#F5F5F7` (светлая), концентрические скругления и режим `Force Topmost` поверх сторонних панелей задач.
- **Большой и полноэкранный плеер**:
  - Квадратная обложка 1:1 с автоматической фоновой подгрузкой **HD-обложек** (`500×500` / `600×600` через iTunes / Deezer).
  - Живой **аудио-визуализатор** (Столбцы, Зеркальный, Волна Безье и динамическая Beat Aura вокруг обложки).
  - Встроенный **ползунок громкости приложения** (WASAPI) — независимо регулирует громкость SoundCloud, Яндекс Музыки, браузеров и Spotify.
  - Переключатель активных источников воспроизведения (`‹ SoundCloud • 1/2 ›`).
- **Синхронизация с SoundCloud Desktop и Яндекс Музыкой** — нативный UIAutomation-мост для кнопок Shuffle, Repeat (`Выкл` / `Плейлист` / `Один трек`) и точной шкалы прогресса.
- **Капсула WireGuard / AmneziaWG VPN** — переключение туннеля в один клик с анимациями подключения/отключения, 4 стилями отображения и опциональной зелёной заливкой.
- **Usagi Studio** — встроенное окно настроек (ПКМ по островку → *Настройки*) с пресетами, глобальными горячими клавишами, выбором монитора и тумблером автозапуска Windows.
- **Встроенное автообновление** — автоматически проверяет новые версии на GitHub Releases и обновляет `usagi-island.exe` в один клик.

---

## Установка и запуск

1. Скачай **`usagi-island.exe`** из [**последнего релиза**](https://github.com/usagi-dead/usagi-island/releases/latest).
2. Запусти `usagi-island.exe` (установка не требуется).
3. Нажми ПКМ по островку или иконке в трее, чтобы открыть **Usagi Studio** и настроить позицию, монитор, внешний вид, хоткеи и автозапуск.

### Управление
- **ЛКМ по обложке** — Пауза / Воспроизведение (настраивается).
- **Колёсико мыши над мини-плеером** — Следующий / Предыдущий трек.
- **ЛКМ по мини-плееру** — Открыть / закрыть большой плеер.
- **ПКМ** — Контекстное меню.

---

## Сборка из исходников

Требуется установленный Rust (`stable-x86_64-pc-windows-gnu` или `msvc`):

```powershell
.\release.ps1
```

Готовый файл с вшитой иконкой `logo.ico` появится в `dist\usagi-island.exe`.
