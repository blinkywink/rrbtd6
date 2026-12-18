#!/bin/bash
# Compare recordings against the clone; one line per non-matching recording, then a total.
#
#   sh tools/rec/compare.sh wizard sub          # research/dumps/recordings/pending/<set>/*.rec
#   sh tools/rec/compare.sh --root dart boomerang   # research/dumps/recordings/<prefix>_*.rec
#   sh tools/rec/compare.sh --one pending/wizard/wizard_005.rec   # one recording, full report
#   sh tools/rec/compare.sh --brief wizard sub  # names only: "DIFF <recording>" (no details)
#   RRBTD6_BASELINE=old.txt sh tools/rec/compare.sh wizard   # then only what changed vs an earlier
#       run's saved output: "newly differ" / "newly match" (recordings of this run only)
#
# Builds the test with -j 2, no debug info and 16 codegen units in target/check-lite (sets: once,
# then the recordings run RRBTD6_JOBS at a time, default 12): the
# default profile (thin LTO, 1 codegen unit) runs Windows out of commit memory when other big
# apps are open ("memory allocation ... failed" / STATUS_STACK_BUFFER_OVERRUN).
set -u
cd "$(dirname "$0")/../../renderer"
REC="$(cd .. && pwd)/research/dumps/recordings"
REC_W="$(cygpath -m "$REC" 2>/dev/null || echo "$REC")"
run() {
  CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=268435456 \
    RRBTD6_REC="$1" CARGO_TARGET_DIR=../target/check-lite \
    cargo test -j 2 -p btd6-game --release compare_recording -- --ignored --nocapture 2>&1
}
if [ "${1:-}" = "--one" ]; then
  if [ -n "${RRBTD6_GREP:-}" ]; then   # debug lines instead: RRBTD6_GREP='^DBGRATE rt 4' (flags like DBGRATE=1 from the env)
    run "$REC_W/$2" | grep -E "$RRBTD6_GREP" | head -n "${RRBTD6_GREP_MAX:-80}"
    exit 0
  fi
  run "$REC_W/$2" | grep -E "^(MATCH|DIFF)|^    (first|game  |clone |stats|tower |xp )|^  rt |^  rt [0-9]* clone towerpos|^RNG |^DBGWIND |^DBGAIM |^DBGBT |^  rt [0-9]* clone effects|^error|memory allocation"
  exit 0
fi
# Sets: build once, then run every recording's replay in parallel (RRBTD6_JOBS at a time,
# default 12; each is one single-threaded process), and print the results set by set.
# The game's test program, picked from cargo's build messages (see tools/rec/pick_test_exe.py).
PY=python3; python3 -c '' >/dev/null 2>&1 || PY=python
EXE=$(CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=268435456 \
  CARGO_TARGET_DIR=../target/check-lite cargo test -j 2 -p btd6-game --release --no-run --message-format=json 2>/dev/null \
  | "$PY" ../tools/rec/pick_test_exe.py)
if [ -z "$EXE" ]; then
  echo "error: the test build failed (run with --one to see)"
  exit 1
