<p align="center">
  <img src="zor.svg" width="84" height="84" alt="ZOR logo" />
</p>

<h1 align="center">ZOR</h1>

<p align="center">
  <b>Fast, lightweight offline voice-to-text for Windows built in Rust and powered by Telegram TinyASR.</b>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11-7C3AED?style=flat-square" alt="Windows" />
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange?style=flat-square" alt="Rust" />
  <img src="https://img.shields.io/badge/model-TinyASR%20(~38%20MB)-6D28D9?style=flat-square" alt="TinyASR" />
  <img src="https://img.shields.io/badge/offline-100%25%20local-10B981?style=flat-square" alt="Offline" />
</p>

---

Press a hotkey anywhere, speak in English or Russian, and ZOR types your words directly where your cursor is. No cloud, no telemetry, ~1.8 MB executable.

<p align="center">
  <img src="assets/overlay-preview.png" width="460" alt="ZOR floating overlay preview" />
</p>

## Features

- **100% offline & fast**: Powered by Telegram's TinyASR (~38 MB model) with automatic RU/EN language detection or manual lock.
- **Toggle or Push-to-Talk**: Tap once or hold your hotkey to speak. Supports any keyboard key, mouse button (`Mouse 4`, `Mouse 5`, `Mouse Middle`), media keys, and a secondary hotkey.
- **Interactive overlay**: Appears on your active monitor, draggable and resizable, with Card and Compact styles. Click the text to pause and edit inline (`Ctrl+A`, `Ctrl+Backspace`, `Ctrl+Delete`, `Ctrl+Enter`).
- **Fast text insertion**: Instant `Ctrl+V` paste by default (hidden from Windows Clipboard History `Win+V` and restores text clipboard), plus optional Direct Unicode typing that never touches the clipboard.
- **Smart punctuation**: Automatic by model, spoken commands (see below), or off.
- **Voice send & window bindings**: Say a custom trigger word (e.g. `Send`, `Отправить`) to insert immediately, or bind dedicated hotkeys to send text straight to specific windows and return focus.
- **Local history**: Searchable history with configurable limit (`50 / 100 / 250 / 500 / ∞`), starring to protect important entries, and one-click copy.
- **Personalization**: System, Dark, and Light themes, Windows accent sync, custom overlay background, opacity, border style, font size, corner radius, dot/wave voice indicator, and full EN/RU interface.
- **Autostart & auto-updates**: Optional Start with Windows toggle and built-in GitHub Releases updater that updates `zor.exe` in one click.

## Voice Punctuation Commands

When **Punctuation** is set to **Voice**:

| Symbol | English | Russian |
| :---: | :--- | :--- |
| `.` | `dot`, `period` | `точка` |
| `,` | `comma` | `запятая` |
| `?` | `question mark` | `знак вопроса`, `вопросительный знак` |
| `!` | `exclamation mark` | `знак восклицания`, `восклицательный знак` |
| `:` | `colon` | `двоеточие` |
| `;` | `semicolon` | `точка с запятой` |
| `↵` | `new line`, `paragraph` | `новая строка`, `абзац` |

## Default Shortcuts

- **`Ctrl + Space`**: Start / stop dictation (customizable).
- **`Esc`**: Cancel and hide overlay.
- **`Ctrl + C`**: Copy text from overlay.
- **`Ctrl + Enter`**: Insert while editing.
- **Left-click tray icon**: Open Settings.
- **Right-click overlay**: Open Overlay settings.

## Download & Run

