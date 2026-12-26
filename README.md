# volumey-rs (Volumey on Rust)

Lightweight native Rust port and alternative to **Volumey** - a fast Windows volume mixer, per-app volume control, audio device switcher, global hotkey manager, and OSD overlay built on pure Win32 API, WASAPI, IPolicyConfig, and GDI+ with zero external Rust crates.

- Single portable executable: `~632 KB` (`647,168` bytes, no installer)
- Memory footprint: `~5-12 MB` RAM, `0 ms` idle CPU (event-driven WASAPI callbacks)
- Dependencies: built-in Windows system DLLs only (no .NET, no WPF, no extra runtime)
- Config: portable `volumey_rs.ini` next to the `.exe` (auto-fallback to `%APPDATA%\VolumeyRS\`)

[Описание на русском](#описание-на-русском)

## Download

Get the latest single-file release (no installer required):

- Latest release page: https://github.com/Shabure/VolumeyRS/releases/latest
- Direct download (`v1.2.1`): https://github.com/Shabure/VolumeyRS/releases/download/v1.2.1/volumey-rs.exe

SHA-256 (`v1.2.1`): `a143b6785d0b014cb15c8be0138ea1b56ec28eac07d4596b04d331bfd22f7c35`

## Comparison: Original Volumey vs volumey-rs

| Feature | Original Volumey | volumey-rs |
| --- | --- | --- |
| Stack / runtime | C# / WPF / .NET | Pure Rust (Win32, WASAPI, GDI+) |
| Distribution | Installer / multi-file app | Single portable `.exe` (`~632 KB`) |
| RAM usage | Higher (.NET / WPF runtime) | `~5-12 MB` |
| External dependencies | .NET runtime / NuGet packages | Zero external crates, Windows DLLs only |
| Config storage | App settings | Portable `volumey_rs.ini` + `%APPDATA%` fallback |
| Startup | Autostart minimized | Autostart with `--minimized` (also supports `-minimized`) |

## Features

- **Per-app Windows volume mixer**: master volume and all active audio sessions including System Sounds, stable row order with activity dots (no jumping when apps start/stop playing), priority sorting for media players, live updates, and drag-to-resize edges/corners with persistent `window_width`/`window_height`.
- **Event-driven WASAPI backend**: native `IMMNotificationClient`, `IAudioEndpointVolumeCallback`, and `IAudioSessionNotification` callbacks with cached `IMMDeviceEnumerator`, GDI `FontCache`/`BackBuffer`/`Palette` caching, and `0 ms` idle background CPU (no 24/7 polling timer).
- **Real & custom device icons**: native Windows endpoint icons from `mmres.dll` (`PKEY_DeviceClass_IconPath` / FormFactor) shown in both the mixer and tray (with red mute badge overlay), plus per-device preset or custom `.ico` file picker in Settings.
- **Interactive dB Auto-Leveler (AGC)**: click "Leveler" / "Выровнять" (or use tray menu/hotkey) to open the inline strip showing live status ("Quieter (-4 dB)" / "Louder (+5 dB)" / "Waiting for audio..."), baseline `%`, one-click presets (Soft / Normal / Loud), and a combined live peak meter + draggable target threshold slider (`-24..-6 dB`, mouse wheel supported, labeled `Target: XX dB`). Restores baseline volume on disable/exit.
- **Audio device switcher**: click any output device or cycle through selected playback devices with a global hotkey and `^` / `v` reorder buttons in Settings.
- **Smart audio controls**: preserve channel balance, maximum volume limit, volume sync across apps/windows, mouse wheel scrolling on sliders.
- **Global hotkeys**: open mixer, cycle output devices, toggle Auto-Leveler, master `+`/`-`/`Mute`, foreground app `+`/`-`/`Mute`, plus per-app and per-device hotkeys (activate, mute, volume `+`/`-`, backward-compatible with legacy 4-field `device_hotkey_N`).
- **System tray integration**: clean tooltip (`Device Name: XX%`), toggleable device icon in tray, middle-click to mute, dark/light tray icons, auto-recovery after Explorer restart (`TaskbarCreated`), quick links to Windows Sound Settings (`ms-settings:sound`) and Sound Control Panel (`mmsys.cpl sounds`).
- **OSD & UI**: on-screen volume notifications (4 corners, margins, timeout, "Preview OSD" button), Auto/Light/Dark themes, RU/EN interface, Reset defaults button, hover/press visual feedback.
- **Multi-monitor aware**: automatically opens near the taskbar on the active cursor monitor across all 4 taskbar edges (bottom, top, left, right).
- **Single-instance & first-run UX**: first launch creates `volumey_rs.ini` and opens the mixer immediately; launching the `.exe` again wakes up the running instance.

## Build from Source

Requires Rust (edition 2021) on Windows:

```powershell
cargo test
cargo build --release
```

Output binary: `target\release\volumey-rs.exe`.

---

## Описание на русском

**volumey-rs** - легкий **Volumey на Rust**, нативный **микшер громкости Windows** и **переключатель аудиоустройств** без установщика, .NET и сторонних зависимостей. Позволяет регулировать **громкость каждого приложения**, переключать вывод звука по **горячим клавишам**, отображать OSD-уведомления и работать прямо из системного трея.

- Размер бинарника: около 632 KB (`647,168` байт, один файл `volumey-rs.exe`)
- Потребление RAM/CPU: около 5-12 MB RAM, `0 мс` фонового CPU (event-driven WASAPI)
- Зависимости: только встроенные системные DLL Windows (чистый Rust, без внешних крейтов)

### Установка (для переноса на другой ПК)

Установщик не требуется:

1. Скачайте один файл `volumey-rs.exe` со страницы релизов: https://github.com/Shabure/VolumeyRS/releases/latest
2. Скопируйте его в любую папку (например, `C:\Tools\VolumeyRS\`).
3. Запустите `volumey-rs.exe` двойным кликом. При первом запуске (если `volumey_rs.ini` еще не существует) сразу создается конфиг и открывается окно микшера; повторный запуск `.exe` активирует уже открытый экземпляр.
4. При необходимости откройте `ПКМ по иконке в трее -> Настройки -> Общие` и включите тумблер "Запускать с Windows" (в автозапуск добавляется флаг `--minimized`, также поддерживается `-minimized`).

Настройки сохраняются в `volumey_rs.ini` рядом с `.exe`. Если папка защищена от записи (например, `C:\Program Files`), конфиг и лог автоматически переносятся в `%APPDATA%\VolumeyRS\`.

### Возможности

- Микшер мастер-громкости и всех аудиосессий приложений, включая "Системные звуки": стабильный порядок строк без перескакивания при старте/остановке звука, точка активности рядом с играющим приложением, приоритет музыкальных плееров, изменение размера окна мышью с сохранением `window_width`/`window_height`.
- Event-driven WASAPI без фонового поллинга: нативные COM-коллбэки `IMMNotificationClient`, `IAudioEndpointVolumeCallback`, `IAudioSessionNotification`, кэш `IMMDeviceEnumerator` и GDI `FontCache`/`BackBuffer`/`Palette` (мгновенная реакция, 0 таймеров опроса в фоне).
- Реальные Windows-иконки устройств из `mmres.dll` (`PKEY_DeviceClass_IconPath` / FormFactor) в микшере и в трее (с красным бейджем mute), а также выбор пресета или своего `.ico` файла для каждого устройства в настройках.
- Интерактивное автовыравнивание громкости (AGC): кнопка "Выровнять" (плюс меню трея и хоткей) раскрывает встроенную панель со статусом простыми словами ("Тише (-4 дБ)", "Громче (+5 дБ)", "Ждет звук..."), базовой громкостью `%`, пресетами `Тихо` / `Норма` / `Громко` и совмещенным индикатором уровня с перетаскиваемым ползунком порога (`-24..-6 дБ`, колесико мыши, подпись `Порог: XX дБ`). Исходная громкость возвращается при выключении/выходе.
- Чистый тултип трея формата `Имя устройства: XX%` без лишних префиксов.
- Автопозиционирование микшера на мониторе курсора и у любого края панели задач (снизу, сверху, слева, справа).
- Быстрое переключение устройств вывода по клику и через глобальный цикл устройств с изменением порядка кнопками `^` / `v` в настройках.
- Сохранение баланса каналов, ограничение максимальной громкости, синхронизация громкости окон.
- Глобальные горячие клавиши: цикл устройств, открыть микшер, автовыравнивание (дБ), громкость `+`/`-`/`Mute`, активное окно `+`/`-`/`Mute`, отдельные хоткеи для приложений и устройств (активация, Mute, громкость `+`/`-`; совместимо с прежним 4-полевым форматом `device_hotkey_N`).
- В меню трея: "Параметры звука Windows" (`ms-settings:sound`) и "Звук (Панель управления)" (`mmsys.cpl sounds`).
- Средний клик по иконке трея для быстрого отключения звука, колесико мыши на слайдерах.
- OSD-уведомления (4 угла, отступы, длительность, кнопка "Показать пример OSD" / "Preview OSD"), темы Auto/Light/Dark, языки RU/EN, кнопка "Сбросить" ("Reset") для возврата к настройкам по умолчанию.
- Поддержка темных и светлых иконок трея, восстановление иконки после перезапуска Explorer (`TaskbarCreated`).
- Hover/press-подсветка всех элементов микшера и окна настроек.

### Сборка из исходников

```powershell
cargo test
cargo build --release
```

Готовый файл появится в `target\release\volumey-rs.exe`.
