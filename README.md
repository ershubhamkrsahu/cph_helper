# zed-cph

Lightweight, native **Rust** Competitive Programming Helper for the **Zed** editor on Linux:

![CPH Runner](assets/screenshot.png)

1. **On-Demand Competitive Companion Listener (`crates/cph-server`, ~508 KB binary)**
   - Uses **systemd socket activation** (`127.0.0.1:10045`): 0% CPU/RAM when idle; wakes up for a few milliseconds only when you click Competitive Companion in your browser.
   - Reads your active Zed workspace directly from Zed's SQLite DB (`rusqlite`), creates `<Problem>.cpp` (or `.py` / `.java` via `--lang` / `CPH_LANG`), and opens it in your active Zed window (`zeditor -e`).

2. **GPU-Rendered Zed-Themed I/O Runner Popup (`crates/cph-popup`, `egui`/`eframe`)**
   - Standalone native Wayland/X11 binary (no Python/Tkinter runtime needed) with Zed One Dark styling and `JetBrainsMono Nerd Font`.
   - Supports **C++ (`.cpp`)**, **Python (`.py`)**, and **Java (`.java`)** automatically based on the active file extension.
   - Async compilation/execution with animated spinner, millisecond timing, 5s TLE protection, and `mtime`-based binary/class caching for C++ & Java (instant re-runs when only input changes).
   - Persistent global `input.txt` / `output.txt` in `~/.cache/cph-io/` so your project folders stay clean.
   - Responsive 50/50 split layout, live font-size slider (`9–24pt`), rounded buttons, and full keyboard shortcuts.

## Shortcuts

| Context | Shortcut | Action |
|---|---|---|
| Zed | `Ctrl+Space` / `Ctrl+Enter` / `Ctrl+Shift+Q` | Open CPH Runner popup |
| Popup | `Ctrl+S` / `Ctrl+Enter` | Compile & Run |
| Popup | `Ctrl+A` | Select All (Input / Output) |
| Popup | `Ctrl+L` | Clear Input |
| Popup | `Ctrl+Shift+C` | Copy Output |
| Popup | `Esc` / `Ctrl+Space` / `Ctrl+Shift+Q` | Close popup |

## Install

Requires Rust (`cargo`), `sqlite`, and standard Wayland/X11/OpenGL libraries.

```bash
git clone https://github.com/ershubhamkrsahu/zed-cph.git
cd zed-cph
./install.sh
```

> **Note:** Back up `zed/tasks.json` and `zed/keymap.json` before running `./install.sh` if you already have custom Zed tasks or keybindings.
