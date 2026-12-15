#!/usr/bin/env bash

set -euo pipefail

cd "$(dirname "$0")"

DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"

systemctl --user disable --now lucent.service || true

rm -f "$HOME/.local/bin/lucent"
rm -f "$HOME/.local/bin/lucent-settings"
rm -f "$HOME/.local/bin/lucent-clipboard-helper"

rm -f "$DATA_HOME/applications/lucent.desktop"
rm -f "$DATA_HOME/applications/lucent-settings.desktop"
rm -f "$DATA_HOME/icons/hicolor/scalable/apps/lucent.svg"

rm -f "$CONFIG_HOME/systemd/user/lucent.service"

for extension in extensions/*; do
    [[ -f "$extension/metadata.json" ]] || continue

    uuid="$(python3 -c \
        'import json,sys; print(json.load(open(sys.argv[1]))["uuid"])' \
        "$extension/metadata.json")"

    [[ "$uuid" =~ ^[a-zA-Z0-9._@-]+$ ]] || continue
    [[ "$uuid" != "." && "$uuid" != ".." ]] || continue

    if command -v gnome-extensions >/dev/null; then
        gnome-extensions disable "$uuid" || true
    fi

    rm -rf -- "$DATA_HOME/gnome-shell/extensions/$uuid"
done

systemctl --user daemon-reload

echo "Lucent uninstalled successfully."
echo "Personal preferences and history preserved."