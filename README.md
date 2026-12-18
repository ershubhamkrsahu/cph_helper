# cph_helper

> **Fast, zero-idle Competitive Programming Helper for [Zed](https://zed.dev) & [VS Code](https://code.visualstudio.com) — built in Rust.**

![CPH Runner](assets/screenshot.png)

Zed extensions run inside a WebAssembly sandbox and cannot bind localhost sockets or spawn native GUI panels. **`zed-cph`** bridges that gap with two lightweight native Rust binaries: an on-demand **Competitive Companion** listener (`cph-server`) and a GPU-rendered **Zed One Dark** I/O runner (`cph-popup`).

---

## Features

- **Cross-platform:** Works on **Linux** (Wayland/X11), **macOS**, and **Windows** (`cph-server` + `cph-popup`).
- **On Linux (`systemd`):** Uses **systemd socket activation** (`127.0.0.1:10045`): consumes **0% CPU and 0 MB RAM** while idle; wakes up for a few milliseconds only when you click Competitive Companion in your browser.
  - Reads your active workspace directly from Zed's SQLite database (`rusqlite`), creates `<Problem>.cpp` (or `.py` / `.java`), and opens it in your active Zed window (`zeditor -e`).
  - Keeps your project directory clean by storing parsed test cases in `~/.cache/cph-tests/` and global I/O in `~/.cache/cph-io/`.

- **GPU-Rendered I/O Runner (`cph-popup`, `egui` / `eframe`)**
  - Standalone Wayland/X11 native binary styled after Zed's **One Dark** theme with `JetBrainsMono Nerd Font`.
  - **Multi-language support:** Automatically detects **C++ (`.cpp`)**, **Python (`.py`)**, and **Java (`.java`)** from the active file.
  - **Instant re-runs:** Caches compiled C++ binaries and Java `.class` files by modification time (`mtime`), skipping recompilation when only the input changes.
  - **Async execution & UX:** Non-blocking background compilation/execution with animated spinner, millisecond timing, 5-second TLE protection, dimmed output while running, responsive 50/50 split layout, and a persistent live font-size slider (`9–24pt`).

---

## How It Works

```text
Browser (Competitive Companion)
   │  POST http://127.0.0.1:10045
   ▼
systemd (cph-server.socket) ──wakes──▶ cph-server ──creates <Problem>.cpp──▶ zeditor -e
                                                                                  │
                                                       Ctrl+Space / Ctrl+Enter ◀──┘
                                                                  │
                                                                  ▼
                                                              cph-popup
                                                    (g++ / javac / python3)
```

---

## Prerequisites

- **OS:** Linux (`systemd`, Wayland/X11), macOS, or Windows
- **Rust** toolchain (`cargo` & `rustc`) *(only if building from source; Linux/macOS/Windows binaries are available in [Releases](https://github.com/ershubhamkrsahu/cph_helper/releases))*
- **System libraries:** `sqlite` (`libsqlite3`), `wayland` / `xkbcommon` / OpenGL (`mesa`)
- **Compilers / Runtimes:** `g++` (C++), `python3` (Python), `javac`/`java` (Java)
- **[Competitive Companion](https://github.com/jmerle/competitive-companion)** browser extension ([Chrome](https://chromewebstore.google.com/detail/competitive-companion/cjnmckjndlpiamhfimnnjmnckgghkjbl) / [Firefox](https://addons.mozilla.org/en-US/firefox/addon/competitive-companion/))

---

## Installation

**One-line install (no Rust or git clone required):**
```bash
curl -fsSL https://raw.githubusercontent.com/ershubhamkrsahu/cph_helper/master/install.sh | bash
```

Or build from source:
```bash
git clone https://github.com/ershubhamkrsahu/cph_helper.git
cd cph_helper
./install.sh
```

What `./install.sh` does:
1. Builds release binaries (`cargo build --release`) and installs `cph-server` & `cph-popup` to `~/.local/bin/`.
2. Installs and enables `cph-server.socket` & `cph-server.service` in `~/.config/systemd/user/`.
3. Copies `zed/tasks.json` and `zed/keymap.json` to `~/.config/zed/`.

> **Note:** If you already have custom `~/.config/zed/tasks.json` or `~/.config/zed/keymap.json` files, back them up or merge them manually before running `./install.sh`.

---

## Keyboard Shortcuts

| Context | Shortcut | Action |
| :--- | :--- | :--- |
| **Zed** | `Ctrl+Space` / `Ctrl+Enter` / `Ctrl+Shift+Q` | Open CPH Runner popup |
| **Popup** | `Ctrl+S` / `Ctrl+Enter` | Compile & Run |
| **Popup** | `Ctrl+A` | Select All (Input / Output) |
| **Popup** | `Ctrl+L` | Clear Input |
| **Popup** | `Ctrl+Shift+C` | Copy Output to clipboard |
| **Popup** | `Esc` / `Ctrl+Space` / `Ctrl+Shift+Q` | Close popup |

---

## Changing Default Language (`cph-server`)

By default, `cph-server` generates `.cpp` files. You can switch the default language **directly from the `cph-popup` UI** (`New: C++ | Py | Java` in the footer, saved to `~/.cache/cph-io/default_lang`), or override it in `~/.config/systemd/user/cph-server.service` with `--lang py` / `--lang java`:

```ini
ExecStart=/home/legion/.local/bin/cph-server --dir /home/legion/Work/problems --lang py
```

Then reload systemd:
```bash
systemctl --user daemon-reload
```

---

## Uninstall

```bash
systemctl --user disable --now cph-server.socket
rm -f ~/.local/bin/cph-server ~/.local/bin/cph-popup
rm -f ~/.config/systemd/user/cph-server.socket ~/.config/systemd/user/cph-server.service
systemctl --user daemon-reload
```
