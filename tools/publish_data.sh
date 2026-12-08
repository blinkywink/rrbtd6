#!/bin/sh
# Owner only. The installed RustTD6 (default folder) must be up to date with this checkout's tools
# (checked): the pack's art list is taken from it. Build the hosted numbers pack from this checkout's local_extracted (limited to the
# files a real install has), upload it as a release (data-<sha12>, kept by release.yml's cleanup) and
# point tools/hosted_data.json at it. Commit hosted_data.json afterwards; installs fetch it at setup.
#   sh tools/publish_data.sh [<installed local_extracted>]
set -e
cd "$(dirname "$0")/.."
PY="${LOCALAPPDATA:-}/RustTD6/python/python.exe"; [ -x "$PY" ] || PY=python3
LIKE="${1:-${LOCALAPPDATA:-$HOME}/RustTD6/local_extracted}"
# The art list comes from that install: it must be what these tools make.
"$PY" -I tools/data_pack.py check-install "$LIKE"
BTD6=$(sed -n 's/.*"version": *"\([0-9.]*\)".*/\1/p' "$LIKE/game_version.json" | head -1)
OUT="${TMPDIR:-${TEMP:-/tmp}}/rrbtd6-data.tar.zst"
SHA=$("$PY" -I tools/data_pack.py build local_extracted "$OUT" "$LIKE" | sed -n 's/.*sha256 \([0-9a-f]*\)$/\1/p')
TAG="data-$(echo "$SHA" | cut -c1-12)"; NAME="rrbtd6-data-$BTD6.tar.zst"
cp "$OUT" "$(dirname "$OUT")/$NAME"
gh release view "$TAG" -R blinkywink/rrbtd6 >/dev/null 2>&1 || gh release create "$TAG" "$(dirname "$OUT")/$NAME" \
  -R blinkywink/rrbtd6 --title "Game data $BTD6 ($TAG)" --notes "RustTD6's game data (numbers, text, layouts; no art) for BTD6 $BTD6. Setup downloads it." --latest=false
TOOLS=$("$PY" -I tools/data_pack.py tools)
printf '{"tag": "%s", "name": "%s", "sha256": "%s", "btd6": "%s", "tools": "%s"}\n' "$TAG" "$NAME" "$SHA" "$BTD6" "$TOOLS" > tools/hosted_data.json
cat tools/hosted_data.json
