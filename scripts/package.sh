#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
ARCH="$(uname -m)"
NAME="bluesky-saver-${VERSION}-linux-${ARCH}"
BIN="target/release/bluesky-saver"

[ -x "$BIN" ] || cargo build --release --locked

rm -rf "dist/$NAME" "dist/$NAME.tar.gz" "dist/$NAME.tar.gz.sha256"
mkdir -p "dist/$NAME"
install -m755 "$BIN" "dist/$NAME/bluesky-saver"
install -m755 scripts/install.sh "dist/$NAME/install.sh"
install -m644 bluesky-saver.desktop bluesky-saver.svg README.md "dist/$NAME/"
install -m644 assets/fonts/LICENSE-Roboto.txt "dist/$NAME/"

tar -C dist -czf "dist/$NAME.tar.gz" "$NAME"
(cd dist && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
rm -rf "dist/$NAME"

printf 'Created dist/%s.tar.gz\n' "$NAME"
