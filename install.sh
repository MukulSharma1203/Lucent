#!/usr/bin/env bash

set -euo pipefail

cd "$(dirname "$0")"

if [[ "$EUID" -eq 0 ]]; then
    echo "Run this script as a normal user, not root."
    exit 1
fi

echo "Installing Lucent..."

if command -v dnf >/dev/null; then
    sudo dnf install -y \
        gcc gcc-c++ rust cargo \
        glib2-devel gdk-pixbuf2-devel \
        wayland-devel libxkbcommon-devel \
        mesa-libGL-devel mesa-libEGL-devel \
        fontconfig pkgconf-pkg-config python3

elif command -v apt-get >/dev/null; then
    sudo apt-get update
    sudo apt-get install -y \
        build-essential curl ca-certificates \
        pkg-config libglib2.0-dev \
        libgdk-pixbuf-2.0-dev \
        libwayland-dev libxkbcommon-dev \
        libgl1-mesa-dev libegl1-mesa-dev \
        libx11-dev libxcursor-dev libxi-dev \
        libxrandr-dev libudev-dev fontconfig python3

elif command -v pacman >/dev/null; then
    sudo pacman -S --needed \
        base-devel rust pkgconf \
        glib2 gdk-pixbuf2 wayland \
        libxkbcommon libglvnd libx11 \
        fontconfig python

else
    echo "Unsupported package manager."
    exit 1
fi

if ! command -v cargo >/dev/null; then
    curl --proto '=https' --tlsv1.2 \
        -sSf https://sh.rustup.rs \
        | sh -s -- -y --profile minimal

    source "$HOME/.cargo/env"
fi

echo "Building Lucent..."

cargo build --locked --release --workspace

systemctl --user stop lucent.service || true

DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"

for binary in lucent lucent-settings lucent-clipboard-helper; do
    install -Dm755 "target/release/$binary" \
        "$HOME/.local/bin/$binary"
done

install -Dm644 assets/lucent.svg \
    "$DATA_HOME/icons/hicolor/scalable/apps/lucent.svg"

install -Dm644 packaging/linux/lucent.desktop \
    "$DATA_HOME/applications/lucent.desktop"

install -Dm644 packaging/linux/lucent-settings.desktop \
    "$DATA_HOME/applications/lucent-settings.desktop"

sed -i "s|^Exec=.*|Exec=\"$HOME/.local/bin/lucent\" toggle|" \
    "$DATA_HOME/applications/lucent.desktop"

sed -i "s|^Exec=.*|Exec=\"$HOME/.local/bin/lucent-settings\"|" \
    "$DATA_HOME/applications/lucent-settings.desktop"

install -Dm644 packaging/linux/lucent.service \
    "$CONFIG_HOME/systemd/user/lucent.service"

sed -i 's|^ExecStart=.*|ExecStart=%h/.local/bin/lucent daemon|' \
    "$CONFIG_HOME/systemd/user/lucent.service"

if [[ "${XDG_CURRENT_DESKTOP:-}" == *GNOME* ]]; then
    for extension in extensions/*; do
        [[ -f "$extension/metadata.json" ]] || continue

        uuid="$(python3 -c \
            'import json,sys; print(json.load(open(sys.argv[1]))["uuid"])' \
            "$extension/metadata.json")"

        [[ "$uuid" =~ ^[a-zA-Z0-9._@-]+$ ]] || continue
        [[ "$uuid" != "." && "$uuid" != ".." ]] || continue

        destination="$DATA_HOME/gnome-shell/extensions/$uuid"

        mkdir -p "$destination"
        cp -a "$extension/." "$destination/"

        gnome-extensions enable "$uuid" || true

        echo "Installed extension: $uuid"
    done
fi

systemctl --user daemon-reload
systemctl --user enable --now lucent.service

echo ""
echo "Lucent installed successfully!"
echo ""
echo "Assign your preferred keyboard shortcut to:"
echo "$HOME/.local/bin/lucent toggle"
echo ""
echo "Open settings using:"
echo "$HOME/.local/bin/lucent-settings"
echo ""
echo "GNOME users may need to log out and back in."