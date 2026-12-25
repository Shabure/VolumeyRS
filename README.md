# volumey-rs (Volumey on Rust)

Lightweight native Rust port and alternative to **Volumey** - a fast Windows volume mixer, per-app volume control, audio device switcher, global hotkey manager, and OSD overlay built on pure Win32 API, WASAPI, IPolicyConfig, and GDI+ with zero external Rust crates.

- Single portable executable: `~542 KB` (`555,008` bytes, no installer)
- Memory footprint: `~5-12 MB` RAM
- Dependencies: built-in Windows system DLLs only (no .NET, no WPF, no extra runtime)
- Config: portable `volumey_rs.ini` next to the `.exe` (auto-fallback to `%APPDATA%\VolumeyRS\`)

[Описание на русском](#описание-на-русском)

## Download

Get the latest single-file release (no installer required):

- Latest release page: https://github.com/Shabure/VolumeyRS/releases/latest
- Direct download (`v1.0.1`): https://github.com/Shabure/VolumeyRS/releases/download/v1.0.1/volumey-rs.exe

SHA-256 (`v1.0.1`): `2089f16afe1ddae9e83bed900b3e4f4c39133e5c8febf639a819735bad544628`

## Comparison: Original Volumey vs volumey-rs

| Feature | Original Volumey | volumey-rs |
| --- | --- | --- |
| Stack / runtime | C# / WPF / .NET | Pure Rust (Win32, WASAPI, GDI+) |
| Distribution | Installer / multi-file app | Single portable `.exe` (`~542 KB`) |
| RAM usage | Higher (.NET / WPF runtime) | `~5-12 MB` |
| External dependencies | .NET runtime / NuGet packages | Zero external crates, Windows DLLs only |
| Config storage | App settings | Portable `volumey_rs.ini` + `%APPDATA%` fallback |
| Startup | Autostart minimized | Autostart with `--minimized` (also supports `-minimized`) |

## Features

- **Per-app Windows volume mixer**: master volume and all active audio sessions including System Sounds, with priority sorting for media players and live refresh while open.
- **Audio device switcher**: click any output device or cycle through selected playback devices with a global hotkey and `^` / `v` reorder buttons in Settings.
- **Smart audio controls**: preserve channel balance, maximum volume limit, volume sync across apps/windows, mouse wheel scrolling on sliders.
- **Global hotkeys**: open mixer, cycle output devices, master `+`/`-`/`Mute`, foreground app `+`/`-`/`Mute`, plus per-app and per-device hotkeys (activate, mute, volume `+`/`-`, backward-compatible with legacy 4-field `device_hotkey_N`).
- **System tray integration**: middle-click to mute, dark/light tray icons, auto-recovery after Explorer restart (`TaskbarCreated`), quick links to Windows Sound Settings (`ms-settings:sound`) and Sound Control Panel (`mmsys.cpl sounds`).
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

- Размер бинарника: около 542 KB (один файл `volumey-rs.exe`)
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

- Микшер мастер-громкости и всех аудиосессий приложений, включая "Системные звуки", приоритет музыкальных плееров и живое обновление открытого окна.
- Автопозиционирование микшера на мониторе курсора и у любого края панели задач (снизу, сверху, слева, справа).
- Быстрое переключение устройств вывода по клику и через глобальный цикл устройств с изменением порядка кнопками `^` / `v` в настройках.
- Сохранение баланса каналов, ограничение максимальной громкости, синхронизация громкости окон.
- Глобальные горячие клавиши: цикл устройств, открыть микшер, громкость `+`/`-`/`Mute`, активное окно `+`/`-`/`Mute`, отдельные хоткеи для приложений и устройств (активация, Mute, громкость `+`/`-`; совместимо с прежним 4-полевым форматом `device_hotkey_N`).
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
