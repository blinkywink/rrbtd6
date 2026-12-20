#!/bin/sh
# Record SimRecorder scenarios in the real game, one launch each.
#   sh tools/mod/record.sh tools/mod/scenarios/dart_200.json [...]
# Each recording lands in research/dumps/recordings/<name>.rec (and <map>.map).
set -e
# The install: $BTD6, else Steam (the launcher's first choice), else Epic.
GAME="${BTD6:-}"
[ -n "$GAME" ] || { [ -f "/c/Program Files (x86)/Steam/steamapps/common/BloonsTD6/GameAssembly.dll" ] && GAME="/c/Program Files (x86)/Steam/steamapps/common/BloonsTD6" || GAME="/c/Program Files/Epic Games/BloonsTD6"; }
UD="$GAME/UserData/SimRecorder"
OUT="${OUT:-$(cd "$(dirname "$0")/../.." && pwd)/research/dumps/recordings}"
# Launched through its store: Steam (app 960090) when GAME is the Steam install, else Epic.
case "$GAME" in
  *Steam*) URI='steam://rungameid/960090' ;;
  *) URI='com.epicgames.launcher://apps/6a8dfa6e441e4f2f9048a98776c6077d%3A49c4bf5c6fd24259b87d0bcc96b6009f%3A7786b355a13b47a6b3915335117cd0b2?action=launch&silent=true' ;;
esac
mkdir -p "$UD" "$OUT"
# Every argument must be a scenario file (a bare name means tools/mod/scenarios/<name>.json), checked
# before anything launches: record_one runs under `||`, where set -e is off, so a failed cp would
# otherwise start the game with no scenario.json and leave it idle on the title screen.
SCN="$(cd "$(dirname "$0")" && pwd)/scenarios"
set_args=""
for a in "$@"; do
  if [ -f "$a" ]; then f="$a"
  elif [ -f "$SCN/$a" ]; then f="$SCN/$a"
  elif [ -f "$SCN/$a.json" ]; then f="$SCN/$a.json"
  else echo "record.sh: no scenario '$a' (not a file, not in $SCN); nothing launched" >&2; exit 2; fi
  set_args="$set_args
$f"
done
[ -n "$set_args" ] || { echo "record.sh: no scenarios given" >&2; exit 2; }
OLDIFS=$IFS; IFS='
'; set -- $set_args; IFS=$OLDIFS
# One batch at a time: each launch closes whatever game is running and shares scenario.json, so a
# second batch would kill the first one's game mid-start ("instant crashes") and delete its
# scenario. A later batch waits for the lock; one left by a batch that died is taken over.
LOCK="$UD/.record.lock"
while ! mkdir "$LOCK" 2>/dev/null; do
  owner=$(cat "$LOCK/pid" 2>/dev/null || true)
  if [ -n "$owner" ] && ! kill -0 "$owner" 2>/dev/null; then
    echo "record.sh: taking over the lock of finished batch $owner"
    rm -rf "$LOCK"
    continue
  fi
  echo "record.sh: another recording batch is running (pid ${owner:-?}); waiting"
  sleep 10
done
echo $$ > "$LOCK/pid"
# A batch stopped from outside (TaskStop, a killed shell) never ran its EXIT trap: its
# scenario.json, batch/ and speed.txt are still there. The mod plays scenario.json whenever it
# exists, ahead of batch/, so a stale one made every launch of the next batch replay that old
# scenario (2026-12-18: pro_lakepro_path0 about 12 times, no new recordings). Holding the lock,
# nothing else owns them: clear them before starting.
for f in "$UD/scenario.json" "$UD/speed.txt"; do
  [ -e "$f" ] && { echo "record.sh: removing stale $(basename "$f") left by an earlier batch"; rm -f "$f"; }
