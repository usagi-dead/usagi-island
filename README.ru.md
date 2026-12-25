<p align="center">
  <img src="assets/usagi-island-256.png" alt="Иконка Usagi Island" width="96" height="96" />
</p>

<h1 align="center">Usagi Island</h1>

<p align="center">
  <b>Нативный Dynamic Island медиаплеер, живой аудиовизуализатор и виджет WireGuard VPN для Windows 11.</b>
</p>

<p align="center">
  <a href="https://github.com/usagi-dead/usagi-island/releases/latest">
    <img src="https://img.shields.io/github/v/release/usagi-dead/usagi-island?style=flat-square&color=ef4444" alt="Последний релиз" />
  </a>
  <img src="https://img.shields.io/badge/OS-Windows%2011-0078D6?style=flat-square&logo=windows11&logoColor=white" alt="Windows 11" />
  <img src="https://img.shields.io/badge/Built%20with-Rust-dea584?style=flat-square&logo=rust&logoColor=black" alt="Написано на Rust" />
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/usagi-dead/usagi-island?style=flat-square&color=22c55e" alt="Лицензия MIT" />
  </a>
</p>

<p align="center">
  <a href="README.md">English</a> &nbsp;|&nbsp; <b>Русский</b>
</p>

---

**Usagi Island** написан на нативном **Rust** с аппаратным ускорением **Direct3D 11 + Direct2D + DirectComposition**. Никакого Electron и WebView — один автономный `.exe`, потребляющий ~0.1% CPU в покое с плавной пружинной физикой 120 FPS.

<p align="center">
  <img src="assets/preview.webp" alt="Демонстрация Usagi Island" width="100%" />
</p>

<p align="center">
  <img src="assets/preview-mini.webp" alt="Управление мини-плеером с клавиатуры" />
  <br />
  <sub>Управление чисто с клавиатуры с живым HUD внутри мини-плеера (громкость, лайк/снятие лайка, переключение треков, VPN)</sub>
</p>

---

## Скриншоты

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/popup-visualizer.webp" alt="Большой плеер с визуализатором" width="300" /><br />
      <sub><b>Большой плеер + Мини-плеер</b> (волна-визуализатор и кнопка VPN)</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/popup-volume.webp" alt="Большой плеер со слайдером громкости" width="300" /><br />
      <sub><b>Большой плеер</b> (вертикальный ховер-слайдер громкости)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/fullscreen-split.webp" alt="Полноэкранный режим — Split" width="100%" /><br />
      <sub><b>Полноэкранный режим — Split</b> (виниловая пластинка + SilkWaves)</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/fullscreen-center.webp" alt="Полноэкранный режим — по центру" width="100%" /><br />
      <sub><b>Полноэкранный режим — по центру</b> (виниловая пластинка + SilkWaves)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/studio-hyperglass.webp" alt="Настройки Usagi Studio с HyperGlass" width="100%" /><br />
      <sub><b>Usagi Studio</b> — живое GPU-стекло <b>HyperGlass</b></sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/studio-mica.webp" alt="Настройки Usagi Studio с Mica Alt" width="100%" /><br />
      <sub><b>Usagi Studio</b> — нативный материал <b>Mica Alt</b></sub>
    </td>
  </tr>
</table>

---

## Основные возможности

### 🎵 Три синхронизированных режима плеера
- **Мини-плеер (на панели задач):** Компактная капсула с вращающимся винилом, бегущей строкой, фоновым прогресс-баром, регулировкой громкости колёсиком мыши, выезжающими при наведении кнопками и опциональной постоянной кнопкой лайка (`❤️`).
- **Большой плеер (Popup):** Матовая карточка в стиле Fluent Design (отключаемая), симметричный ряд из 7 иконок (`Лайк`, `Shuffle`, `Пред.`, `Play/Pause`, `След.`, `Repeat`, `Громкость`), вертикальный ховер-слайдер громкости и плавный переключатель источников (`‹ Источник • 1/2 ›`).
- **Полноэкранный режим:** Иммерсивный экран в макетах **Split** или **По центру** с вращающейся виниловой пластинкой (и опциональным плавным **заезжанием в конверт на паузе**), живыми визуализаторами, автоскрытием кнопок и плавной сменой обложек во всех режимах.

