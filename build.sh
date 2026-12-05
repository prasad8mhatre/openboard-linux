#!/usr/bin/env bash
# Builds OpenBoard and installs it to ~/.local/bin/open-board + ~/.local/share/applications/app.bala.open_board.desktop
# Usage: ./build.sh [--dev] [--open]
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_NAME="OpenBoard"
APP_SLUG="open-board"
APP_ID="app.bala.open_board"

DEV=0
OPEN=0
for arg in "$@"; do
  case "$arg" in
    --dev|-d) DEV=1 ;;
    --open|-o) OPEN=1 ;;
    *) echo "Unknown flag: $arg (use --dev, --open)" >&2; exit 1 ;;
  esac
done

# Ensure cargo is on PATH (supports mise and rustup out of the box)
if ! command -v cargo >/dev/null 2>&1; then
  for dir in "$HOME/.local/share/mise/shims" "$HOME/.cargo/bin"; do
    [[ -x "$dir/cargo" ]] && export PATH="$dir:$PATH"
  done
fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo not found. On Omarchy run: omarchy install dev-env rust (or mise use -g rust@latest)" >&2
  exit 1
fi

# Render icons if missing or if any SVG is newer than the rendered 256px PNG
ICON_MARKER="$HOME/.local/share/icons/hicolor/256x256/apps/${APP_ID}.png"
NEED_ICON=0
if [[ ! -f "$ICON_MARKER" ]]; then
  NEED_ICON=1
else
  for svg in "$HERE"/icon/AppIcon*.svg; do
    [[ -f "$svg" && "$svg" -nt "$ICON_MARKER" ]] && NEED_ICON=1
  done
fi
if [[ "$NEED_ICON" -eq 1 ]]; then
  "$HERE/tools/make-icon.sh"
fi

PROFILE_FLAG="--release"
TARGET_SUBDIR="release"
if [[ "$DEV" -eq 1 ]]; then
  PROFILE_FLAG=""
  TARGET_SUBDIR="debug"
fi

# Build outside synced folders when CARGO_TARGET_DIR is unset
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/bala-target/$APP_SLUG}"

if [[ -n "$PROFILE_FLAG" ]]; then
  RUSTFLAGS="-D warnings" cargo build --manifest-path "$HERE/Cargo.toml" -p "$APP_SLUG" --release
else
  RUSTFLAGS="-D warnings" cargo build --manifest-path "$HERE/Cargo.toml" -p "$APP_SLUG"
fi

BIN_SRC="$CARGO_TARGET_DIR/$TARGET_SUBDIR/$APP_SLUG"
INSTALL_BIN="$HOME/.local/bin/$APP_SLUG"
DESKTOP_DST="$HOME/.local/share/applications/${APP_ID}.desktop"

mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications"
# Unlink before replacing so a running copy on Linux never causes ETXTBSY ("Text file busy")
rm -f "$INSTALL_BIN"
cp "$BIN_SRC" "$INSTALL_BIN"
chmod +x "$INSTALL_BIN"

sed "s|^Exec=.*|Exec=$INSTALL_BIN|" "$HERE/data/${APP_ID}.desktop" > "$DESKTOP_DST"
update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true

STAMP="$(date +%Y%m%d%H%M)"
echo "installed $INSTALL_BIN ($TARGET_SUBDIR, build $STAMP)"

if [[ "$OPEN" -eq 1 ]]; then
  pkill -x "$APP_SLUG" >/dev/null 2>&1 || true
  nohup "$INSTALL_BIN" >/dev/null 2>&1 &
fi
