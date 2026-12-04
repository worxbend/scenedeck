#!/usr/bin/env bash
# Revalidate the tag, unpack both architectures' transfers into
# release-artifacts/, verify every filename and checksum, and append the
# artifact availability and how to verify an asset to notes/release-notes.md.
#
# Usage: packaging/release/check-transfers.sh
# Environment: BIN_NAME, VERSION, COMMIT, GITHUB_REF_NAME (the tag) and
# GITHUB_REPOSITORY (owner/repo, which signs the provenance).
# Expects transfers/release-{amd64,arm64}.tar and notes/release-notes.md.
set -euo pipefail

: "${BIN_NAME:?BIN_NAME must name the executable}"
: "${VERSION:?VERSION must name the release version}"
: "${COMMIT:?COMMIT must name the released commit}"
: "${GITHUB_REF_NAME:?GITHUB_REF_NAME must name the release tag}"
: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY must name owner/repo}"
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

python3 tools/verify-source.py --commit "${COMMIT}" --tag "${GITHUB_REF_NAME}" --remote
for arch in amd64 arm64; do
  python3 tools/verify-release.py extract --archive "transfers/release-${arch}.tar" \
    --directory release-artifacts --version "${VERSION}" --commit "${COMMIT}" --arch "${arch}"
done
python3 tools/verify-release.py verify --directory release-artifacts \
  --version "${VERSION}" --commit "${COMMIT}" --arch amd64 --arch arm64
test -s notes/release-notes.md
printf '\n### Artifact availability\n' >>notes/release-notes.md
for arch in amd64 arm64; do
  base="${BIN_NAME}-${VERSION}-linux-${arch}"
  flatpak=unavailable
  zsync=unavailable
  if [[ -f "release-artifacts/${base}.flatpak" ]]; then flatpak=included; fi
  if [[ -f "release-artifacts/${base}.AppImage.zsync" ]]; then zsync=included; fi
  printf -- '- %s: executable, tarball, AppImage and CycloneDX SBOM; Flatpak: %s; zsync: %s.\n' \
    "${arch}" "${flatpak}" "${zsync}" >>notes/release-notes.md
done
printf '\nEvery asset has signed build provenance. Check a download with %s.\n' \
  "\`gh attestation verify FILE --repo ${GITHUB_REPOSITORY}\`" >>notes/release-notes.md
