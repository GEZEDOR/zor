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

<p align="center">
  <a href="#русская-версия">Русская версия</a>
</p>

---

Press a hotkey anywhere, speak in English or Russian, and ZOR types your words directly where your cursor is. No cloud, no telemetry, ~1.8 MB executable.

## Features

- **100% offline & fast**: Powered by Telegram's TinyASR (~38 MB model) with automatic RU/EN language detection or manual lock.
- **Toggle or Push-to-Talk**: Tap once or hold your hotkey to speak. Supports any custom key or combo.
- **Interactive overlay**: Appears on your active monitor, draggable and resizable, with Card and Compact styles. Click the text to pause and edit inline (`Ctrl+A`, `Ctrl+Backspace`, `Ctrl+Delete`, `Ctrl+Enter`).
- **Fast text insertion**: Instant `Ctrl+V` paste by default (hidden from Windows Clipboard History `Win+V` and restores text clipboard), plus optional Direct Unicode typing that never touches the clipboard.
- **Smart punctuation**: Automatic by model, spoken commands (see below), or off.
- **Voice send & window bindings**: Say a custom trigger word (e.g. `Send`, `Отправить`) to insert immediately, or bind dedicated hotkeys to send text straight to specific windows and return focus.
- **Local history**: Searchable history with configurable limit (`50 / 100 / 250 / 500 / ∞`), starring to protect important entries, and one-click copy.
- **Personalization**: System, Dark, and Light themes, Windows accent sync, custom overlay background, opacity, border style, font size, corner radius, dot/wave voice indicator, and full EN/RU interface.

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

## Русская версия

Нажми горячую клавишу в любом окне, скажи текст на русском или английском, и ZOR сразу вставит его туда, где стоит курсор. Полностью офлайн, без облака и телеметрии, один лёгкий `.exe` на ~1.8 МБ.

### Возможности

- **100% локально и быстро**: работает на модели Telegram TinyASR (~38 МБ) с автоопределением `RU / EN` или фиксацией языка.
- **Toggle и Push-to-Talk**: запись по нажатию или пока удерживается клавиша, можно задать любой свой бинд.
- **Интерактивная панель**: появляется на активном мониторе, перетаскивается и меняет размер, поддерживает стили «Карточка» и «Компактная». Клик по тексту ставит паузу и открывает правку на месте (`Ctrl+A`, `Ctrl+Backspace`, `Ctrl+Delete`, `Ctrl+Enter`).
- **Умная вставка**: мгновенный `Ctrl+V` по умолчанию (скрыто из истории `Win+V`, текстовый буфер восстанавливается) или прямой Unicode-ввод без касания буфера обмена.
- **Пунктуация**: автоматически от модели, голосовыми командами (`точка`, `запятая`, `знак вопроса`, `новая строка` и др.) или без знаков.
- **Голосовая отправка и привязка к окнам**: кодовое слово в конце фразы (`Отправить | Send`) для мгновенной вставки, а также отдельные бинды для прямой отправки текста в выбранные окна с возвратом фокуса.
- **История**: локальный журнал с поиском, настраиваемым лимитом (`50 / 100 / 250 / 500 / ∞`), избранным (звёздочка защищает запись от удаления) и копированием в один клик.
- **Персонализация**: системная, тёмная и светлая темы, цвет акцента из Windows или 24-цветной палитры, фон панели, прозрачность, рамка, размер текста, скругление углов, живой эквалайзер и интерфейс на русском и английском.

### Как запустить

Скачай готовый архив со страницы [Releases](https://github.com/GEZEDOR/zor/releases), распакуй папку `ZOR` и запусти `zor.exe` (модели уже внутри). Переключить язык интерфейса на русский можно во вкладке **General -> Interface language**.
