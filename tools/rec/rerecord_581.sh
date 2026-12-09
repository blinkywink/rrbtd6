#!/bin/bash
# Re-record recordings on BTD6 58.1 (owner rule 2026-12-07: 58.1 only; re-record what is older).
#   bash tools/rec/rerecord_581.sh NAMES_FILE      (one recording name per line, no .rec)
# Per chunk of 25: park any top-level <name>.rec (record.sh overwrites it), record, then for each
# name the old pending/<set>/<name>.rec moves to recordings/pending_574/<set>/ and the new one takes
# its place (no same-or-not check: new recordings start with the recorder's cash grant). An old
# top-level recording moves to pending_574/_root/ and the new one stays. Failed scenarios are
# listed in the log and their old recording is put back. Log: $TEMP/rerec581.log. Stops when C:
# has < 8 GB free. The real game opens (muted, 2nd monitor): don't touch it while it runs.
cd "$(dirname "$0")/../.." || exit 1
R=research/dumps/recordings
LOG="$TEMP/rerec581.log"
PARK="$TEMP/rerec581_park"; mkdir -p "$PARK"
grep -v '^\s*$' "$1" | xargs -n "${CHUNK:-25}" | while read -r chunk; do
  free=$(df -m /c | awk 'NR==2{print $4}')
  if [ "$free" -lt 8000 ]; then echo "!! stopping: only $free MB free on C:" >> "$LOG"; break; fi
  for n in $chunk; do [ -f "$R/$n.rec" ] && mv "$R/$n.rec" "$PARK/$n.rec"; done
  sh tools/mod/record.sh $chunk </dev/null 2>&1 | grep -E "done:|FAILED" >> "$LOG"
  for n in $chunk; do
    old_p=$(ls $R/pending/*/"$n.rec" 2>/dev/null | head -1)
    if [ ! -f "$R/$n.rec" ]; then
      echo "MISSING $n" >> "$LOG"
      [ -f "$PARK/$n.rec" ] && mv "$PARK/$n.rec" "$R/$n.rec"
      continue
    fi
    if [ -n "$old_p" ]; then
      set_name=$(basename "$(dirname "$old_p")")
      mkdir -p "$R/pending_574/$set_name"; mv "$old_p" "$R/pending_574/$set_name/$n.rec"; mv "$R/$n.rec" "$old_p"
      echo "NEW $set_name/$n" >> "$LOG"
      [ -f "$PARK/$n.rec" ] && mv "$PARK/$n.rec" "$R/$n.rec"
    else
      if [ -f "$PARK/$n.rec" ]; then mkdir -p "$R/pending_574/_root"; mv "$PARK/$n.rec" "$R/pending_574/_root/$n.rec"; fi
      echo "NEW _root/$n" >> "$LOG"
    fi
  done
done
echo "== done $(date +%H:%M)" >> "$LOG"
