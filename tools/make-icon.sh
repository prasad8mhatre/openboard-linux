#!/usr/bin/env bash
# Renders icon/AppIcon.svg (and optional icon/AppIcon-<size>.svg) into ~/.local/share/icons/hicolor/
# Usage: ./tools/make-icon.sh [--review]
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_ID="app.bala.open_board"
APP_SLUG="open-board"
SRC_SVG="$HERE/icon/AppIcon.svg"
HICOLOR="$HOME/.local/share/icons/hicolor"

if [[ ! -f "$SRC_SVG" ]]; then
  echo "missing $SRC_SVG" >&2
  exit 1
fi
if ! command -v rsvg-convert >/dev/null 2>&1; then
  echo "rsvg-convert not found (install librsvg)" >&2
  exit 1
fi

REVIEW=0
[[ "${1:-}" == "--review" || "${1:-}" == "-r" ]] && REVIEW=1

SIZES=(16 24 32 48 64 128 256)
for sz in "${SIZES[@]}"; do
  OVERRIDE="$HERE/icon/AppIcon-${sz}.svg"
  INPUT="$SRC_SVG"
  if [[ -f "$OVERRIDE" ]]; then
    INPUT="$OVERRIDE"
    echo "${sz} px from $(basename "$OVERRIDE")"
  fi
  OUT_DIR="$HICOLOR/${sz}x${sz}/apps"
  mkdir -p "$OUT_DIR"
  rsvg-convert -w "$sz" -h "$sz" "$INPUT" -o "$OUT_DIR/${APP_ID}.png"
done

mkdir -p "$HICOLOR/scalable/apps"
cp "$SRC_SVG" "$HICOLOR/scalable/apps/${APP_ID}.svg"
gtk-update-icon-cache -f -t "$HICOLOR" >/dev/null 2>&1 || true
echo "installed hicolor icons for ${APP_ID}"

if [[ "$REVIEW" -eq 1 ]] && command -v magick >/dev/null 2>&1; then
  REVIEW_PNG="${TMPDIR:-/tmp}/${APP_SLUG}-icon-review.png"
  TMP_WORK="$(mktemp -d)"
  trap 'rm -rf "$TMP_WORK"' EXIT

  cp "$HICOLOR/256x256/apps/${APP_ID}.png" "$TMP_WORK/i256.png"
  cp "$HICOLOR/64x64/apps/${APP_ID}.png" "$TMP_WORK/i64.png"
  magick "$HICOLOR/24x24/apps/${APP_ID}.png" -filter point -resize 96x96 "$TMP_WORK/i24x4.png"
  magick "$HICOLOR/16x16/apps/${APP_ID}.png" -filter point -resize 96x96 "$TMP_WORK/i16x4.png"

  for bg_pair in "light:#f3f4f6" "dark:#181825"; do
    tag="${bg_pair%%:*}"
    hex="${bg_pair##*:}"
    magick -size 640x300 "xc:${hex}" \
      "$TMP_WORK/i256.png" -geometry +24+22 -composite \
      "$TMP_WORK/i64.png" -geometry +312+118 -composite \
      "$TMP_WORK/i24x4.png" -geometry +404+102 -composite \
      "$TMP_WORK/i16x4.png" -geometry +520+102 -composite \
      "$TMP_WORK/row-${tag}.png"
  done

  magick "$TMP_WORK/row-light.png" "$TMP_WORK/row-dark.png" -append "$REVIEW_PNG"
  echo "wrote $REVIEW_PNG"
fi
