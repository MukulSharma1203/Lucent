#!/usr/bin/env bash

set -euo pipefail

DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
SOURCE="/usr/share/lucent/extensions"

systemctl --user disable --now lucent.service || true

if command -v gnome-extensions >/dev/null; then
    for extension in "$SOURCE"/*; do
        [[ -f "$extension/metadata.json" ]] || continue

        uuid="$(python3 -c \
            'import json,sys; print(json.load(open(sys.argv[1]))["uuid"])' \
            "$extension/metadata.json")"

        if [[ ! "$uuid" =~ ^[a-zA-Z0-9._@-]+$ ]]; then
            continue
        fi

        gnome-extensions disable "$uuid" || true

        rm -rf -- "$DATA_HOME/gnome-shell/extensions/$uuid"
    done
fi

echo "Lucent user integration removed."
echo "Preferences and personal history have been preserved."