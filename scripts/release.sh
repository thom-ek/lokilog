#!/usr/bin/env bash
# Bumps the version everywhere, commits and tags. Does not push.
#   scripts/release.sh 0.2.0
#   git push --follow-tags
set -euo pipefail
cd "$(dirname "$0")/.."

version="${1:-}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "usage: $0 X.Y.Z" >&2
  exit 1
fi
if [[ -n "$(git status --porcelain)" ]]; then
  echo "error: working tree is not clean" >&2
  exit 1
fi
if git rev-parse -q --verify "refs/tags/v$version" >/dev/null; then
  echo "error: tag v$version already exists" >&2
  exit 1
fi

# package.json is the app version (tauri.conf.json points to it).
npm version "$version" --no-git-tag-version >/dev/null

# Keep the crate version in sync (first `version = ` line is [package]).
perl -0pi -e "s/^version = \"[^\"]*\"/version = \"$version\"/m" src-tauri/Cargo.toml
(cd src-tauri && cargo update -p lokilog --offline >/dev/null 2>&1 || cargo metadata --format-version 1 >/dev/null)

git add package.json package-lock.json src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "Release v$version"
git tag -a "v$version" -m "v$version"
echo "Tagged v$version. Release notes preview:"
echo
scripts/release-notes.sh "v$version" | sed 's/^/  /'
echo
echo "Push with: git push --follow-tags"
