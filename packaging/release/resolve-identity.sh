#!/usr/bin/env bash
# Validate the Cargo and AppStream versions against the checked-out commit
# and, for a tag run, the tag and its copy on origin. Prints the version= and
# commit= lines the release jobs read from $GITHUB_OUTPUT.
#
# Usage: packaging/release/resolve-identity.sh >>"$GITHUB_OUTPUT"
# Environment: GITHUB_SHA, GITHUB_REF_TYPE and, for a tag, GITHUB_REF_NAME.
set -euo pipefail

: "${GITHUB_SHA:?GITHUB_SHA must name the commit under release}"
: "${GITHUB_REF_TYPE:?GITHUB_REF_TYPE must be branch or tag}"
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

args=(--commit "${GITHUB_SHA}")
if [[ "${GITHUB_REF_TYPE}" == tag ]]; then
  args+=(--tag "${GITHUB_REF_NAME:?GITHUB_REF_NAME must name the tag}" --remote)
fi
python3 tools/verify-source.py "${args[@]}"