fi
OUTD=$(mktemp -d)
root=0
brief=0
summary=""
if [ "${1:-}" = "--brief" ]; then brief=1; shift; fi
if [ "${1:-}" = "--root" ]; then root=1; shift; fi
if [ "${1:-}" = "--brief" ]; then brief=1; shift; fi
ran="$OUTD/ran.txt"; diffs="$OUTD/diffs.txt"; : > "$ran"; : > "$diffs"
list=()
for name in "$@"; do
  if [ $root = 1 ]; then files=("$REC"/${name}_*.rec); else files=("$REC"/pending/$name/*.rec); fi
  for f in "${files[@]}"; do
    b=$(basename "$f")
    # Effect / visual captures aren't simulation comparisons.
    case "$b" in *_fx*|*fxp*|*rot3d*|*hand_lvl*|menu_*) continue;; esac
    list+=("$name|${f#"$REC"/}")
  done
done
printf '%s\n' "${list[@]}" | xargs -P "${RRBTD6_JOBS:-12}" -I{} bash -c '
  name=${1%%|*}; rel=${1#*|}; b=$(basename "$rel")
  mkdir -p "$3/$name"
  RUST_MIN_STACK=268435456 RRBTD6_REC="$2/$rel" "$4" compare_recording --ignored --nocapture 2>&1 \
    | grep -E "^(MATCH|DIFF)|^error|memory allocation" | head -1 > "$3/$name/$b.out"' _ {} "$REC_W" "$OUTD" "$EXE"
for name in "$@"; do
  m=0; n=0
  for o in "$OUTD/$name"/*.out; do
    [ -e "$o" ] || continue
    line=$(cat "$o"); n=$((n+1))
    rn=$(basename "$o" .rec.out); echo "$rn" >> "$ran"
    case "$line" in
      MATCH*) m=$((m+1)); echo "$name $rn" >> "$OUTD/matched.txt";;
      "") echo "NO RESULT $rn (run with --one to see)"; echo "$rn" >> "$diffs";;
      *) echo "$rn" >> "$diffs"
         if [ $brief = 1 ]; then echo "DIFF $rn"; else echo "${line:0:220}"; fi;;
    esac
  done
  echo "== $name: $m/$n match"
  summary="$summary== $name: $m/$n match
"
done
# RRBTD6_BASELINE: an earlier run's output (DIFF lines); report only the changes among this run's
# recordings, so a before/after check doesn't need the whole list.
if [ -n "${RRBTD6_BASELINE:-}" ] && [ -f "$RRBTD6_BASELINE" ]; then
  sed -nE 's/^(DIFF|NO RESULT) +([^: ]+).*/\2/p' "$RRBTD6_BASELINE" | sort -u > "$OUTD/old.txt"
  sort -u "$diffs" > "$OUTD/new.txt"; sort -u "$ran" > "$OUTD/ran.s"
  grep -x -F -f "$OUTD/ran.s" "$OUTD/old.txt" > "$OUTD/old.r" || true
  echo "newly differ: $(comm -13 "$OUTD/old.r" "$OUTD/new.txt" | tr '
' ' ')"
  echo "newly match: $(comm -23 "$OUTD/old.r" "$OUTD/new.txt" | tr '
' ' ')"
fi
# Which recordings matched, by set (website/regression_matched.txt, "<set> <name>"): the site counts
# each tower's and hero's recordings across every set by name. The sets run here replace their lines.
MSITE="$(cd .. && pwd)/website/regression_matched.txt"
if [ -n "$summary" ] && [ -d "$(dirname "$MSITE")" ]; then
  touch "$MSITE" "$OUTD/matched.txt"
  printf '%s' "$summary" | sed -E 's/^== ([^:]+):.*/ /' > "$OUTD/msets"
  { cat "$OUTD/matched.txt"; awk 'NR==FNR{s[$1];next} !($1 in s)' "$OUTD/msets" "$MSITE"; } | sort > "$MSITE.tmp" && mv "$MSITE.tmp" "$MSITE"
fi
rm -rf "$OUTD"
# The website's progress (website/count_progress.py) reads the last result of every set: merge these.
SITE="$(cd .. && pwd)/website/regression_last.txt"
if [ -n "$summary" ] && [ -d "$(dirname "$SITE")" ]; then
  touch "$SITE"
  # (POSIX: no process substitution; the Mac runs this under sh.)
  printf '%s' "$summary" | sed 's/: .*$/: /' > "$SITE.keys"
  { printf '%s' "$summary"; grep -v -F -f "$SITE.keys" "$SITE" || true; } | sort > "$SITE.tmp" && mv "$SITE.tmp" "$SITE"
  rm -f "$SITE.keys"
fi
