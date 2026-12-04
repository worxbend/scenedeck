#!/usr/bin/env bash
# Build $BIN_NAME-$VERSION-linux-$ARTIFACT_ARCH.AppImage in the repository
# root, plus its .zsync when appimagetool writes one.
#
# Usage: packaging/appimage/build-appimage.sh
# Environment: APP_ID, BIN_NAME, VERSION, ARTIFACT_ARCH (amd64 or arm64) and
# APPIMAGE_ARCH (x86_64 or aarch64). Needs target/release/$BIN_NAME, wget,
# rsvg-convert and FUSE-free AppImage extraction.
set -euo pipefail

: "${APP_ID:?APP_ID must name the application id}"
: "${BIN_NAME:?BIN_NAME must name the executable}"
: "${VERSION:?VERSION must name the release version}"
: "${ARTIFACT_ARCH:?ARTIFACT_ARCH must be amd64 or arm64}"
: "${APPIMAGE_ARCH:?APPIMAGE_ARCH must be x86_64 or aarch64}"
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

appdir="${BIN_NAME}.AppDir"
rm -rf "${appdir}"
packaging/linux/stage-tree.sh "${appdir}"
install -Dm755 packaging/appimage/AppRun "${appdir}/AppRun"

ln -sf "usr/share/applications/${APP_ID}.desktop" "${appdir}/${APP_ID}.desktop"
ln -sf "usr/share/icons/hicolor/256x256/apps/${APP_ID}.png" "${appdir}/${APP_ID}.png"
ln -sf "usr/share/icons/hicolor/256x256/apps/${APP_ID}.png" "${appdir}/.DirIcon"

# Tagged releases, not mutable `continuous` builds (those were replaced
# upstream and broke v0.5.1). Hashes match GitHub's asset digests; if
# a tag's bytes ever change, fail closed rather than trust them.
linuxdeploy_tag=1-alpha-20251107-1
appimagetool_tag=1.9.1
case "${APPIMAGE_ARCH}" in
  x86_64)
    linuxdeploy_sha256=c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
    appimagetool_sha256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    ;;
  aarch64)
    linuxdeploy_sha256=620095110d693282b8ebeb244a95b5e911cf8f65f76c88b4b47d16ae6346fcff
    appimagetool_sha256=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
    ;;
  *)
    echo "no pinned AppImage tools for ${APPIMAGE_ARCH}" >&2
    exit 1
    ;;
esac
wget -q -O "linuxdeploy-${APPIMAGE_ARCH}.AppImage" \
  "https://github.com/linuxdeploy/linuxdeploy/releases/download/${linuxdeploy_tag}/linuxdeploy-${APPIMAGE_ARCH}.AppImage"
wget -q -O "appimagetool-${APPIMAGE_ARCH}.AppImage" \
  "https://github.com/AppImage/appimagetool/releases/download/${appimagetool_tag}/appimagetool-${APPIMAGE_ARCH}.AppImage"
sha256sum --check --strict <<EOF_SUMS
${linuxdeploy_sha256}  linuxdeploy-${APPIMAGE_ARCH}.AppImage
${appimagetool_sha256}  appimagetool-${APPIMAGE_ARCH}.AppImage
EOF_SUMS

chmod +x "linuxdeploy-${APPIMAGE_ARCH}.AppImage" "appimagetool-${APPIMAGE_ARCH}.AppImage"

APPIMAGE_EXTRACT_AND_RUN=1 "./linuxdeploy-${APPIMAGE_ARCH}.AppImage" \
  --appdir "${appdir}" \
  --executable "${appdir}/usr/bin/${BIN_NAME}" \
  --desktop-file "${appdir}/usr/share/applications/${APP_ID}.desktop" \
  --icon-file "${appdir}/usr/share/icons/hicolor/256x256/apps/${APP_ID}.png"

# linuxdeploy writes its own AppRun; ship ours, which sets XDG_DATA_DIRS.
install -Dm755 packaging/appimage/AppRun "${appdir}/AppRun"

update_info="gh-releases-zsync|worxbend|scenedeck|latest|${BIN_NAME}-*-linux-${ARTIFACT_ARCH}.AppImage"

ARCH="${APPIMAGE_ARCH}" APPIMAGE_EXTRACT_AND_RUN=1 "./appimagetool-${APPIMAGE_ARCH}.AppImage" \
  --updateinformation "${update_info}" \
  "${appdir}" \
  "${BIN_NAME}-${VERSION}-linux-${ARTIFACT_ARCH}.AppImage"
