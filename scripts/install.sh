#!/bin/sh
# Installs Lillignode for this Mac user, from its GitHub release:
#
#   curl -fsSL https://raw.githubusercontent.com/kuma-djt/lillignode/main/scripts/install.sh | sh
#
# 1. Downloads the release archive for this Mac and its .sha256 file.
# 2. Stops, installing nothing, unless the archive's SHA-256 matches.
# 3. Puts the program in ~/.lillignode, and links it from ~/.local/bin.
# No password, no admin prompt. Your PATH, your shell settings and your
# agents' settings are left as they are. Lillignode itself connects to
# nothing on the internet.
#
# LILLIGNODE_VERSION=0.4.0 installs that version instead of the latest.
# LILLIGNODE_DOWNLOAD_BASE=<address> fetches the files from there instead of
# the GitHub release (for testing; LILLIGNODE_VERSION is then needed).
set -eu

if [ "$(uname -s)" != "Darwin" ]; then
  echo "This installer is for macOS. There is no Linux build yet. Nothing was installed." >&2
  exit 1
fi
case "$(uname -m)" in
  arm64)  ARCH=arm64 ;;
  x86_64) ARCH=x64 ;;
  *) echo "This Mac's processor ($(uname -m)) is not one Lillignode is built for. Nothing was installed." >&2; exit 1 ;;
esac

REPO="kuma-djt/lillignode"
VERSION="${LILLIGNODE_VERSION:-}"
if [ -z "$VERSION" ]; then
  # The latest release's page redirects to its tag; the tag names the version.
  LATEST="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest")"
  VERSION="${LATEST##*/v}"
fi
VERSION="${VERSION#v}"
case "$VERSION" in
  [0-9]*.[0-9]*.[0-9]*) ;;
  *) echo "Could not tell which version is the latest release. Nothing was installed." >&2; exit 1 ;;
esac
BASE="${LILLIGNODE_DOWNLOAD_BASE:-https://github.com/$REPO/releases/download/v$VERSION}"
NAME="lillignode-$VERSION-macos-$ARCH"
FILE="$NAME.tar.gz"

DEST="$HOME/.lillignode"
BIN="$HOME/.local/bin"
if [ -e "$DEST" ] && [ ! -f "$DEST/lillignode" ]; then
  echo "$DEST is there but does not hold Lillignode. Nothing was installed; move it aside first." >&2
  exit 1
fi
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "Downloading $FILE"
curl -fsSL "$BASE/$FILE" -o "$TMP/$FILE"
curl -fsSL "$BASE/$FILE.sha256" -o "$TMP/$FILE.sha256"

WANT="$(cut -d ' ' -f 1 "$TMP/$FILE.sha256" | tr 'A-F' 'a-f')"
GOT="$(shasum -a 256 "$TMP/$FILE" | cut -d ' ' -f 1)"
if [ -z "$WANT" ] || [ "$WANT" != "$GOT" ]; then
  echo "The download's SHA-256 is $GOT, not $WANT as its .sha256 file says. Nothing was installed." >&2
  exit 1
fi
echo "SHA-256 matches: $GOT"

tar -xzf "$TMP/$FILE" -C "$TMP"
if [ ! -f "$TMP/$NAME/lillignode" ]; then
  echo "The archive holds no $NAME/lillignode. Nothing was installed." >&2
  exit 1
fi
rm -rf "$DEST"
mv "$TMP/$NAME" "$DEST"
mkdir -p "$BIN"
ln -sf "$DEST/lillignode" "$BIN/lillignode"

echo ""
echo "Installed Lillignode $VERSION:"
echo "  the program and its licences  $DEST"
echo "  the lillignode command        $BIN/lillignode (a link)"
case ":$PATH:" in
  *":$BIN:"*) echo "Run it: lillignode" ;;
  *) echo "$BIN is not on your PATH, so run it as: $BIN/lillignode"
     echo "(Or add $BIN to your PATH yourself. This script did not change your shell settings.)" ;;
esac
echo "To remove it (your workspace and settings stay; lillignode --where shows them):"
echo "  rm -rf ~/.lillignode ~/.local/bin/lillignode"
