#!/usr/bin/env bash
# Upload release-artifacts/ as a new draft release, download every asset back
# and verify it byte for byte, recheck the tag, then publish the draft. The
# release never becomes latest here; tools/promote-latest.py decides that.
#
# Usage: packaging/release/publish-draft.sh
# Environment: VERSION, COMMIT, GITHUB_REF_NAME, GITHUB_REPOSITORY, GH_TOKEN
# and RUNNER_TEMP. Expects release-artifacts/ and notes/release-notes.md.
set -euo pipefail

: "${VERSION:?VERSION must name the release version}"
: "${COMMIT:?COMMIT must name the released commit}"
: "${GITHUB_REF_NAME:?GITHUB_REF_NAME must name the release tag}"
: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY must name owner/repo}"
: "${GH_TOKEN:?GH_TOKEN must hold a token that can write releases}"
: "${RUNNER_TEMP:?RUNNER_TEMP must name a scratch directory}"
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."

# No clobber/reuse: an existing draft or published release must fail.
gh release create "${GITHUB_REF_NAME}" --repo "${GITHUB_REPOSITORY}" \
  --verify-tag --target "${COMMIT}" --draft --prerelease=false --latest=false --title "${GITHUB_REF_NAME}" \
  --notes-file notes/release-notes.md release-artifacts/*
readback="$(mktemp -d "${RUNNER_TEMP}/release-readback.XXXXXX")"
gh release download "${GITHUB_REF_NAME}" --repo "${GITHUB_REPOSITORY}" --dir "${readback}"
python3 tools/verify-release.py verify --downloaded --directory "${readback}" \
  --version "${VERSION}" --commit "${COMMIT}" --arch amd64 --arch arm64
diff -qr release-artifacts "${readback}"
python3 tools/verify-source.py --commit "${COMMIT}" --tag "${GITHUB_REF_NAME}" --remote
gh release edit "${GITHUB_REF_NAME}" --repo "${GITHUB_REPOSITORY}" --draft=false --latest=false
gh release view "${GITHUB_REF_NAME}" --repo "${GITHUB_REPOSITORY}" --json tagName,isDraft |
  python3 -c 'import json,os,sys; r=json.load(sys.stdin); assert r["tagName"] == os.environ["GITHUB_REF_NAME"] and r["isDraft"] is False'
