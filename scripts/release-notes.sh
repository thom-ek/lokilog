#!/usr/bin/env bash
# Prints release notes (Markdown) for a tag, built from the commits since the previous tag.
#   scripts/release-notes.sh v0.2.0            # preview locally
#   scripts/release-notes.sh v0.2.0 owner/repo # CI passes the repository for the compare link
#
# Commit subjects follow Conventional Commits (https://www.conventionalcommits.org):
#   feat: …  fix: …  perf: …  docs: …  refactor|test|ci|build|chore|style|revert: …
#   optional scope `fix(table): …`, `!` or a `BREAKING CHANGE:` footer for breaking changes,
#   scope `deps` (Dependabot) for dependency updates.
# Subjects without a type are listed under "Other changes".
#
# A stable tag is compared with the previous stable tag (pre-releases are folded in);
# a pre-release tag with the previous tag of any kind.
# Version-bump commits and merge commits are left out.
set -euo pipefail
cd "$(dirname "$0")/.."

tag="${1:?usage: $0 vX.Y.Z [owner/repo]}"
repo="${2:-}"
if [[ -z "$repo" ]]; then
  repo=$(git remote get-url origin 2>/dev/null | sed -E 's#^(git@[^:]+:|https?://[^/]+/)##; s#\.git$##' || true)
fi
if ! git rev-parse -q --verify "$tag^{commit}" >/dev/null; then
  echo "error: unknown tag $tag" >&2
  exit 1
fi

exclude=()
[[ "$tag" == *-* ]] || exclude=(--exclude '*-*')
prev=$(git describe --tags --abbrev=0 ${exclude[@]+"${exclude[@]}"} "$tag^" 2>/dev/null || true)
range="${prev:+$prev..}$tag"

# Section order and titles; entries are collected as "key<TAB>line" (bash 3.2 has no maps).
sections=(breaking feat fix perf docs deps other maint)
title() {
  case "$1" in
    breaking) echo "⚠️ Breaking changes" ;;
    feat) echo "Features" ;;
    fix) echo "Fixes" ;;
    perf) echo "Performance" ;;
    docs) echo "Documentation" ;;
    deps) echo "Dependencies" ;;
    other) echo "Other changes" ;;
    maint) echo "Maintenance" ;;
  esac
}

conventional='^([a-z]+)(\(([^)]*)\))?(!)?:[[:space:]]+(.+)$'
entries=()
while IFS=$'\x1f' read -r -d $'\x1e' sha author subject body; do
  sha="${sha#$'\n'}"
  case "$subject" in
    "Release v"* | "chore(release):"* | "Bump version to "*) continue ;;
  esac

  key=other scope="" desc="$subject" breaking=""
  if [[ "$subject" =~ $conventional ]]; then
    type="${BASH_REMATCH[1]}" scope="${BASH_REMATCH[3]}" breaking="${BASH_REMATCH[4]}" desc="${BASH_REMATCH[5]}"
    case "$type" in
      feat | fix | perf | docs) key="$type" ;;
      deps) key=deps ;;
      refactor | test | ci | build | chore | style | revert) key=maint ;;
      *) key=other scope="" desc="$subject" breaking="" ;; # unknown type: keep the subject as written
    esac
    [[ "$scope" == deps* ]] && key=deps
  fi
  [[ "$author" == dependabot* ]] && key=deps
  [[ "$body" == *"BREAKING CHANGE:"* || "$body" == *"BREAKING-CHANGE:"* ]] && breaking="!"
  [[ -n "$breaking" ]] && key=breaking

  first="${desc:0:1}"
  [[ "$key" == other ]] || first=$(printf %s "$first" | tr '[:lower:]' '[:upper:]')
  line="- ${scope:+**$scope:** }$first${desc:1}"
  [[ "$key" == deps ]] && line="- $first${desc:1}"
  # Squash-merged PRs end with "(#N)", which GitHub links; other commits get their hash.
  [[ "$subject" =~ \(#[0-9]+\)$ ]] || line+=" ($sha)"
  entries+=("$key"$'\t'"$line")
done < <(git log --no-merges --reverse --format='%h%x1f%an%x1f%s%x1f%b%x1e' "$range")

for key in "${sections[@]}"; do
  lines=()
  for e in ${entries[@]+"${entries[@]}"}; do
    [[ "${e%%$'\t'*}" == "$key" ]] && lines+=("${e#*$'\t'}")
  done
  ((${#lines[@]})) || continue
  echo "## $(title "$key")"
  echo
  printf '%s\n' "${lines[@]}"
  echo
done
if ((${#entries[@]} == 0)); then
  echo "No changes since $prev."
  echo
fi
if [[ -n "$prev" && -n "$repo" ]]; then
  echo "**Full changelog:** https://github.com/$repo/compare/$prev...$tag"
fi
