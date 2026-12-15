#!/usr/bin/env bash

set -euo pipefail

DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
EXT_DIR="$DATA_HOME/gnome-shell/extensions"
SOURCE="/usr/share/lucent/extensions"

systemctl --user daemon-reload
systemctl --user enable --now lucent.service

if [[ "${XDG_CURRENT_DESKTOP:-}" == *GNOME* ]]; then

    mkdir -p "$EXT_DIR"

    for extension in "$SOURCE"/*; do
        [[ -f "$extension/metadata.json" ]] || continue

        uuid="$(python3 -c \
            'import json,sys; print(json.load(open(sys.argv[1]))["uuid"])' \
            "$extension/metadata.json")"

        if [[ ! "$uuid" =~ ^[a-zA-Z0-9._@-]+$ ]]; then
            echo "Invalid extension UUID: $uuid"
            continue
        fi

        mkdir -p "$EXT_DIR/$uuid"

        cp -a "$extension/." "$EXT_DIR/$uuid/"

        gnome-extensions enable "$uuid" || true

        echo "Installed extension: $uuid"
    done

    echo "GNOME integration installed."
    echo "You may need to log out and back in."
fi

echo "Lucent setup completed."
echo "Assign Alt+Space to: /usr/bin/lucent toggle"