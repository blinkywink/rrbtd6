#!/usr/bin/env bash
# Publish HEAD to the public GitHub repository as one new commit on its own history.
# The private history stays local; paths in tools/public_exclude.txt are left out.
# The working tree and index are not touched (a temporary index is used).
# Usage: sh tools/publish.sh [message]
set -euo pipefail
cd "$(dirname "$0")/.."
# The website's progress section first: recording counts and the last regression results
# (website/count_progress.py, progress_history.py, build_progress.py), committed on their own when they changed.
if [ -f website/count_progress.py ] && command -v python >/dev/null 2>&1; then
  # Recording names from the Mac (the recordings live there only).
  ssh -o ConnectTimeout=10 -i "$HOME/.ssh/verity_mac" evan@10.1.10.221 "cd rrbtd6-regress/research/dumps/recordings && ls *.rec; ls pending/*/*.rec; ls pending/*/*.rec.gz | sed 's/\.gz\$//'" > website/recordings_list.txt.new 2>/dev/null && [ -s website/recordings_list.txt.new ] && mv website/recordings_list.txt.new website/recordings_list.txt
  rm -f website/recordings_list.txt.new
  python -I website/count_progress.py >/dev/null && python -I website/progress_history.py >/dev/null && python -I website/build_progress.py >/dev/null || echo "publish: website progress not updated"
  progress_files="website/progress.json website/progress_history.json website/public/index.html website/public/progress/index.html website/public/progress/sets/index.html website/regression_last.txt"
  # shellcheck disable=SC2086 # (a list of paths without spaces)
  if ! git diff --quiet -- $progress_files 2>/dev/null || [ -n "$(git ls-files --others --exclude-standard -- $progress_files)" ]; then
    git add -- $progress_files
    git commit -q -m "Website: progress update" -- $progress_files && echo "publish: website progress updated"
  fi
fi
REMOTE="${RRBTD6_PUBLIC_REMOTE:-public}"
REF=refs/public/main
NAME="blinkywink"
EMAIL="168236311+blinkywink@users.noreply.github.com"

index="$(mktemp)"
trap 'rm -f "$index"' EXIT
export GIT_INDEX_FILE="$index"
git read-tree HEAD
grep -v -e '^#' -e '^[[:space:]]*$' tools/public_exclude.txt | while read -r path; do
  git rm --cached -r -q --ignore-unmatch -- "$path"
done
tree="$(git write-tree)"
unset GIT_INDEX_FILE

git fetch -q "$REMOTE" "+refs/heads/main:$REF" 2>/dev/null || true
parent="$(git rev-parse -q --verify "$REF" || true)"
if [ -n "$parent" ] && [ "$(git rev-parse "$parent^{tree}")" = "$tree" ]; then
  echo "public repo already up to date"; exit 0
fi
message="${1:-Update from $(git rev-parse --short HEAD)}"
commit="$(GIT_AUTHOR_NAME="$NAME" GIT_AUTHOR_EMAIL="$EMAIL" GIT_COMMITTER_NAME="$NAME" GIT_COMMITTER_EMAIL="$EMAIL" \
  git commit-tree "$tree" ${parent:+-p "$parent"} -m "$message")"
git update-ref "$REF" "$commit"
git push "$REMOTE" "$REF:refs/heads/main"
echo "published $commit"
