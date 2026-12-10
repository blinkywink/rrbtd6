#!/bin/sh
# Record the all-rounds map runs (make_full_scenarios.py) one map at a time, after any running
# record_types.sh batch: each goes to the Mac (recordings/pending/$PS/), is compared there,
# then gzipped on the Mac (they are GBs; gunzip to re-compare) and removed from the PC.
# Usage: [SET=fullgame/chimps] sh tools/mod/record_full.sh [<name> ...] (SET: a folder under
# tools/mod/scenarios, default full140; the Mac set is pending/<SET with / as _>).
cd "$(dirname "$0")/../.." || exit 1
SET=${SET:-full140}; PS=$(echo $SET | tr / _)
MAC="evan@10.1.10.221"; KEY="$HOME/.ssh/verity_mac"; R=research/dumps/recordings
while ps -ef | grep -q "[r]ecord_types.sh"; do sleep 60; done
[ -n "$NOBUILD" ] || sh tools/mod/build.sh 2>&1 | tail -1
ssh -i "$KEY" $MAC "mkdir -p rrbtd6-regress/$R/pending/$PS"
# Scenarios queued meanwhile (one path per line in /tmp/rec_queue.txt): recorded first, to the Mac's top level.
if [ -s /tmp/rec_queue.txt ]; then
  RECORD_BATCH=1 RECORD_SPEED=10 sh tools/mod/record.sh $(cat /tmp/rec_queue.txt) > /tmp/rec_queue.log 2>&1
  for f in $(cat /tmp/rec_queue.txt); do n=$(basename $f .json); [ -f $R/$n.rec ] && scp -q -p -i "$KEY" $R/$n.rec $MAC:rrbtd6-regress/$R/ && rm -f $R/$n.rec && echo "queued $n: on the Mac"; done
  mv /tmp/rec_queue.txt /tmp/rec_queue.done
fi
names=${*:-$(ls tools/mod/scenarios/$SET | sed 's/\.json$//')}
for n in $names; do
  RECORD_BATCH=1 RECORD_SPEED=10 sh tools/mod/record.sh tools/mod/scenarios/$SET/$n.json > /tmp/rec_full_$n.log 2>&1
  [ -f $R/$n.rec ] || { echo "$n: no recording ($(grep 'done:' /tmp/rec_full_$n.log | tail -1))"; continue; }
  sz=$(stat -c %s $R/$n.rec)
  scp -q -p -i "$KEY" $R/$n.rec $MAC:rrbtd6-regress/$R/pending/$PS/
  msz=$(ssh -i "$KEY" $MAC "stat -f %z rrbtd6-regress/$R/pending/$PS/$n.rec")
  [ "$sz" = "$msz" ] && rm -f $R/$n.rec
  res=$(ssh -i "$KEY" $MAC "cd ~/rrbtd6-regress-tower && export PATH=\$HOME/.cargo/bin:\$PATH && sh tools/rec/compare.sh --one pending/$PS/$n.rec 2>&1 | head -2 | cut -c1-200 | tr '\n' ' '")
  ssh -i "$KEY" $MAC "cd rrbtd6-regress/$R/pending/$PS && gzip -c $n.rec > $n.rec.z && mv $n.rec.z $n.rec"
  echo "$n: $((sz/1048576)) MB, $(grep 'done:' /tmp/rec_full_$n.log | tail -1 | sed 's/.*done: //'); $res"
done
