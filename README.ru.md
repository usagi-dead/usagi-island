<div align="center">
  <img src="assets/usagi-island-256.png" alt="Иконка Usagi Island" width="88" height="88" />
  <h1>Usagi Island</h1>
  <p>Лёгкий Dynamic Island медиаплеер, аудиовизуализатор и виджет WireGuard VPN для Windows 11.</p>
  <p>
    <a href="https://github.com/usagi-dead/usagi-island/releases/latest"><img src="https://img.shields.io/github/v/release/usagi-dead/usagi-island?style=flat-square&color=ef4444" alt="Последний релиз" /></a>
    <img src="https://img.shields.io/badge/OS-Windows%2011-0078D6?style=flat-square&logo=windows11&logoColor=white" alt="Windows 11" />
    <img src="https://img.shields.io/badge/Built%20with-Rust-dea584?style=flat-square&logo=rust&logoColor=black" alt="Написано на Rust" />
    <a href="LICENSE"><img src="https://img.shields.io/github/license/usagi-dead/usagi-island?style=flat-square&color=22c55e" alt="Лицензия MIT" /></a>
  </p>
  <p><a href="README.md">English</a> &nbsp;|&nbsp; <b>Русский</b></p>
</div>

---

Usagi Island написан на Rust с использованием Direct3D 11, Direct2D и DirectComposition. Это один автономный `.exe` без Electron и WebView: в покое занимает около 0.1% CPU и рисует анимации с частотой до 120 FPS.

<p align="center">
  <img src="assets/preview.webp" alt="Демонстрация Usagi Island" width="100%" />
</p>

<p align="center">
  <img src="assets/preview-mini.webp" alt="Управление мини-плеером с клавиатуры" />
  <br />
  <sub>Управление воспроизведением, громкостью, лайками и VPN через горячие клавиши</sub>
</p>

---

## Скриншоты

<table>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/popup-visualizer.webp" alt="Большой плеер с визуализатором" width="300" /><br />
      <sub>Большой плеер с визуализатором, мини-плеер и кнопка VPN</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/popup-volume.webp" alt="Большой плеер со слайдером громкости" width="300" /><br />
      <sub>Большой плеер с вертикальным слайдером громкости</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/fullscreen-split.webp" alt="Полноэкранный режим — Split" width="100%" /><br />
      <sub>Полноэкранный режим (макет Split с винилом и SilkWaves)</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/fullscreen-center.webp" alt="Полноэкранный режим — по центру" width="100%" /><br />
      <sub>Полноэкранный режим (макет по центру)</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="assets/screenshots/studio-hyperglass.webp" alt="Настройки Usagi Studio с HyperGlass" width="100%" /><br />
      <sub>Окно настроек с фоном HyperGlass</sub>
    </td>
    <td align="center" width="50%">
      <img src="assets/screenshots/studio-mica.webp" alt="Настройки Usagi Studio с Mica Alt" width="100%" /><br />
      <sub>Окно настроек с фоном Mica Alt</sub>
    </td>
  </tr>
</table>

---

## Возможности

### Режимы плеера
- **Мини-плеер:** располагается на панели задач или в любом месте экрана. Показывает вращающуюся обложку, бегущую строку, фоновый прогресс трека, громкость колёсиком мыши, кнопки при наведении и опциональную постоянную кнопку лайка.
- **Большой плеер (Popup):** открывается по клику. Включает Fluent-карточку (можно отключить), полный ряд кнопок (Лайк, Shuffle, Пред., Play/Pause, След., Repeat, Громкость), вертикальный слайдер громкости и переключение между несколькими источниками звука.
- **Полноэкранный режим:** два макета (Split и по центру), вращающаяся виниловая пластинка (может заезжать обратно в конверт на паузе), аудиовизуализаторы, автоскрытие кнопок и плавная смена обложек.

