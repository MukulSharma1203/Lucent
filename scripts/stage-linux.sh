#!/usr/bin/env bash

set -euo pipefail

cd "$(dirname "$0")/.."

ROOT="$(realpath -m "${1:?Specify staging directory}")"

for binary in lucent lucent-settings lucent-clipboard-helper; do
    install -Dm755 "target/release/$binary" \
        "$ROOT/usr/bin/$binary"
done

install -Dm644 assets/lucent.svg \
    "$ROOT/usr/share/icons/hicolor/scalable/apps/lucent.svg"

install -Dm644 packaging/linux/lucent.desktop \
    "$ROOT/usr/share/applications/lucent.desktop"

install -Dm644 packaging/linux/lucent-settings.desktop \
    "$ROOT/usr/share/applications/lucent-settings.desktop"

install -Dm644 packaging/linux/lucent.service \
    "$ROOT/usr/lib/systemd/user/lucent.service"

sed -i 's|^ExecStart=.*|ExecStart=/usr/bin/lucent daemon|' \
    "$ROOT/usr/lib/systemd/user/lucent.service"

mkdir -p "$ROOT/usr/share/lucent/extensions"

cp -a extensions/. \
    "$ROOT/usr/share/lucent/extensions/"

install -Dm755 scripts/setup-user.sh \
    "$ROOT/usr/bin/lucent-setup"

install -Dm755 scripts/remove-user.sh \
    "$ROOT/usr/bin/lucent-remove-user"

install -Dm644 README.md \
    "$ROOT/usr/share/doc/lucent/README.md"

install -Dm644 LICENSE \
    "$ROOT/usr/share/licenses/lucent/LICENSE"

echo "Lucent staged successfully: $ROOT"