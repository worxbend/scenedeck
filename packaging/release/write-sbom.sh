#!/usr/bin/env bash
# Write $BIN_NAME-$VERSION-linux-$ARTIFACT_ARCH.cdx.json in the repository
# root: a CycloneDX 1.5 SBOM of the crates the default-feature release binary
# builds on this host's target, at the versions Cargo.lock pins.
# Dev-dependencies stay out.
#
# Usage: packaging/release/write-sbom.sh
# Environment: BIN_NAME, VERSION, ARTIFACT_ARCH and RUNNER_TEMP (where the
# pinned cargo-cyclonedx is installed). Needs cargo. Run it before
# packaging/flatpak/build-bundle.sh: the vendored-source .cargo/config.toml
# that script writes would also redirect this cargo install.
set -euo pipefail

readonly CARGO_CYCLONEDX_VERSION=0.5.10
: "${BIN_NAME:?BIN_NAME must name the executable}"
: "${VERSION:?VERSION must name the release version}"
: "${ARTIFACT_ARCH:?ARTIFACT_ARCH must be amd64 or arm64}"
: "${RUNNER_TEMP:?RUNNER_TEMP must name a scratch directory}"
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

tools="${RUNNER_TEMP}/cargo-cyclonedx-${CARGO_CYCLONEDX_VERSION}"
cargo install cargo-cyclonedx --version "${CARGO_CYCLONEDX_VERSION}" --locked --root "${tools}"
# --override-filename appends only the format, so the name carries .cdx itself.
PATH="${tools}/bin:${PATH}" cargo cyclonedx --format json --spec-version 1.5 \
  --override-filename "${BIN_NAME}-${VERSION}-linux-${ARTIFACT_ARCH}.cdx"
