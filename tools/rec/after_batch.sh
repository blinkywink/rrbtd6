#!/bin/bash
# Wait for the running recording batches to end, sort the new recordings against the old ones,
# generate the missing upgrade-state scenarios (docs/dev/research/recording-rules.md), record them,
# and move the new recordings into pending/update58/.  Log: $TEMP/states58.log
#   bash tools/rec/after_batch.sh            (run from anywhere; reads local data only)
cd "$(dirname "$0")/../.." || exit 1
PY="C:/Users/Admin/AppData/Local/RustTD6/python/python.exe"
UD="/c/Program Files (x86)/Steam/steamapps/common/BloonsTD6/UserData/SimRecorder"
LOG="$TEMP/states58.log"
R=research/dumps/recordings
idle=0
while [ $idle -lt 6 ]; do
  if [ -d "$UD/.record.lock" ] || tasklist 2>/dev/null | grep -qi "BloonsTD6.exe"; then idle=0; else idle=$((idle+1)); fi
  sleep 15
done
{
  echo "== batches finished $(date +%H:%M): $(grep -c 'done: ok' "$TEMP/rerec58.log") re-records ok, $(grep -c 'done: ok' "$TEMP/new58.log") new ok"
  [ -n "$RESUME" ] || "$PY" -I tools/rec/rec_diff.py --sort $R/pending $R | tail -5
  [ -n "$RESUME" ] || RRBTD6_GAME_JSON=C:/Users/Admin/Desktop/rrbtd6_58/local_extracted/game/game.json "$PY" -I tools/rec/gen_state_scenarios.py --write | tail -2
  names=$(sed "s/[^a-z0-9_]//g" tools/update/missing_states.txt)
  echo "== recording $(echo "$names" | wc -l) state scenarios $(date +%H:%M)"
  # In chunks of 50 (~2300 names overflow the Windows command line, and the disk: C: has ~35 GB
  # free, long recordings run to GBs). After each chunk the new recordings go to the Mac
  # (pending/update58 there; compare runs on the Mac) and are deleted here; stop if C: is low.
  MAC="evan@10.1.10.221"; MK="$HOME/.ssh/verity_mac"
  echo "$names" | xargs -n 50 | while read -r chunk; do
    free=$(df -m /c | awk 'NR==2{print $4}')
    if [ "$free" -lt 8000 ]; then echo "!! stopping: only $free MB free on C:"; break; fi
    sh tools/mod/record.sh $chunk </dev/null 2>&1 | grep -E "done:|error|fail"
    ok=""; for n in $chunk; do [ -f "$R/$n.rec" ] && ok="$ok $n.rec"; done
    if [ -n "$ok" ]; then
      if (cd $R && tar -cf - $ok) | ssh -i "$MK" $MAC 'mkdir -p ~/rrbtd6-58/research/dumps/recordings/pending/update58 && tar -xf - -C ~/rrbtd6-58/research/dumps/recordings/pending/update58'; then
        for f in $ok; do rm -f "$R/$f"; done
      else
        echo "!! transfer failed for a chunk; recordings kept in $R"
      fi
    fi
  done
  echo "== done $(date +%H:%M): new recordings are on the Mac in pending/update58"
} >> "$LOG" 2>&1
echo "state batch finished, see $LOG"