done
[ -d "$UD/batch" ] && { echo "record.sh: removing stale batch/ left by an earlier batch"; rm -rf "$UD/batch"; }
# The mod plays scenario.json on every launch: never leave it behind (a normal launch would run a
# recording and quit), whatever way this script ends.
trap 'rm -f "$UD/scenario.json"; rm -rf "$LOCK"' EXIT INT TERM HUP
# (Process checks through PowerShell: tasklist can hang on this machine.)
running() { powershell -NoProfile -Command "if (Get-Process BloonsTD6 -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }"; }
kill_game() { powershell -NoProfile -Command "Get-Process BloonsTD6 -ErrorAction SilentlyContinue | Stop-Process -Force" >/dev/null 2>&1 || true; }
# Only SimRecorder plays: every other mod in Mods/ (a bot mod placed its own towers in recordings)
# goes to DisabledMods/ next to it, and stays there. The game must be closed to move them.
kill_game
mkdir -p "$GAME/DisabledMods"
for m in "$GAME/Mods"/*.dll; do
  [ -e "$m" ] || continue
  [ "$(basename "$m")" = "SimRecorder.dll" ] && continue
  mv -f "$m" "$GAME/DisabledMods/" && echo "record.sh: disabled mod $(basename "$m") (moved to DisabledMods)"
done
# One attempt: 0 when the recording came back. A game that stops writing its recording for
# STALL seconds (a frozen launch or menu) is killed and counts as a failed attempt.
STALL="${STALL:-90}"
record_one() {
  sc=$1; name=$(basename "$sc" .json)
  cp "$sc" "$UD/scenario.json" || return 1
  # The previous run's game must be gone before its log can be removed.
  kill_game
  for i in $(seq 1 20); do
    running || break
    sleep 1
  done
  # (A long run's recording that a stall or a closed game ended is kept aside, not deleted by the retry:
  # <name>.partial.rec in $OUT.)
  if [ -f "$UD/$name.rec" ] && [ "$(stat -c %s "$UD/$name.rec" 2>/dev/null || echo 0)" -gt 50000000 ]; then
    mv -f "$UD/$name.rec" "$OUT/$name.partial.rec" 2>/dev/null && echo "$name: kept the previous attempt as $name.partial.rec"
  fi
  for i in $(seq 1 20); do
    rm -f "$UD/$name.rec" "$UD/$name.fx" "$UD/$name.perf" "$UD/${name}_"*.png "$GAME/MelonLoader/Latest.log" 2>/dev/null && break
    sleep 1
  done
  sleep 2
  powershell -NoProfile -Command "Start-Process '$URI'"
  # Wait for this run's log (it names the scenario), then for its end.
  started=""
  for i in $(seq 1 60); do
    if grep -q "scenario $name:" "$GAME/MelonLoader/Latest.log" 2>/dev/null; then started=1; break; fi
    sleep 3
  done
  ok=""; last=-1; still=0
  # (No cap: a long recording (a full game) runs as long as it writes; STALL ends a frozen one.)
  while :; do
    [ -n "$started" ] || break
    if grep -q "SimRecorder done" "$GAME/MelonLoader/Latest.log" 2>/dev/null; then ok=1; break; fi
    running || break
    # (A performance run stops writing its recording once it measures: its .perf grows instead.)
    size=$(( $(stat -c %s "$UD/$name.rec" 2>/dev/null || echo 0) + $(stat -c %s "$UD/$name.perf" 2>/dev/null || echo 0) ))
    if [ "$size" = "$last" ]; then still=$((still + 3)); else still=0; last=$size; fi
    if [ "$still" -ge "$STALL" ]; then echo "$name: stalled ${STALL}s, killing the game"; kill_game; break; fi
    sleep 3
  done
  result=$(grep "SimRecorder done" "$GAME/MelonLoader/Latest.log" 2>/dev/null | tail -1)
  # (The log line can come before the recording is on disk: give it a moment.)
  if [ -n "$ok" ]; then for w in 1 2 3 4 5; do [ -f "$UD/$name.rec" ] && break; sleep 2; done; fi
  if [ -n "$ok" ] && [ -f "$UD/$name.rec" ]; then
    mv -f "$UD/$name.rec" "$OUT/"
    cp "$UD"/*.map "$OUT/" 2>/dev/null || true
    # Effect captures (Scenario.fx / shots): <name>.fx and <name>_<frame>.png.
    cp "$UD/$name.fx" "$OUT/" 2>/dev/null || true
    # Performance runs (Scenario.perf): <name>.perf.
    cp "$UD/$name.perf" "$OUT/" 2>/dev/null || true
    cp "$UD/${name}_"*.png "$OUT/" 2>/dev/null || true
    echo "$name: $result"
    return 0
  fi
  echo "$name: FAILED ($result)"
  grep "SimRecorder" "$GAME/MelonLoader/Latest.log" 2>/dev/null | tail -5
  return 1
}
# With a second screen connected, the game opens there (RECORD_MONITOR=primary keeps it on the
# main one): tools/mod/monitor.ps1 moves the game's saved monitor and window spot (Unity PlayerPrefs)
# to the first non-primary screen and prints the old values, put back once the batch is over (the
# game saves where it was as it quits), so normal play is unchanged.
MONPS="$(cygpath -w "$(cd "$(dirname "$0")" && pwd)/monitor.ps1" 2>/dev/null || echo "$(dirname "$0")/monitor.ps1")"
MON_OLD=""
if [ "${RECORD_MONITOR:-second}" != primary ]; then
  MON_OLD=$(powershell -NoProfile -ExecutionPolicy Bypass -File "$MONPS" move 2>/dev/null | tr -d '\r')
  [ -n "$MON_OLD" ] && echo "recording on the second screen (was: $MON_OLD)"
fi
# MelonLoader's console window stays hidden during the batch (RECORD_CONSOLE=show keeps it): its
# Loader.cfg `hide_console`, put back afterwards (the recorder reads MelonLoader/Latest.log, not the
# console).
LCFG="$GAME/UserData/Loader.cfg"
CON_OLD=""
if [ "${RECORD_CONSOLE:-hide}" != show ] && [ -f "$LCFG" ]; then
  CON_OLD=$(sed -n 's/^hide_console = \(true\|false\)\r\{0,1\}$/\1/p' "$LCFG" | head -1)
  [ -n "$CON_OLD" ] && sed -i 's/^hide_console = \(true\|false\)/hide_console = true/' "$LCFG"
fi
restore_monitor() {
  if [ -n "$CON_OLD" ]; then
    sed -i "s/^hide_console = \(true\|false\)/hide_console = $CON_OLD/" "$LCFG"
    CON_OLD=""
  fi
  [ -n "$MON_OLD" ] || return 0
  powershell -NoProfile -ExecutionPolicy Bypass -File "$MONPS" restore "$MON_OLD" 2>/dev/null || true
  MON_OLD=""
}
# (Then exit: the batch loop would otherwise carry on and launch the game again.)
trap 'kill_game; restore_monitor; exit 130' INT TERM
# RECORD_SPEED=N: the recorder runs the game N times faster while recording (speed.txt; the
# simulation's steps are the same, more of them per second).
rm -f "$UD/speed.txt"
[ -n "${RECORD_SPEED:-}" ] && echo "$RECORD_SPEED" > "$UD/speed.txt"
trap 'rm -f "$UD/scenario.json" "$UD/speed.txt"; rm -rf "$LOCK" "$UD/batch"' EXIT
# Copy one finished recording's files out (a batch run's "SimRecorder finished <name>: ..." line).
copy_out() {
  name=$1
  mv -f "$UD/$name.rec" "$OUT/" 2>/dev/null || return 1
  cp "$UD"/*.map "$OUT/" 2>/dev/null || true
  cp "$UD"/CustomMap_*_bake.png "$OUT/" 2>/dev/null || true
  cp "$UD/$name.fx" "$OUT/" 2>/dev/null || true
  cp "$UD/$name.perf" "$OUT/" 2>/dev/null || true
  cp "$UD/${name}_"*.png "$OUT/" 2>/dev/null || true
}
# RECORD_BATCH=1: every scenario in one launch (UserData/SimRecorder/batch/; the recorder goes back
# to the main menu between them). A launch that crashes or stalls is started again with what's
# left; a scenario that fails twice is dropped.
record_batch() {
  BD="$UD/batch"
  rm -rf "$BD"; mkdir -p "$BD"
  i=0
  for sc in "$@"; do i=$((i+1)); cp "$sc" "$BD/$(printf %05d $i)_$(basename "$sc")"; done
  failed_once=" "
  while ls "$BD"/*.json >/dev/null 2>&1; do
    kill_game
    for i in $(seq 1 20); do running || break; sleep 1; done
    for i in $(seq 1 20); do rm -f "$GAME/MelonLoader/Latest.log" 2>/dev/null && break; sleep 1; done
    # (Each remaining scenario's old outputs go, so nothing stale is copied.)
    for f in "$BD"/*.json; do
      n=$(basename "$f" .json); n=${n#*_}
      rm -f "$UD/$n.rec" "$UD/$n.fx" "$UD/$n.perf" "$UD/${n}_"*.png 2>/dev/null || true
    done
    sleep 2
    powershell -NoProfile -Command "Start-Process '$URI'"
    started=""
    for i in $(seq 1 60); do
      if grep -q "SimRecorder\] scenario " "$GAME/MelonLoader/Latest.log" 2>/dev/null; then started=1; break; fi
      sleep 3
    done
    seen=0; last=-1; still=0
    while :; do
      [ -n "$started" ] || break
      lines=$(grep "SimRecorder finished " "$GAME/MelonLoader/Latest.log" 2>/dev/null || true)
      n=$(printf '%s' "$lines" | grep -c . || true)
      while [ "$seen" -lt "$n" ]; do
        seen=$((seen+1))
        l=$(printf '%s\n' "$lines" | sed -n "${seen}p")
        name=$(echo "$l" | sed 's/.*SimRecorder finished \([^:]*\):.*/\1/')
        res=$(echo "$l" | sed 's/.*SimRecorder finished [^:]*: //' | tr -d '\r')
        for w in 1 2 3 4 5; do [ -f "$UD/$name.rec" ] && break; sleep 1; done
        if copy_out "$name"; then echo "$name: SimRecorder done: $res"; else echo "$name: FAILED (no recording; $res)"; fi
      done
      running || break
      cur=$(ls "$BD"/*.json 2>/dev/null | head -1); cur=$(basename "${cur:-x}" .json); cur=${cur#*_}
      size=$(( $(stat -c %s "$UD/$cur.rec" 2>/dev/null || echo 0) + $(grep -cv "on screen:" "$GAME/MelonLoader/Latest.log" 2>/dev/null || echo 0) + $(stat -c %s "$UD/$cur.perf" 2>/dev/null || echo 0) ))
      # (The log counts in lines, without the "on screen:" ones a menu stuck behind a popup keeps printing.)
      if [ "$size" = "$last" ]; then still=$((still + 3)); else still=0; last=$size; fi
      if [ "$still" -ge "$STALL" ]; then echo "$cur: stalled ${STALL}s, killing the game"; kill_game; break; fi
      sleep 3
    done
    first=$(ls "$BD"/*.json 2>/dev/null | head -1)
    [ -n "$first" ] || break
    fn=$(basename "$first" .json); fn=${fn#*_}
    case "$failed_once" in
      *" $fn "*) echo "$fn: FAILED (twice)"; grep "SimRecorder" "$GAME/MelonLoader/Latest.log" 2>/dev/null | tail -5; rm -f "$first" ;;
      *) echo "$fn: retrying"; failed_once="$failed_once$fn " ;;
    esac
  done
}
if [ -n "${RECORD_BATCH:-}" ]; then
  record_batch "$@"
else
for sc in "$@"; do
  # A failed or frozen launch gets one more try.
  record_one "$sc" || { echo "$(basename "$sc" .json): retrying"; record_one "$sc" || true; }
done
fi
kill_game
# (After the game has gone: it saves its monitor as it quits.)
for i in $(seq 1 20); do running || break; sleep 1; done
restore_monitor
