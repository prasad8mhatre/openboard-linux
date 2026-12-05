#!/usr/bin/env bash
# Builds a stripped LTO release binary, verifies it with --selftest, and packages:
#   dist/open-board-<version>-linux-<arch>.tar.gz
#   dist/PKGBUILD (Arch / Omarchy)
#   dist/app.bala.open_board.json (Flatpak manifest)
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_NAME="OpenBoard"
APP_SLUG="open-board"
APP_ID="app.bala.open_board"
ARCH="$(uname -m)"
VERSION="$(grep -m1 '^version' "$HERE/Cargo.toml" | sed -E 's/.*"([^"]+)".*/\1/')"

"$HERE/build.sh"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/bala-target/$APP_SLUG}"
BIN="$CARGO_TARGET_DIR/release/$APP_SLUG"

# Verify the release binary passes the in-app self-test before packaging
APP_EXE="$BIN" "$HERE/tools/selftest.sh"

DIST="$HERE/dist"
STAGE="$DIST/${APP_SLUG}-${VERSION}-linux-${ARCH}"
rm -rf "$STAGE"
mkdir -p "$STAGE/bin" "$STAGE/share/applications" "$STAGE/share/icons/hicolor/scalable/apps"

cp "$BIN" "$STAGE/bin/$APP_SLUG"
cp "$HERE/data/${APP_ID}.desktop" "$STAGE/share/applications/${APP_ID}.desktop"
cp "$HERE/icon/AppIcon.svg" "$STAGE/share/icons/hicolor/scalable/apps/${APP_ID}.svg"

TARBALL="$DIST/${APP_SLUG}-${VERSION}-linux-${ARCH}.tar.gz"
tar -C "$DIST" -czf "$TARBALL" "$(basename "$STAGE")"
SHA="$(sha256sum "$TARBALL" | awk '{print $1}')"

cat > "$DIST/PKGBUILD" <<EOF
# Maintainer: BALA Builder
pkgname=${APP_SLUG}
pkgver=${VERSION}
pkgrel=1
pkgdesc="${APP_NAME} — native Linux app built with Rust, GTK 4, and Libadwaita"
arch=('x86_64' 'aarch64')
license=('MIT')
depends=('gtk4' 'libadwaita' 'sqlite')
makedepends=('cargo')
source=()
sha256sums=()

build() {
  cd "\$startdir/.."
  CARGO_TARGET_DIR="\$srcdir/target" cargo build --release --locked -p ${APP_SLUG}
}

package() {
  cd "\$startdir/.."
  install -Dm755 "\$srcdir/target/release/${APP_SLUG}" "\$pkgdir/usr/bin/${APP_SLUG}"
  install -Dm644 "data/${APP_ID}.desktop" "\$pkgdir/usr/share/applications/${APP_ID}.desktop"
  install -Dm644 "icon/AppIcon.svg" "\$pkgdir/usr/share/icons/hicolor/scalable/apps/${APP_ID}.svg"
}
EOF

cat > "$DIST/${APP_ID}.json" <<EOF
{
  "id": "${APP_ID}",
  "runtime": "org.gnome.Platform",
  "runtime-version": "48",
  "sdk": "org.gnome.Sdk",
  "sdk-extensions": ["org.freedesktop.Sdk.Extension.rust-stable"],
  "command": "${APP_SLUG}",
  "finish-args": [
    "--share=ipc",
    "--socket=fallback-x11",
    "--socket=wayland",
    "--device=dri"
  ],
  "modules": [
    {
      "name": "${APP_SLUG}",
      "buildsystem": "simple",
      "build-options": {
        "append-path": "/usr/lib/sdk/rust-stable/bin"
      },
      "build-commands": [
        "cargo build --release -p ${APP_SLUG}",
        "install -Dm755 target/release/${APP_SLUG} /app/bin/${APP_SLUG}",
        "install -Dm644 data/${APP_ID}.desktop /app/share/applications/${APP_ID}.desktop",
        "install -Dm644 icon/AppIcon.svg /app/share/icons/hicolor/scalable/apps/${APP_ID}.svg"
      ],
      "sources": [{ "type": "dir", "path": ".." }]
    }
  ]
}
EOF

echo "published $TARBALL"
echo "sha256    $SHA"
echo "wrote     $DIST/PKGBUILD and $DIST/${APP_ID}.json"
