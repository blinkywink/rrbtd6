#!/bin/sh
# Save a verified step so another session can continue from it (see docs/dev/HANDOFF.md).
#
#   sh tools/checkpoint.sh "Wizard 0-0-5: undead spawn on the First segment list" renderer/src/game.rs docs/dev/research/towers/wizard.md
#
# Commits only the paths given (new files included), never another session's work in the shared
# checkout. docs/dev/HANDOFF.md is added when it has changes, since the step's one-line status goes
# there. Publishing is separate and once per batch: `sh tools/publish.sh` (or --publish here).
set -e
cd "$(dirname "$0")/.."
msg="${1:?usage: sh tools/checkpoint.sh \"what changed\" <paths...> [--publish]}"
shift
publish=0; paths=""
for p in "$@"; do
  if [ "$p" = "--publish" ]; then publish=1; else paths="$paths $p"; fi
done
[ -n "$paths" ] || { echo "checkpoint: name the paths to commit (only your own work)"; exit 2; }
git diff --quiet -- docs/dev/HANDOFF.md || paths="$paths docs/dev/HANDOFF.md"
# shellcheck disable=SC2086
git add -- $paths
# shellcheck disable=SC2086
if git diff --cached --quiet -- $paths; then
  echo "checkpoint: nothing to commit"
  exit 0
fi
# shellcheck disable=SC2086
git commit -q -m "$msg" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>" -- $paths
git log --oneline -1
if [ "$publish" = 1 ]; then sh tools/publish.sh 2>&1 | tail -1; else echo "checkpoint: not published (sh tools/publish.sh once per batch)"; fi
