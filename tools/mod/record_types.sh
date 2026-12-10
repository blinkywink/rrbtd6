#!/bin/sh
# Record the bloon-type coverage sets (make_type_scenarios.py) one round at a time; each set goes
# to the Mac as recordings/pending/types_t<round>/, the PC copies are removed after a size check,
# and the set is compared. Usage: sh tools/mod/record_types.sh [t17 t20 ...]
cd "$(dirname "$0")/../.." || exit 1
MAC="evan@10.1.10.221"; KEY="$HOME/.ssh/verity_mac"; R=research/dumps/recordings
sets=${*:-$(ls tools/mod/scenarios/types)}
for t in $sets; do
  RECORD_BATCH=1 RECORD_SPEED=10 sh tools/mod/record.sh tools/mod/scenarios/types/$t/*.json > /tmp/rec_types_$t.log 2>&1
  ls tools/mod/scenarios/types/$t | sed 's/\.json$/.rec/' > /tmp/types_$t.lst
  ( cd $R && ls $(cat /tmp/types_$t.lst) 2>/dev/null ) > /tmp/types_$t.have
  ssh -i "$KEY" $MAC "mkdir -p rrbtd6-regress/$R/pending/types_$t"
  ( cd $R && scp -q -p -i "$KEY" $(cat /tmp/types_$t.have) $MAC:rrbtd6-regress/$R/pending/types_$t/ )
  ( cd $R && for f in $(cat /tmp/types_$t.have); do echo "$f $(stat -c %s $f)"; done ) > /tmp/types_$t.pc
  ssh -i "$KEY" $MAC "cd rrbtd6-regress/$R/pending/types_$t && for f in $(tr '\n' ' ' < /tmp/types_$t.have); do echo \"\$f \$(stat -f %z \$f)\"; done" > /tmp/types_$t.mac
  if cmp -s /tmp/types_$t.pc /tmp/types_$t.mac; then ( cd $R && xargs rm -f < /tmp/types_$t.have ); else echo "$t: size check failed, PC copies kept"; fi
  echo "$t: $(wc -l < /tmp/types_$t.have)/$(wc -l < /tmp/types_$t.lst) recorded; $(grep -c 'done: error' /tmp/rec_types_$t.log) errors"
  RRBTD6_JOBS=4 sh tools/rec/mac_regress.sh --brief types_$t 2>&1 | grep "^== "
done
