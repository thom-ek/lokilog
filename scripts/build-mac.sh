#!/usr/bin/env bash
# Signed local macOS build (.app + .dmg).
# The signing identity is read from .env.local (git-ignored); see .env.example.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ -f .env.local ]]; then
  set -a
  # shellcheck disable=SC1091
  . ./.env.local
  set +a
fi

if [[ -z "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  echo "error: APPLE_SIGNING_IDENTITY is not set." >&2
  echo "Copy .env.example to .env.local and set it (list identities: security find-identity -v -p codesigning)." >&2
  exit 1
fi
export APPLE_SIGNING_IDENTITY

# CI=true skips the Finder/AppleScript DMG layout step, which often fails with "resource busy".
CI=true exec npx tauri build --bundles app,dmg "$@"
