#!/usr/bin/env bash
# Build $BIN_NAME-$VERSION-linux-$ARTIFACT_ARCH.flatpak in the repository root
# from packaging/flatpak/$APP_ID.yml, offline against vendored crates.
#
# Usage: packaging/flatpak/build-bundle.sh
# Environment: APP_ID, BIN_NAME, VERSION, ARTIFACT_ARCH and RUNNER_TEMP (the
# scratch directory for flatpak-builder state). Needs cargo, flatpak and
# flatpak-builder. Leaves vendor/ and .cargo/config.toml in the checkout.
set -euo pipefail

: "${APP_ID:?APP_ID must name the application id}"
: "${BIN_NAME:?BIN_NAME must name the executable}"
: "${VERSION:?VERSION must name the release version}"
: "${ARTIFACT_ARCH:?ARTIFACT_ARCH must be amd64 or arm64}"
: "${RUNNER_TEMP:?RUNNER_TEMP must name a scratch directory}"
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

mkdir -p .cargo
cargo vendor --locked vendor > .cargo/config.toml
flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak-builder --user --force-clean --install-deps-from=flathub \
  --state-dir="${RUNNER_TEMP}/flatpak-state-${ARTIFACT_ARCH}" \
  --repo="${RUNNER_TEMP}/flatpak-repo-${ARTIFACT_ARCH}" \
  "${RUNNER_TEMP}/flatpak-build-${ARTIFACT_ARCH}" "packaging/flatpak/${APP_ID}.yml"
flatpak build-bundle --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo \
  "${RUNNER_TEMP}/flatpak-repo-${ARTIFACT_ARCH}" \
  "${BIN_NAME}-${VERSION}-linux-${ARTIFACT_ARCH}.flatpak" "${APP_ID}"
