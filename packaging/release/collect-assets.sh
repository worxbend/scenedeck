#!/usr/bin/env bash
# Move one architecture's built assets into release-assets/, write their
# manifest and checksums with tools/verify-release.py, and pack them into
# release-$ARTIFACT_ARCH.tar for the publish job.
#
# Usage: packaging/release/collect-assets.sh
# Environment: BIN_NAME, VERSION, COMMIT and ARTIFACT_ARCH. Expects the
# executable, tarball, AppImage, Flatpak bundle and CycloneDX SBOM in the
# repository root.
set -euo pipefail

: "${BIN_NAME:?BIN_NAME must name the executable}"
: "${VERSION:?VERSION must name the release version}"
: "${COMMIT:?COMMIT must name the released commit}"
: "${ARTIFACT_ARCH:?ARTIFACT_ARCH must be amd64 or arm64}"
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

base="${BIN_NAME}-${VERSION}-linux-${ARTIFACT_ARCH}"
mkdir release-assets
args=()
mv "${base}" "${base}.tar.gz" "${base}.AppImage" "${base}.flatpak" "${base}.cdx.json" release-assets/
if [[ -e "${base}.AppImage.zsync" ]]; then
  mv "${base}.AppImage.zsync" release-assets/
  args+=(--zsync)
fi
python3 tools/verify-release.py create --directory release-assets \
  --version "${VERSION}" --commit "${COMMIT}" --arch "${ARTIFACT_ARCH}" --flatpak "${args[@]}"
# GitHub artifact ZIPs reset file modes. Transfer a tar to retain them.
(cd release-assets && tar -cf "../release-${ARTIFACT_ARCH}.tar" -- *)
