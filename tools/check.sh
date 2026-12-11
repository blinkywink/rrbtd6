#!/bin/sh
# check.sh [--rust] [--only <pattern>]: run the unit tests with short output (one line per test file;
# the tail of the log only for a failure). Full logs: $TMPDIR/rrbtd6_check/<name>.log.
# --rust adds `cargo test -j 2 --bin btd6-game` (about 3 min). Exit status: number of failures.
cd "$(dirname "$0")/.." || exit 1
rust=0; only=""
while [ $# -gt 0 ]; do
  case "$1" in
    --rust) rust=1 ;;
    --only) shift; only="$1" ;;
  esac
  shift
done
logs="${TMPDIR:-${TEMP:-/tmp}}/rrbtd6_check"; mkdir -p "$logs"
py="${RRBTD6_PYTHON:-python}"; command -v "$py" >/dev/null 2>&1 || py=python3
fails=0; pass=0; skip=""
for t in tools/tests/test_*.py; do
  name=$(basename "$t" .py)
  [ -n "$only" ] && case "$name" in *$only*) ;; *) continue ;; esac
  if $py -I "$t" > "$logs/$name.log" 2>&1; then
    pass=$((pass + 1))
  elif grep -q "No module named '\(numpy\|soundfile\|zstandard\)'\|arguments are required\|^usage: \|^SKIP: " "$logs/$name.log"; then
    skip="$skip $name"   # CI installs these; set RRBTD6_PYTHON to a python that has them. SKIP: a local-only input is missing
  else
    fails=$((fails + 1)); echo "FAIL $name (log $logs/$name.log)"; tail -n 15 "$logs/$name.log" | sed 's/^/    /'
  fi
done
echo "python: $pass passed, $fails failed${skip:+, skipped (missing numpy/soundfile/zstandard, a built binary or a local-only input):$skip}"
if [ "$rust" = 1 ]; then
  if (cd renderer && cargo test -j 2 --bin btd6-game) > "$logs/cargo.log" 2>&1; then
    grep -E "^test result" "$logs/cargo.log" | tail -1
  else
    fails=$((fails + 1)); echo "FAIL cargo test (log $logs/cargo.log)"
    grep -E "^test .* FAILED|panicked|^error" "$logs/cargo.log" | head -20 | sed 's/^/    /'
  fi
fi
exit $fails