Download the latest portable archive from [Releases](https://github.com/GEZEDOR/zor/releases), extract the `ZOR` folder, and run `zor.exe` (TinyASR models are already included).

## Build from Source

1. Install [Rust 1.85+](https://rustup.rs/) on Windows 10/11 (x64).
2. Download the TinyASR model files from [TelegramMessenger/TinyASR](https://github.com/TelegramMessenger/TinyASR) into a `models/` folder next to `zor.exe`:

```text
models/
├── en-ru-uk.tzf      # Speech recognition model (~38 MB)
├── silero_vad.onnx   # Voice Activity Detection (~2.2 MB)
└── tinylid.bin       # Optional: automatic RU/EN detection (~4.4 MB)
```

3. Build and run:

```powershell
cargo build --release
Copy-Item target\release\zor.exe zor.exe
.\zor.exe
```

## License

MIT

---

<p align="center">
  <img src="zor.svg" width="84" height="84" alt="ZOR logo" />
</p>

<h1 align="center">ZOR</h1>

<p align="center">
  <b>Быстрый и лёгкий офлайн голосовой ввод для Windows на Rust и Telegram TinyASR.</b>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/%D0%BF%D0%BB%D0%B0%D1%82%D1%84%D0%BE%D1%80%D0%BC%D0%B0-Windows%2010%2F11-7C3AED?style=flat-square" alt="Windows" />
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange?style=flat-square" alt="Rust" />
  <img src="https://img.shields.io/badge/%D0%BC%D0%BE%D0%B4%D0%B5%D0%BB%D1%8C-TinyASR%20(~38%20%D0%9C%D0%91)-6D28D9?style=flat-square" alt="TinyASR" />
  <img src="https://img.shields.io/badge/%D0%BE%D1%84%D0%BB%D0%B0%D0%B9%D0%BD-100%25%20%D0%BB%D0%BE%D0%BA%D0%B0%D0%BB%D1%8C%D0%BD%D0%BE-10B981?style=flat-square" alt="Офлайн" />
</p>

---

Нажми горячую клавишу в любом окне, скажи текст на русском или английском, и ZOR сразу вставит его туда, где стоит курсор. Без облака и телеметрии, исполняемый файл весит ~1.8 МБ.

<p align="center">
  <img src="assets/overlay-preview.png" width="460" alt="Превью плавающей панели ZOR" />
</p>

## Возможности

- **100% офлайн и быстро**: работает на Telegram TinyASR (модель ~38 МБ) с автоопределением языка RU/EN или фиксацией одного языка.
- **Toggle или Push-to-Talk**: нажми один раз или удерживай клавишу во время речи. Поддерживает любые клавиши клавиатуры, кнопки мыши (`Mouse 4`, `Mouse 5`, `Mouse Middle`), медиа-клавиши и дополнительный второй бинд.
- **Интерактивный оверлей**: появляется на активном мониторе, перетаскивается и меняет размер, есть стили «Карточка» и «Компактная». Клик по тексту ставит паузу и открывает редактирование на месте (`Ctrl+A`, `Ctrl+Backspace`, `Ctrl+Delete`, `Ctrl+Enter`).
- **Быстрая вставка текста**: мгновенная вставка через `Ctrl+V` по умолчанию (скрыто от истории буфера Windows `Win+V` с восстановлением текстового буфера), плюс опциональный прямой Unicode-ввод без касания буфера обмена.
- **Умная пунктуация**: автоматически от модели, голосовыми командами (см. таблицу ниже) или выключена.
- **Голосовая отправка и привязка к окнам**: скажи кодовое слово (например, `Отправить`, `Send`) в конце фразы для мгновенной вставки, или назначь отдельные бинды для прямой отправки текста в конкретные окна с возвратом фокуса.
- **Локальная история**: история с поиском, настраиваемым лимитом (`50 / 100 / 250 / 500 / ∞`), закреплением звёздочкой для защиты важных записей и копированием в один клик.
- **Персонализация**: системная, тёмная и светлая темы, синхронизация акцента с Windows, свой цвет фона панели, прозрачность, стиль рамки, размер шрифта, скругление углов, индикатор голоса (точка или волна) и интерфейс на EN/RU.
- **Автозапуск и обновления**: опциональный запуск вместе с Windows и встроенное обновление через GitHub Releases в один клик.

## Голосовые команды пунктуации

Когда в **Пунктуации** выбран режим **Голосом**:

| Знак | Русский | English |
| :---: | :--- | :--- |
| `.` | `точка` | `dot`, `period` |
| `,` | `запятая` | `comma` |
| `?` | `знак вопроса`, `вопросительный знак` | `question mark` |
| `!` | `знак восклицания`, `восклицательный знак` | `exclamation mark` |
| `:` | `двоеточие` | `colon` |
| `;` | `точка с запятой` | `semicolon` |
| `↵` | `новая строка`, `абзац` | `new line`, `paragraph` |

## Стандартные клавиши

- **`Ctrl + Space`**: запуск / остановка диктовки (настраивается).
- **`Esc`**: отмена и скрытие панели.
- **`Ctrl + C`**: скопировать текст с панели.
- **`Ctrl + Enter`**: вставить текст во время редактирования.
- **ЛКМ по иконке в трее**: открыть настройки.
- **ПКМ по панели**: открыть настройки панели.

## Скачать и запустить

Скачай свежий портативный архив из [Releases](https://github.com/GEZEDOR/zor/releases), распакуй папку `ZOR` и запусти `zor.exe` (модели TinyASR уже включены в архив). Переключить интерфейс на русский можно в **General -> Interface language**.

## Сборка из исходников

1. Установи [Rust 1.85+](https://rustup.rs/) на Windows 10/11 (x64).
2. Скачай файлы моделей TinyASR из [TelegramMessenger/TinyASR](https://github.com/TelegramMessenger/TinyASR) в папку `models/` рядом с `zor.exe`:

```text
models/
├── en-ru-uk.tzf      # Модель распознавания речи (~38 МБ)
├── silero_vad.onnx   # Детектор речи VAD (~2.2 МБ)
└── tinylid.bin       # Опционально: автоопределение RU/EN (~4.4 МБ)
```

3. Собери и запусти:

```powershell
cargo build --release
Copy-Item target\release\zor.exe zor.exe
.\zor.exe
```

## Лицензия

MIT
