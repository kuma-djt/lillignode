#!/bin/bash
# Checks the latest published release with no sign-in, as a stranger would find it. Changes nothing.
# Needs a checkout with its whole history and tags. Prints each thing it found, and stops at the
# first that is wrong. RELEASE_SITE is another address to look at, for trying the script itself.
set -euo pipefail
SITE="${RELEASE_SITE:-https://github.com/kuma-djt/lillignode}"
cd "$(dirname "$0")/.."
fail() { echo "FAILED: $1" >&2; exit 1; }

latest=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$SITE/releases/latest")
tag=${latest##*/}
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "the latest release's tag is '$tag', not one such as v0.5.1"
version=${tag#v}
echo "Latest release: $version"

git merge-base --is-ancestor "$tag" origin/main || fail "$tag is not on main"
git show "$tag:Cargo.toml" | grep -qxF "version = \"$version\"" || fail "Cargo.toml at $tag names another version"
echo "Its tag is on main, and Cargo.toml there says $version"

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
for file in "lillignode-$version-windows-x64.zip" "lillignode-$version-macos-arm64.tar.gz" "lillignode-$version-macos-x64.tar.gz"; do
  for name in "$file" "$file.sha256"; do
    curl -fsSL -o "$dir/$name" "$SITE/releases/download/$tag/$name" || fail "$name cannot be downloaded"
  done
  python3 scripts/check-release-archive.py "$dir/$file" "$dir/$file.sha256"
done
echo "The release is there, and its files are whole."
