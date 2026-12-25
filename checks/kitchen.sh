#!/bin/sh
# Runs the pull request gate, from a fixed commit of the repository that holds it, so a change there
# changes nothing here until PIN is moved. Its settings are in gate.toml. Needs Python 3.11 or later.
#
#   sh checks/kitchen.sh --body body.md --base origin/next-0.5     before a push
#   sh checks/kitchen.sh --ready 12 --repo kuma-djt/lillignode     can pull request 12 merge now?
set -eu
PIN=a9b82026911f5e95ca14fd64fc9f9caf5b3d2166
ROOT=$(cd "$(dirname "$0")/.." && pwd)
KIT="$ROOT/target/kitchen-$PIN"
if [ ! -f "$KIT/kitchen/gate.py" ]; then
  rm -rf "$KIT"
  git init -q "$KIT"
  git -C "$KIT" fetch -q --depth 1 https://github.com/kuma-djt/agent-skills "$PIN"
  git -C "$KIT" checkout -q FETCH_HEAD
fi
# Windows has a python3 that only opens its store, so each name is tried before it is used.
for PYTHON in python3 python; do
  if "$PYTHON" -c "import tomllib" 2>/dev/null; then
    cd "$ROOT"
    exec "$PYTHON" "$KIT/kitchen/gate.py" "$@"
  fi
done
echo "The gate needs Python 3.11 or later. Nothing was checked." >&2
exit 1
