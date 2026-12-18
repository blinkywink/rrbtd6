#!/bin/bash
# Runs on the owner's Mac (tools/rec/auto_regress.py starts it over ssh; ~/rrbtd6-58 is the tree).
# Replays every recording in the manifest that has no result yet (or whose size changed) and keeps one
# result per recording in website/rec_results.tsv: "<relative path>\t<size>\t<MATCH|DIFF|NONE>".
# The file is rewritten after every batch, so the PC can read progress while a long run goes on.
#   bash tools/rec/rec_runner.sh <manifest>     manifest: lines "<relative path>\t<size>"
#   RERUN_ALL=1 re-runs everything in the manifest; RRBTD6_JOBS (default 6) replays at a time.
set -u
cd "$(dirname "$0")/../.." || exit 1
ROOT=$(pwd)
REC="$ROOT/research/dumps/recordings"
DB="$ROOT/website/rec_results.tsv"
MAN="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
LOCK="$ROOT/website/.rec_runner.lock"
mkdir -p "$ROOT/website"
if ! mkdir "$LOCK" 2>/dev/null; then
  owner=$(cat "$LOCK/pid" 2>/dev/null || true)
  if [ -n "$owner" ] && kill -0 "$owner" 2>/dev/null; then echo "rec_runner: already running ($owner)"; exit 0; fi
  rm -rf "$LOCK"; mkdir "$LOCK" || exit 1
fi
echo $$ > "$LOCK/pid"
T=$(mktemp -d)
trap 'rm -rf "$T" "$LOCK"' EXIT
touch "$DB"
if [ -n "${RERUN_ALL:-}" ]; then cut -f1 "$MAN" > "$T/todo"; else
  awk -F'\t' -v dbf="$DB" 'FILENAME==dbf{db[$1]=$2; next} (!($1 in db) || db[$1]!=$2){print $1}' "$DB" "$MAN" > "$T/todo"
fi
echo "rec_runner: $(wc -l < "$T/todo" | tr -d ' ') recordings to replay ($(date +%H:%M))"
[ -s "$T/todo" ] || exit 0
cd "$ROOT/renderer"
export PATH="$HOME/.cargo/bin:$PATH"
# The game's test program, picked from cargo's build messages (see tools/rec/pick_test_exe.py).
PY=python3; python3 -c '' >/dev/null 2>&1 || PY=python
EXE=$(CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=268435456 \
  CARGO_TARGET_DIR=../target/check-lite cargo test -j 4 -p btd6-game --release --no-run --message-format=json 2>/dev/null \
  | "$PY" ../tools/rec/pick_test_exe.py)
if [ -z "$EXE" ]; then echo "rec_runner: the test build failed"; exit 1; fi
echo "rec_runner: built $(date +%H:%M)"
split -l 200 "$T/todo" "$T/batch."
for b in "$T"/batch.*; do
  mkdir -p "$T/out"; rm -f "$T/out/"*
  seq 1 "$(wc -l < "$b" | tr -d ' ')" > "$T/idx"
  xargs -P "${RRBTD6_JOBS:-6}" -I{} bash -c '
    rel=$(sed -n "${1}p" "$2")
    RUST_MIN_STACK=268435456 RRBTD6_REC="$3/$rel" "$4" compare_recording --ignored --nocapture 2>&1       | grep -E "^(MATCH|DIFF)|^error|memory allocation" | head -1 > "$5/out/$1"' _ {} "$b" "$REC" "$EXE" "$T" < "$T/idx"
  : > "$T/new"; i=0
  while read -r rel; do
    i=$((i+1))
    line=$(cat "$T/out/$i" 2>/dev/null)
    case "$line" in MATCH*) st=MATCH;; DIFF*) st=DIFF;; *) st=NONE;; esac
    size=$(awk -F'	' -v r="$rel" '$1==r{print $2; exit}' "$MAN")
    printf '%s	%s	%s
' "$rel" "$size" "$st" >> "$T/new"
  done < "$b"
  cut -f1 "$T/new" > "$T/newkeys"
  awk -F'\t' 'NR==FNR{k[$1]=1; next} !($1 in k)' "$T/newkeys" "$DB" > "$T/db.new"
  cat "$T/new" >> "$T/db.new"
  mv "$T/db.new" "$DB"
  echo "rec_runner: $(wc -l < "$DB" | tr -d ' ') results ($(date +%H:%M))"
done
echo "rec_runner: done $(date +%H:%M)"
