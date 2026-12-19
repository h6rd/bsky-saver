set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
sudo pacman -S --needed base-devel pkgconf ffmpeg
if ! command -v cargo >/dev/null 2>&1; then
  sudo pacman -S --needed rust
fi
cargo build --manifest-path "$ROOT/Cargo.toml" --release
"$ROOT/scripts/install.sh"
