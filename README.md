# volumey-rs (Volumey on Rust)

Lightweight native Rust port and alternative to **Volumey** - a fast Windows volume mixer, per-app volume control, audio device switcher, global hotkey manager, and OSD overlay built on pure Win32 API, WASAPI, IPolicyConfig, and GDI+ with zero external Rust crates.

- Single portable executable: `~767 KB` (`785,408` bytes, no installer)
- Memory footprint: `~2-10 MB` RAM (`~2 MB` private commit, `~10 MB` working set, `5` threads), `0 ms` idle CPU (event-driven WASAPI callbacks)
- Dependencies: built-in Windows system DLLs only (no .NET, no WPF, no extra runtime)
- Config: portable `volumey_rs.ini` next to the `.exe` (auto-fallback to `%APPDATA%\VolumeyRS\`)

[Описание на русском](#описание-на-русском)

## Download

Get the latest single-file release (no installer required):

- Latest release page: https://github.com/Shabure/VolumeyRS/releases/latest
- Direct download (`v1.3.6`): https://github.com/Shabure/VolumeyRS/releases/download/v1.3.6/volumey-rs.exe

SHA-256 (`v1.3.6`): `cd9294c53594baec8d1fa6c71d230f23fede76677fb0c85e6c48f023ce02fb69`

## Comparison: Original Volumey vs volumey-rs

| Feature | Original Volumey | volumey-rs |
| --- | --- | --- |
| Stack / runtime | C# / WPF / .NET | Pure Rust (Win32, WASAPI, GDI+) |
| Distribution | Installer / multi-file app | Single portable `.exe` (`~767 KB`) |
| RAM usage | Higher (.NET / WPF runtime) | `~2-10 MB` (`~2 MB` private, `5` threads) |
| External dependencies | .NET runtime / NuGet packages | Zero external crates, Windows DLLs only |
| Config storage | App settings | Portable `volumey_rs.ini` + `%APPDATA%` fallback |
| Startup | Autostart minimized | Autostart with `--minimized` (also supports `-minimized`) |

## Features

- **Per-app Windows volume mixer**: master volume and all active audio sessions including System Sounds, stable row order with activity dots (no jumping when apps start/stop playing), priority sorting for media players, live updates, authoritative multi-session selection (active handle first, then max volume), and drag-to-resize edges/corners with persistent `window_width`/`window_height` and automatic minimum-height protection.
- **Event-driven WASAPI backend**: native `IMMNotificationClient`, `IAudioEndpointVolumeCallback`, and `IAudioSessionNotification` callbacks with cached `IMMDeviceEnumerator` (service-error-only retry), GDI `FontCache`/`BackBuffer`/`Palette` caching, and `0 ms` idle background CPU (no 24/7 polling timer).
- **Per-session K-weighted LUFS Loopback Auto-Leveler (`v1.3.0`)**: click "Leveler" / "Выровнять" (or use tray menu/hotkey) to open the inline dynamics strip powered by real-time ITU-R BS.1770 K-weighting over WASAPI loopback. Downward ducking acts strictly on per-app `ISimpleAudioVolume` handles (keeping the system Master volume untouched by default); opt-in Master boost is activated only when `Max boost > 0 dB` (`agc_schema=2` safely migrates legacy configs). Shows live status ("Ducking (-6 dB) (LUFS)" / "Waiting for audio..."), live orange attenuation bar on active apps, one-click speed presets (Fast / Mid / Smooth), draggable target slider with `-36/-24/-12 dB` ticks and zero dead zones, plus exposed Attack, Release, Gate, Hold, Return, Max boost, and Max cut (physical `-40 dB` cap matching `MIN_ATTEN_FACTOR=0.01`).
- **Windows Loudness Equalization detector**: read-only `FxProperties` registry detection highlights active native Windows audio enhancements directly in the Leveler strip and links straight to the Playback tab (`mmsys.cpl,,0`).
- **Click-to-type, drag-to-scrub, mouse wheel & reset-to-default (`v1.3.1` / `v1.3.6`)**: on any numeric readout in the popup (Master %, session %, Target dB, Attack/Release ms, Boost dB) and on all 15 Settings steppers, click (`< 4 px`) to type custom values directly without artificial dead zones, hold and drag horizontally (`<->` cursor, `Shift` fine `0.25x`, `Ctrl` fast `4x`, adaptive ms scaling) to scrub smoothly, or scroll the mouse wheel over a chip to adjust values (`Shift`/`Ctrl` supported). Clearing an input field to empty and confirming (or right-clicking numeric chips, steppers, `-`/`+` buttons, Leveler presets/slider, toggles, enums, hotkeys, text fields, device icons, linked mics, or app session volume) resets that item straight back to its default value (Master volume is intentionally left unchanged on right-click/empty clear to avoid sudden `100%` jumps).
- **Real & custom device icons**: native Windows endpoint icons from `mmres.dll` (`PKEY_DeviceClass_IconPath` / FormFactor) shown in both the mixer and tray (with red mute badge overlay), plus per-device preset or custom `.ico` file picker in Settings.
- **Audio device switcher**: click any output device or cycle through selected playback devices (case-insensitive ID matching, strict ID lookup without substring hijacking) with a global hotkey and `^` / `v` reorder buttons in Settings.
- **Per-device microphone auto-linking (`v1.3.3`)**: link a default microphone to any output device under Settings -> Devices & Limits ("Device profiles"), independent of the cycle list (with automatic migration of legacy 4-field `cycle_device_N` entries). Switches Console + Communications capture roles across all paths (mixer popup, tray menu, cycle/device hotkeys, CLI `--cycle-device`/`--set-device`, plus optional auto-sync on external Windows/Bluetooth output changes), skips redundant COM switches, handles offline mics cleanly with OSD feedback, refreshes connected mics live when opening the picker, and adds `--list-mics` CLI output.
- **Footprint, performance & STA reentrancy hardening (`v1.3.4` / hotfix `v1.3.5`)**: `panic = "abort"` release profile, `oxipng`-optimized tray/app `.ico` assets, GDI+ initialized with `suppress_external_codecs=1` (`suppress_background_thread=0` fixed in `v1.3.5` to prevent `InvalidParameter` black-background rendering) plus `ExtTextOutW(ETO_OPAQUE)` fallback and pixel-level DIB unit test, cached brushes/pens/paths and idle `BackBuffer` cleanup, pure-Rust mute badge compositing, event-driven `LoopbackMeter`, zero `static mut` globals (replaced with `thread_local! RefCell` + non-panicking `try_borrow_mut()` STA reentrancy shields and deferred Win32 queues), safe `SessionLeveler` COM-error fallback (`resolve_refresh_session_base`), `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`, `MAX_INI_BYTES = 2 MB`, and `DT_NOPREFIX` / `&` escaping in UI and menus.
- **Smart audio controls**: preserve channel balance, maximum volume limit (overshoot-guarded during AGC boost calibration), volume sync across apps/windows, mouse wheel scrolling on sliders.
- **Global hotkeys**: open mixer, cycle output devices, toggle Auto-Leveler, master `+`/`-`/`Mute`, foreground app `+`/`-`/`Mute`, plus per-app and per-device hotkeys (activate, mute, volume `+`/`-`, backward-compatible with legacy 4-field `device_hotkey_N`).
- **System tray integration**: clean tooltip (`Device Name: XX%`, localized empty-state when no devices), toggleable device icon in tray, middle-click and menu Mute consistently targeting the default playback device, dark/light tray icons, auto-recovery after Explorer restart (`TaskbarCreated`), quick links to Windows Sound Settings (`ms-settings:sound`) and Sound Control Panel (`mmsys.cpl,,0`).
- **OSD & UI**: on-screen volume notifications (4 corners, margins, timeout, "Preview OSD" button), **Apply** button in Settings (`v1.3.2`, PR #1) that saves and applies changes without closing the window with brief `"Applied"` visual feedback and live hotkey conflict banner refresh, Auto/Light/Dark themes with WCAG-verified contrast even on bright Windows accents, RU/EN interface, Reset defaults button, horizontal scrolling text inputs up to 260 chars, Per-Monitor DPI scaling, hover/press visual feedback.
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

**volumey-rs** - легкий **Volumey на Rust**, нативный **микшер громкости Windows** и **переключатель аудиоустройств** без установщика, .NET и сторонних зависимостей. Позволяет регулировать **громкость каждого приложения**, выравнивать громкость по **LUFS через WASAPI loopback**, переключать вывод звука по **горячим клавишам**, отображать OSD-уведомления и работать прямо из системного трея.

- Размер бинарника: около 767 KB (`785,408` байт, один файл `volumey-rs.exe`)
- Потребление RAM/CPU: около 2-10 MB RAM (`~2 MB` private commit, `~10 MB` working set, `5` потоков), `0 мс` фонового CPU (event-driven WASAPI)
- Зависимости: только встроенные системные DLL Windows (чистый Rust, без внешних крейтов)

### Установка (для переноса на другой ПК)

Установщик не требуется:

1. Скачайте один файл `volumey-rs.exe` со страницы релизов: https://github.com/Shabure/VolumeyRS/releases/latest
2. Скопируйте его в любую папку (например, `C:\Tools\VolumeyRS\`).
3. Запустите `volumey-rs.exe` двойным кликом. При первом запуске (если `volumey_rs.ini` еще не существует) сразу создается конфиг и открывается окно микшера; повторный запуск `.exe` активирует уже открытый экземпляр.
4. При необходимости откройте `ПКМ по иконке в трее -> Настройки -> Общие` и включите тумблер "Запускать с Windows" (в автозапуск добавляется флаг `--minimized`, также поддерживается `-minimized`).

Настройки сохраняются в `volumey_rs.ini` рядом с `.exe`. Если папка защищена от записи (например, `C:\Program Files`), конфиг и лог автоматически переносятся в `%APPDATA%\VolumeyRS\`.

### Возможности

- Микшер мастер-громкости и всех аудиосессий приложений, включая "Системные звуки": стабильный порядок строк без перескакивания при старте/остановке звука, точка активности рядом с играющим приложением, приоритет музыкальных плееров, единый выбор активной саб-сессии для громкости и Mute, изменение размера окна мышью с сохранением `window_width`/`window_height` и защитой от обрезания содержимого.
- Event-driven WASAPI без фонового поллинга: нативные COM-коллбэки `IMMNotificationClient`, `IAudioEndpointVolumeCallback`, `IAudioSessionNotification`, кэш `IMMDeviceEnumerator` (пересоздание только при сбое аудиосервиса/RPC) и GDI `FontCache`/`BackBuffer`/`Palette` (мгновенная реакция, 0 таймеров опроса в фоне).
- Посессионное выравнивание громкости по LUFS через WASAPI loopback (`v1.3.0`): кнопка "Выровнять" (плюс меню трея и хоткей) раскрывает панель динамики с фильтром взвешивания ITU-R BS.1770. По умолчанию ослабление применяется строго к сессиям приложений через `ISimpleAudioVolume`, не дергая системный ползунок Master; усиление Master включается только явно при `Буст > 0 дБ` (`agc_schema=2` безопасно мигрирует старые конфиги). Доступны пресеты скорости (`Быстро` / `Средне` / `Плавно`), ползунок цели с метками `-36/-24/-12 дБ`, настройка атаки, релиза, порога тишины (Gate), удержания паузы (Hold), плавного возврата (Return), макс. усиления и макс. ослабления (физический потолок `-40 дБ`, соответствующий `MIN_ATTEN_FACTOR=0.01`).
- Автодетектор Windows Loudness Equalization: read-only проверка `FxProperties` предупреждает о конфликтующем системном эффекте и открывает сразу вкладку "Воспроизведение" (`mmsys.cpl,,0`).
- Прямой ввод, drag-to-scrub, колесико мыши и сброс на по умолчанию (`v1.3.1` / `v1.3.6`): на любом числовом чипе в попапе (%, цель дБ, атака/релиз мс, буст дБ) и на всех 15 степперах в настройках короткий клик (`< 4 px`) открывает ручной ввод без искусственных ограничений, удержание и перетаскивание влево/вправо (курсор `<->`, `Shift` - точно `0.25x`, `Ctrl` - быстро `4x`, адаптивный шаг по мс) плавно меняет значение, а колесико мыши над чипом крутит его (с учетом `Shift`/`Ctrl`). Очистка поля до пустого значения или ПКМ по чипу, степперу (включая кнопки `-`/`+`), слайдеру/пресетам выравнивания, тумблеру, переключателю режима, хоткею, текстовому полю, иконке/микрофону устройства или громкости сессии сбрасывает параметр на значение по умолчанию (общая громкость Master намеренно не сбрасывается на `100%` ради безопасности слуха).
- Реальные Windows-иконки устройств из `mmres.dll` (`PKEY_DeviceClass_IconPath` / FormFactor) в микшере и в трее (с красным бейджем mute), а также выбор пресета или своего `.ico` файла для каждого устройства в настройках.
- Чистый тултип трея формата `Имя устройства: XX%` (и локализованный статус при отсутствии устройств).
- Автопозиционирование микшера на мониторе курсора и у любого края панели задач (снизу, сверху, слева, справа), корректный Per-Monitor DPI.
- Быстрое переключение устройств вывода по клику и через глобальный цикл устройств (регистронезависимый поиск строго по ID при непустом ID) с изменением порядка кнопками `^` / `v` в настройках.
- Автопривязка микрофона к устройству вывода (`v1.3.3`): настраивается для каждого устройства вывода в секции "Профили устройств (иконка и микрофон)" независимо от списка цикла (с автомиграцией 4-польных записей `cycle_device_N`). Переключает роли Console и Communications на всех путях (попап микшера, меню трея, цикл и персональные хоткеи, CLI `--cycle-device`/`--set-device`, а также при внешней смене вывода в Windows/BT с отдельным тумблером), пропускает лишние COM-вызовы, мягко обрабатывает отключенные микрофоны с OSD-индикацией, обновляет список микрофонов на лету при открытии меню и добавляет флаг `--list-mics`.
- Оптимизация ресурсов и защита от STA-реэнтерабельности (`v1.3.4` / хотфикс `v1.3.5`): `panic = "abort"`, сжатие 11 `.ico` через `oxipng`, GDI+ с `suppress_external_codecs=1` (`suppress_background_thread=0` исправлено в `v1.3.5`, устраняет черный фон и наложение текста вкладок из-за ошибки `InvalidParameter`) плюс fallback через `ExtTextOutW(ETO_OPAQUE)` и пиксельный DIB-тест, кэширование кистей/перьев/путей и освобождение `BackBuffer` в простое, pure-Rust наложение бейджа mute, event-driven `LoopbackMeter`, полный отказ от `static mut` (`thread_local! RefCell` + непаникующие щиты `try_borrow_mut()` и отложенные Win32-сообщения), безопасная обработка ошибок COM в `SessionLeveler` (без скачка к 100%), `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`, лимит `MAX_INI_BYTES = 2 МБ`, `DT_NOPREFIX` и экранирование `&` в меню.
- Сохранение баланса каналов, ограничение максимальной громкости (с защитой от кратковременного выброса при калибровке AGC boost), синхронизация громкости окон.
- Глобальные горячие клавиши: цикл устройств, открыть микшер, автовыравнивание (дБ), громкость `+`/`-`/`Mute`, активное окно `+`/`-`/`Mute`, отдельные хоткеи для приложений и устройств (активация, Mute, громкость `+`/`-`; совместимо с прежним 4-полевым форматом `device_hotkey_N`).
- В меню трея: "Параметры звука Windows" (`ms-settings:sound`) и "Звук (Панель управления)" (`mmsys.cpl,,0`). Средний клик по иконке трея и пункт Mute всегда управляют устройством по умолчанию.
- OSD-уведомления (4 угла, отступы, длительность, кнопка "Показать пример OSD" / "Preview OSD"), кнопка **"Применить"** в Настройках (`v1.3.2`, PR #1) для сохранения и применения без закрытия окна с кратким откликом `"Применено"` и живым обновлением баннера конфликтов хоткеев, темы Auto/Light/Dark с проверенным контрастом WCAG даже при ярких акцентах Windows, языки RU/EN, горизонтальная прокрутка текстовых полей до 260 символов, кнопка "Сбросить" ("Reset"), восстановление иконки трея после перезапуска Explorer (`TaskbarCreated`).

### Сборка из исходников

```powershell
cargo test
cargo build --release
```

Готовый файл появится в `target\release\volumey-rs.exe`.
