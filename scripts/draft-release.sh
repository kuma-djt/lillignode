#!/bin/bash
# Makes the draft release for the version in Cargo.toml, or brings the draft already there up to
# date: the archives in dist, and the notes in docs/releases/<version>.md with each file's hash at
# the end. It never publishes, and it stops if the version is already out. Run by release.yml.
set -euo pipefail
cd "$(dirname "$0")/.."
fail() { echo "FAILED: $1 No draft was made or changed." >&2; exit 1; }

node checks/gate.mjs release || fail "This version is not ready to release."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
files=("dist/lillignode-$version-windows-x64.zip" "dist/lillignode-$version-macos-arm64.tar.gz" "dist/lillignode-$version-macos-x64.tar.gz")
for file in "${files[@]}"; do
  (cd dist && sha256sum --check --quiet "${file#dist/}.sha256") || fail "$file is missing or does not match its .sha256."
done

notes=$(mktemp)
{
  cat "docs/releases/$version.md"
  printf '\nSHA-256 (also in each attached `.sha256` file):\n\n```\n'
  cat "${files[@]/%/.sha256}"
  printf '```\n'
} > "$notes"

repo=${GITHUB_REPOSITORY:?}
drafts=$(gh api "repos/$repo/releases?per_page=100" --jq "[.[] | select(.tag_name == \"v$version\")] | length")
if [ "$drafts" = 0 ]; then
  gh release create "v$version" --repo "$repo" --draft --target "${GITHUB_SHA:?}" --title "Lillignode $version" --notes-file "$notes" "${files[@]}" "${files[@]/%/.sha256}"
else
  gh release edit "v$version" --repo "$repo" --draft --target "${GITHUB_SHA:?}" --title "Lillignode $version" --notes-file "$notes"
  gh release upload "v$version" --repo "$repo" --clobber "${files[@]}" "${files[@]/%/.sha256}"
fi
echo "The draft for $version is ready to read and publish."
