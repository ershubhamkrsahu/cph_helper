# zed-cph

Lightweight Competitive Programming Helper for the **Zed** editor on Linux:

![CPH Runner](assets/screenshot.png)

1. **On-Demand Competitive Companion Listener (`cph-server`)**
   - Uses **systemd socket activation** (`127.0.0.1:10045`): 0% CPU/RAM when idle; wakes up for an instant only when you click Competitive Companion in your browser.
   - Automatically detects your active Zed workspace from Zed's SQLite DB, creates `<Problem>.cpp` (or `.py` / `.java` via `--lang` / `CPH_LANG`), and opens it in your active Zed window (`zeditor -e`).

2. **Zed-Themed I/O Runner Popup (`cph-popup`)**
   - Supports **C++ (`.cpp`)**, **Python (`.py`)**, and **Java (`.java`)** automatically based on the active file extension.
   - Floating One Dark Tkinter popup with async compilation/execution, Braille loading spinner, millisecond timing, and binary/bytecode caching for C++ & Java (instant re-runs when only input changes).
   - Persistent global `input.txt` / `output.txt` in `~/.cache/cph-io/` so your project folders stay clean.
   - Live font-size slider (`9–24pt`), rounded buttons, and full keyboard shortcuts.

## Shortcuts

| Context | Shortcut | Action |
|---|---|---|
| Zed | `Ctrl+Enter` / `Ctrl+Shift+Q` | Open CPH Runner popup |
| Popup | `Ctrl+S` / `Ctrl+Enter` | Compile & Run |
| Popup | `Ctrl+A` | Select All (Input / Output) |
| Popup | `Ctrl+L` | Clear Input |
| Popup | `Ctrl+Shift+C` | Copy Output |
| Popup | `Esc` / `Ctrl+Shift+Q` | Close popup |

## Install

```bash
git clone https://github.com/ershubhamkrsahu/zed-cph.git
cd zed-cph
./install.sh
```

> **Note:** Check `zed/tasks.json` and `zed/keymap.json` before overwriting if you already have custom Zed tasks or keybindings.