### ✨ Dynamic Island Live HUD
- При нажатии глобальных хоткеев (**Громкость +/-**, **Mute**, **Лайк / Снятие лайка**, **Shuffle**, **Repeat**) прямо внутри мини-плеера плавно выезжает иммерсивный HUD — без лишних окон и скачков размеров.
- Иммерсивные анимации добавления и удаления из избранного во всех трёх плеерах.

### 🎨 Полная свобода настроек и интеграция с RustyFiles
В **Usagi Studio** можно настроить буквально всё — от макетов, отступов и анимаций до визуализаторов и горячих клавиш — с экспортом и импортом конфигурации в 1 клик:
- **Темы оформления:** **Тёмная**, **Светлая** и **Чёрная OLED**.
- **Материалы фона:** **Mica**, **Mica Alt**, **Acrylic**, **Сплошной** и живое GPU-стекло **HyperGlass** (`rf-glass`).
- **Интеграция с RustyFiles:** Живая синхронизация темы, акцента, материала фона, шрифта и языка через `look.json`, плюс поддержка флагов `--theme`, `--lang` и `--uninstall`.
- **Мультимониторность и автоскрытие:** Выбор любого монитора (`Монитор 1/2/...`), привязка к краю экрана с точностью `±1 px` или свободное перетаскивание, умное автоскрытие в полноэкранных играх и приложениях.
- **Двуязычный интерфейс:** Полная поддержка **русского** и **английского** языков.

### 🔗 MediaBridge — Лайк, Shuffle, Repeat и Громкость
- **Браузер и PWA (локальное WebSocket-расширение):** Встроенное расширение (распаковывается в 1 клик из *Настройки → Система и Экран*) для **SoundCloud** (вкладки и Chrome PWA), **Яндекс Музыки (веб)** и **Spotify (веб)**.
- **Десктопные плееры (CDP):** Патчер ярлыков в 1 клик для **Яндекс Музыки** и **Spotify** — работает даже при свёрнутом окне.

### 🌊 Аудиовизуализатор в реальном времени и кнопка VPN
- **WASAPI Process Loopback:** Захватывает звук строго из активного плеера (игнорирует голоса в Discord, игры и системные уведомления).
- **Стили:** `SilkWaves`, `Wave`, `Bars`, `Mirrored`, `Вокруг обложки` (с настройкой вылета и обрезки) и `Внутри Fluent-карточки`, плюс частотные пресеты (`Beat Punch`, `Sub Bass`, `Vocal`, `Full Spectrum`).
- **Кнопка WireGuard / WireSock VPN:** Переключение VPN в 1 клик с поддержкой раздельного туннелирования рядом с медиаплеером.

---

## Установка

1. **Автономно:** Скачайте последний **`usagi-island.exe`** (или `.zip`) со страницы [GitHub Releases](https://github.com/usagi-dead/usagi-island/releases/latest) и запустите — установка не требуется.
2. **Через RustyFiles:** Установка в 1 клик из магазина дополнений **RustyFiles** *(скоро)* с автоматической синхронизацией стиля и обновлениями.
3. Откройте **Usagi Studio** через ПКМ по мини-плееру или иконку настроек в большом/полноэкранном плеере.
4. *(Опционально)* Для включения **Лайка, Shuffle и Repeat**:
   - **SoundCloud / Веб / Chrome PWA:** Настройки → *Система и Экран* → *Интеграция* → нажмите **«Расширение»** и загрузите распакованную папку в `chrome://extensions` (*Режим разработчика*).
   - **Яндекс Музыка / Spotify (десктоп):** Нажмите **«Ярлыки»** в той же карточке и перезапустите плеер.

---

## Горячие клавиши по умолчанию

| Действие | Сочетание клавиш |
| :--- | :--- |
| Пауза / Воспроизведение | `Ctrl + Alt + Space` |
| Следующий / Предыдущий трек | `Ctrl + Alt + Right` / `Left` |
| Полноэкранный плеер | `Ctrl + Alt + F` |
| Громкость + / − / Выкл | `Ctrl + Alt + Up` / `Down` / `M` |
| Лайк / Shuffle / Repeat | `Ctrl + Alt + L` / `S` / `R` |

Любое сочетание можно переназначить или отключить в **Настройках → Сочетания клавиш**.

---

## Сборка из исходников

Требуется **Windows 11** и установленный **Rust** (`cargo`):

```powershell
git clone https://github.com/usagi-dead/usagi-island.git
cd usagi-island
.\release.ps1
```

Готовый файл появится в `dist/usagi-island.exe`.

## Лицензия

[MIT](LICENSE)