### Уведомления внутри мини-плеера
При нажатии горячих клавиш (громкость, mute, лайк/снятие лайка, shuffle, repeat) анимация и статус появляются прямо внутри мини-плеера, без отдельных всплывающих окон и прыжков интерфейса.

### Настройки и интеграция с RustyFiles
В **Usagi Studio** можно гибко настроить внешний вид и поведение (макеты, размеры, отступы, анимации, визуализаторы, хоткеи), а также экспортировать и импортировать конфиг в JSON:
- **Темы:** тёмная, светлая и чёрная OLED.
- **Материалы фона:** Mica, Mica Alt, Acrylic, сплошной и GPU HyperGlass (`rf-glass`).
- **Интеграция с RustyFiles:** автоматическая синхронизация темы, акцента, материала, шрифта и языка через `look.json`, плюс аргументы `--theme`, `--lang` и `--uninstall`.
- **Несколько мониторов:** выбор любого монитора, привязка к краям с шагом 1 px (или свободное перетаскивание) и автоскрытие в полноэкранных играх и приложениях.
- **Языки:** русский и английский интерфейс.

### MediaBridge (Лайк, Shuffle, Repeat, Громкость)
- **Браузер и PWA:** встроенное локальное WebSocket-расширение (распаковывается в один клик из **Настройки > Система и Экран**) для SoundCloud (вкладки и Chrome PWA), Яндекс Музыки и Spotify в браузере.
- **Десктопные плееры:** патчер ярлыков в один клик для приложений Яндекс Музыка и Spotify, чтобы управление работало даже при свёрнутом окне.

### Аудиовизуализатор и кнопка VPN
- **WASAPI Process Loopback:** захватывает звук только из активного плеера и не реагирует на Discord, игры и системные звуки.
- **Стили визуализатора:** SilkWaves, Wave, Bars, Mirrored, вокруг обложки (с настройкой вылета и обрезки) и внутри Fluent-карточки, с частотными пресетами (Beat Punch, Sub Bass, Vocal, Full Spectrum).
- **Кнопка WireGuard / WireSock VPN:** переключение VPN в один клик с поддержкой раздельного туннелирования рядом с мини-плеером.

---

## Установка

1. **Автономно:** скачайте последний `usagi-island.exe` (или `.zip`) со страницы [GitHub Releases](https://github.com/usagi-dead/usagi-island/releases/latest) и запустите. Установка не требуется.
2. **Через RustyFiles:** скоро будет доступно в магазине дополнений RustyFiles с автоматической синхронизацией стиля и обновлениями.
3. Откройте **Usagi Studio** через ПКМ по мини-плееру или иконку настроек в большом/полноэкранном плеере.
4. *(Опционально)* Чтобы включить Лайк, Shuffle и Repeat:
   - **SoundCloud / Веб / Chrome PWA:** откройте **Настройки > Система и Экран > Интеграция**, нажмите **Расширение** и загрузите распакованную папку в `chrome://extensions` (с включённым режимом разработчика).
   - **Яндекс Музыка / Spotify (десктоп):** нажмите **Ярлыки** в том же разделе и перезапустите плеер.

---

## Горячие клавиши по умолчанию

| Действие | Сочетание клавиш |
| :--- | :--- |
| Пауза / Воспроизведение | `Ctrl + Alt + Space` |
| Следующий / Предыдущий трек | `Ctrl + Alt + Right` / `Left` |
| Полноэкранный режим | `Ctrl + Alt + F` |
| Громкость + / − / Выкл | `Ctrl + Alt + Up` / `Down` / `M` |
| Лайк / Shuffle / Repeat | `Ctrl + Alt + L` / `S` / `R` |

Любое сочетание можно поменять или отключить в **Настройках > Сочетания клавиш**.

---

## Сборка из исходников

Нужна Windows 11 и установленный Rust (`cargo`):

```powershell
git clone https://github.com/usagi-dead/usagi-island.git
cd usagi-island
.\release.ps1
```

Собранный файл появится в `dist/usagi-island.exe`.

## Лицензия

[MIT](LICENSE)
