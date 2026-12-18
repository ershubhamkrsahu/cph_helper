#!/usr/bin/env bash
set -euo pipefail

REPO="ershubhamkrsahu/cph_helper"
BIN_DIR="$HOME/.local/bin"
SYSTEMD_DIR="$HOME/.config/systemd/user"

mkdir -p "$BIN_DIR" "$SYSTEMD_DIR"

if [[ -f "Cargo.toml" && -d "crates" ]] && command -v cargo >/dev/null 2>&1; then
  cargo build --release
  cp target/release/cph-server target/release/cph-popup "$BIN_DIR/"
else
  BASE_URL="https://github.com/$REPO/releases/latest/download"
  curl -fsSL "$BASE_URL/cph-server" -o "$BIN_DIR/cph-server"
  curl -fsSL "$BASE_URL/cph-popup" -o "$BIN_DIR/cph-popup"
fi
chmod +x "$BIN_DIR/cph-server" "$BIN_DIR/cph-popup"

cat > "$SYSTEMD_DIR/cph-server.socket" <<'EOF'
[Unit]
Description=Competitive Companion listener socket (cph-server)

[Socket]
ListenStream=127.0.0.1:10045

[Install]
WantedBy=sockets.target
EOF

cat > "$SYSTEMD_DIR/cph-server.service" <<EOF
[Unit]
Description=Competitive Companion listener (cph-server)
Requires=cph-server.socket

[Service]
ExecStart=$BIN_DIR/cph-server --dir $HOME/Work/problems
StandardInput=null
EOF

if command -v zeditor >/dev/null 2>&1 || [[ -d "$HOME/.config/zed" ]]; then
  mkdir -p "$HOME/.config/zed"
  cat > "$HOME/.config/zed/tasks.json" <<EOF
[
  {
    "label": "CPH: Run input.txt -> output.txt",
    "command": "$BIN_DIR/cph-popup",
    "args": ["\$ZED_FILE"],
    "use_new_terminal": false,
    "allow_concurrent_runs": false,
    "reveal": "never"
  }
]
EOF
  cat > "$HOME/.config/zed/keymap.json" <<'EOF'
[
  {
    "context": "Workspace",
    "bindings": {
      "ctrl-space": ["task::Spawn", { "task_name": "CPH: Run input.txt -> output.txt" }],
      "ctrl-shift-q": ["task::Spawn", { "task_name": "CPH: Run input.txt -> output.txt" }]
    }
  },
  {
    "context": "Editor",
    "bindings": {
      "ctrl-enter": ["task::Spawn", { "task_name": "CPH: Run input.txt -> output.txt" }],
      "ctrl-space": ["task::Spawn", { "task_name": "CPH: Run input.txt -> output.txt" }],
      "ctrl-shift-q": ["task::Spawn", { "task_name": "CPH: Run input.txt -> output.txt" }]
    }
  }
]
EOF
fi

if command -v code >/dev/null 2>&1 || [[ -d "$HOME/.config/Code/User" ]]; then
  mkdir -p "$HOME/.config/Code/User"
  cat > "$HOME/.config/Code/User/tasks.json" <<EOF
{
  "version": "2.0.0",
  "tasks": [
    {
      "label": "CPH: Run",
      "type": "shell",
      "command": "$BIN_DIR/cph-popup",
      "args": ["\${file}"],
      "presentation": { "reveal": "never", "panel": "shared" },
      "problemMatcher": []
    }
  ]
}
EOF
  cat > "$HOME/.config/Code/User/keybindings.json" <<'EOF'
[
  { "key": "ctrl+space", "command": "workbench.action.tasks.runTask", "args": "CPH: Run", "when": "editorTextFocus" },
  { "key": "ctrl+shift+q", "command": "workbench.action.tasks.runTask", "args": "CPH: Run", "when": "editorTextFocus" }
]
EOF
fi

systemctl --user daemon-reload
systemctl --user enable --now cph-server.socket

echo "Installed zed-cph successfully!"
