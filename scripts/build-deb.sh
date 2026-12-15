#!/usr/bin/env bash

set -euo pipefail

cd "$(dirname "$0")/.."

cargo build --locked --release --workspace

ROOT="$PWD/dist/deb-root"

mkdir -p "$ROOT/DEBIAN"

bash scripts/stage-linux.sh "$ROOT"

install -Dm644 packaging/deb/control \
    "$ROOT/DEBIAN/control"

install -Dm644 LICENSE \
    "$ROOT/usr/share/doc/lucent/copyright"

chmod 755 "$ROOT/DEBIAN"

dpkg-deb --root-owner-group \
    --build "$ROOT" \
    dist/lucent_0.1.0_amd64.deb
