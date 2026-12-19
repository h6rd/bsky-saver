#!/usr/bin/env bash
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
BIN_DIR="$PREFIX/bin"
APP_DIR="$PREFIX/share/applications"
ICON_DIR="$PREFIX/share/icons/hicolor/scalable/apps"

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$BIN_DIR/bluesky-saver" "$APP_DIR/bluesky-saver.desktop" "$ICON_DIR/bluesky-saver.svg"
  update-desktop-database "$APP_DIR" 2>/dev/null || true
  gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" 2>/dev/null || true
  printf 'Bluesky Saver removed from %s\n' "$PREFIX"
  exit 0
fi

if [ -f "$HERE/bluesky-saver.desktop" ]; then
  ROOT="$HERE"
else
  ROOT="$(cd "$HERE/.." && pwd)"
fi

BIN="$ROOT/bluesky-saver"
[ -x "$BIN" ] || BIN="$ROOT/target/release/bluesky-saver"
if [ ! -x "$BIN" ]; then
  printf 'Binary not found. Run "cargo build --release" first.\n' >&2
  exit 1
fi

if ! command -v ffmpeg >/dev/null 2>&1; then
  printf 'Warning: ffmpeg is not installed, video downloads will not work (Arch: sudo pacman -S ffmpeg)\n' >&2
fi

install -Dm755 "$BIN" "$BIN_DIR/bluesky-saver"
install -Dm644 "$ROOT/bluesky-saver.svg" "$ICON_DIR/bluesky-saver.svg"
mkdir -p "$APP_DIR"
sed "s|^Exec=.*|Exec=$BIN_DIR/bluesky-saver|" "$ROOT/bluesky-saver.desktop" > "$APP_DIR/bluesky-saver.desktop"
update-desktop-database "$APP_DIR" 2>/dev/null || true
gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" 2>/dev/null || true

printf 'Installed to %s\n' "$PREFIX"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) printf 'Note: %s is not in PATH, launch it from the application menu or add it to PATH.\n' "$BIN_DIR" ;;
esac
