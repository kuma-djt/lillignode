#!/bin/sh
# Builds the macOS release archive for Lillignode, for the Mac it runs on
# (Apple silicon or Intel).
#
#   sh scripts/package-macos.sh
#
# Makes dist/lillignode-<version>-macos-<arm64|x64>/ holding the program,
# README.md, LICENSE, NOTICE and TRADEMARKS.md; packs that folder into
# dist/lillignode-<version>-macos-<arch>.tar.gz, which unpacks into one
# folder; and writes the archive's SHA-256 beside it, in the form
# `shasum -a 256 -c` reads.
#
# It refuses to pack a program that names this machine's home folder, the
# repository's folder or the user name, and it packs every file as owned by
# no one in particular, so the archive does not carry the builder's name.
# The program is not signed beyond the ad-hoc signature the linker gives
# every Apple silicon program.
set -eu

repo=$(cd "$(dirname "$0")/.." && pwd)
dist="$repo/dist"

if [ "$(uname -s)" != "Darwin" ]; then
  echo "This script packs the macOS build, and this machine is $(uname -s). Nothing was packed." >&2
  exit 1
fi
case "$(uname -m)" in
  arm64)  arch=arm64 ;;
  x86_64) arch=x64 ;;
  *) echo "This Mac reports $(uname -m), which is not packed. Nothing was packed." >&2; exit 1 ;;
esac

# Rust writes the source paths of its dependencies into the program, for its
# panic messages. They are rewritten to short neutral names. The flags are
# joined with the unit separator so a path with spaces stays in one piece.
cargo_home=${CARGO_HOME:-$HOME/.cargo}
rustup_home=${RUSTUP_HOME:-$HOME/.rustup}
sep=$(printf '\037')
CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$cargo_home=cargo${sep}--remap-path-prefix=$rustup_home=rustup${sep}--remap-path-prefix=$repo=lillignode${sep}--remap-path-prefix=$HOME=home"
export CARGO_ENCODED_RUSTFLAGS

echo "Building lillignode (cargo build --release --locked)"
(cd "$repo" && cargo build --release --locked)
unset CARGO_ENCODED_RUSTFLAGS
program="$repo/target/release/lillignode"

# Checked, not assumed: the program must not name this machine's folders.
user=$(id -un)
for local in "$HOME" "$repo" "/Users/$user"; do
  if LC_ALL=C grep -a -q -F -- "$local" "$program"; then
    echo "The built program still contains a path from this machine ($local). Nothing was packed." >&2
    exit 1
  fi
done

throwaway=$(mktemp -d)
trap 'rm -rf "$throwaway"' EXIT
said=$(LILLIGNODE_STATE_DIR="$throwaway/state" "$program" --version)
version=${said#Lillignode }
case "$version" in
  [0-9]*.[0-9]*.[0-9]*) ;;
  *) echo "The program did not report its version. It said: $said" >&2; exit 1 ;;
esac

name="lillignode-$version-macos-$arch"
staging="$throwaway/$name"
mkdir -p "$staging"
cp "$program" "$staging/lillignode"
for f in README.md LICENSE NOTICE TRADEMARKS.md; do
  [ -s "$repo/$f" ] || { echo "A file that must ship is missing or empty: $f" >&2; exit 1; }
  cp "$repo/$f" "$staging/$f"
done
chmod 755 "$staging/lillignode"
chmod 644 "$staging/README.md" "$staging/LICENSE" "$staging/NOTICE" "$staging/TRADEMARKS.md"

mkdir -p "$dist"
rm -rf "${dist:?}/$name" "$dist/$name.tar.gz" "$dist/$name.tar.gz.sha256"
# No ._ files, and no owner's name in the archive.
COPYFILE_DISABLE=1 tar -czf "$dist/$name.tar.gz" --uid 0 --gid 0 --uname "" --gname "" -C "$throwaway" "$name"
mv "$staging" "$dist/$name"
(cd "$dist" && shasum -a 256 "$name.tar.gz" > "$name.tar.gz.sha256")

echo ""
echo "Archive: $dist/$name.tar.gz"
cat "$dist/$name.tar.gz.sha256"
tar -tvzf "$dist/$name.tar.gz"
echo "Lillignode $version packed for macOS ($arch)."
