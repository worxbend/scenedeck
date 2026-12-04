#!/usr/bin/env bash
# Stage the installed file tree under ROOT/usr: the executable, desktop entry,
# AppStream metainfo and both icon sizes. The release tarball and the AppImage
# AppDir ship this same tree.
#
# Usage: packaging/linux/stage-tree.sh ROOT
# Environment: APP_ID, BIN_NAME. Needs target/release/$BIN_NAME and rsvg-convert.
set -euo pipefail

if (($# != 1)); then
  printf 'usage: %s ROOT\n' "$0" >&2
  exit 2
fi
: "${APP_ID:?APP_ID must name the application id}"
: "${BIN_NAME:?BIN_NAME must name the executable}"
root="$(realpath -m -- "$1")"
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

share="${root}/usr/share"
install -Dm755 "target/release/${BIN_NAME}" "${root}/usr/bin/${BIN_NAME}"
install -Dm644 "data/${APP_ID}.desktop" "${share}/applications/${APP_ID}.desktop"
install -Dm644 "data/${APP_ID}.metainfo.xml" "${share}/metainfo/${APP_ID}.metainfo.xml"
install -Dm644 "assets/${APP_ID}.svg" "${share}/icons/hicolor/scalable/apps/${APP_ID}.svg"
png="$(mktemp)"
trap 'rm -f -- "${png}"' EXIT
rsvg-convert -w 256 -h 256 "assets/${APP_ID}.svg" -o "${png}"
install -Dm644 "${png}" "${share}/icons/hicolor/256x256/apps/${APP_ID}.png"
