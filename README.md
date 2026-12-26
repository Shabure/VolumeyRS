# volumey-rs (Volumey on Rust)

Lightweight native Rust port and alternative to **Volumey** - a fast Windows volume mixer, per-app volume control, audio device switcher, global hotkey manager, and OSD overlay built on pure Win32 API, WASAPI, IPolicyConfig, and GDI+ with zero external Rust crates.

- Single portable executable: `~604 KB` (`617,984` bytes, no installer)
- Memory footprint: `~5-12 MB` RAM
- Dependencies: built-in Windows system DLLs only (no .NET, no WPF, no extra runtime)
- Config: portable `volumey_rs.ini` next to the `.exe` (auto-fallback to `%APPDATA%\VolumeyRS\`)

[Описание на русском](#описание-на-русском)

## Download

Get the latest single-file release (no installer required):

- Latest release page: https://github.com/Shabure/VolumeyRS/releases/latest
- Direct download (`v1.1.0`): https://github.com/Shabure/VolumeyRS/releases/download/v1.1.0/volumey-rs.exe

SHA-256 (`v1.1.0`): `dceae65169332d7108555e11c2a815b09d3e28386c9025cab62a7fcdd1675244`

## Comparison: Original Volumey vs volumey-rs

| Feature | Original Volumey | volumey-rs |
| --- | --- | --- |
| Stack / runtime | C# / WPF / .NET | Pure Rust (Win32, WASAPI, GDI+) |
| Distribution | Installer / multi-file app | Single portable `.exe` (`~604 KB`) |
| RAM usage | Higher (.NET / WPF runtime) | `~5-12 MB` |
| External dependencies | .NET runtime / NuGet packages | Zero external crates, Windows DLLs only |
| Config storage | App settings | Portable `volumey_rs.ini` + `%APPDATA%` fallback |
| Startup | Autostart minimized | Autostart with `--minimized` (also supports `-minimized`) |

## Features

- **Per-app Windows volume mixer**: master volume and all active audio sessions including System Sounds, with priority sorting for media players, live refresh while open, and drag-to-resize edges/corners with persistent `window_width`/`window_height`.
- **Real & custom device icons**: native Windows endpoint icons from `mmres.dll` (`PKEY_DeviceClass_IconPath` / FormFactor) shown in both the mixer and tray (with red mute badge overlay), plus per-device preset or custom `.ico` file picker in Settings.
- **Optional dB Auto-Leveler (AGC)**: toggleable 40 ms pre-volume WASAPI peak normalizer (`IAudioMeterInformation::GetPeakValue` + `SetMasterVolumeLevel`) that levels loud/quiet clips (such as TikTok, Shorts, or YouTube) around your baseline volume and restores it on disable/exit. Configurable target dB, max boost, max cut, and hotkey.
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

- Размер бинарника: около 604 KB (`617,984` байт, один файл `volumey-rs.exe`)
- Потребление RAM: около 5-12 MB
- Зависимости: только встроенные системные DLL Windows (чистый Rust, без внешних крейтов)

### Установка (для переноса на другой ПК)

Установщик не требуется:

1. Скачайте один файл `volumey-rs.exe` со страницы релизов: https://github.com/Shabure/VolumeyRS/releases/latest
2. Скопируйте его в любую папку (например, `C:\Tools\VolumeyRS\`).
3. Запустите `volumey-rs.exe` двойным кликом. При первом запуске (если `volumey_rs.ini` еще не существует) сразу создается конфиг и открывается окно микшера; повторный запуск `.exe` активирует уже открытый экземпляр.
4. При необходимости откройте `ПКМ по иконке в трее -> Настройки -> Общие` и включите тумблер "Запускать с Windows" (в автозапуск добавляется флаг `--minimized`, также поддерживается `-minimized`).

Настройки сохраняются в `volumey_rs.ini` рядом с `.exe`. Если папка защищена от записи (например, `C:\Program Files`), конфиг и лог автоматически переносятся в `%APPDATA%\VolumeyRS\`.

### Возможности

- Микшер мастер-громкости и всех аудиосессий приложений, включая "Системные звуки", приоритет музыкальных плееров, живое обновление и изменение размера окна мышью за края/углы с сохранением `window_width`/`window_height`.
- Реальные Windows-иконки устройств из `mmres.dll` (`PKEY_DeviceClass_IconPath` / FormFactor) в микшере и в трее (с красным бейджем mute), а также выбор пресета или своего `.ico` файла для каждого устройства в настройках.
- Опциональное автовыравнивание громкости по дБ (AGC): включается кнопкой "Авто dB", из меню трея или хоткеем; использует 40 мс pre-volume замер WASAPI (`GetPeakValue`) для выравнивания громких/тихих роликов (TikTok, Shorts, YouTube) вокруг вашей базовой громкости с возвратом исходного уровня при выключении/выходе.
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
