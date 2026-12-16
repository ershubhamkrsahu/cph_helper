#!/usr/bin/env bash
set -euo pipefail

cargo build --release

mkdir -p ~/.local/bin ~/.config/systemd/user ~/.config/zed

cp target/release/cph-server target/release/cph-popup ~/.local/bin/
chmod +x ~/.local/bin/cph-server ~/.local/bin/cph-popup

sed "s|/home/legion|$HOME|g" systemd/cph-server.service > ~/.config/systemd/user/cph-server.service
cp systemd/cph-server.socket ~/.config/systemd/user/cph-server.socket

cp zed/tasks.json ~/.config/zed/tasks.json
cp zed/keymap.json ~/.config/zed/keymap.json

systemctl --user daemon-reload
systemctl --user enable --now cph-server.socket

echo "Installed zed-cph (Rust) successfully!"
