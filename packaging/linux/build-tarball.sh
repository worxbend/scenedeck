#!/usr/bin/env bash
# Write the standalone executable $BIN_NAME-$VERSION-linux-$ARTIFACT_ARCH and
# its release tarball in the repository root. The tarball ships the tree
# packaging/linux/stage-tree.sh stages under dist/.
#
# Usage: packaging/linux/build-tarball.sh
# Environment: APP_ID, BIN_NAME, VERSION and ARTIFACT_ARCH. Needs
# target/release/$BIN_NAME and rsvg-convert.
set -euo pipefail

: "${BIN_NAME:?BIN_NAME must name the executable}"
: "${VERSION:?VERSION must name the release version}"
: "${ARTIFACT_ARCH:?ARTIFACT_ARCH must be amd64 or arm64}"
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

package="${BIN_NAME}-${VERSION}-linux-${ARTIFACT_ARCH}"
install -Dm755 "target/release/${BIN_NAME}" "${package}"
packaging/linux/stage-tree.sh "dist/${package}"
tar -czf "${package}.tar.gz" -C dist "${package}"
