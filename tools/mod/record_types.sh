#!/bin/sh
# Record the bloon-type coverage sets (make_type_scenarios.py) one round at a time; each set goes
# to the Mac as recordings/pending/types_t<round>/, the PC copies are removed after a size check,
# and the set is compared. Usage: sh tools/mod/record_types.sh [t17 t20 ...]
cd "$(dirname "$0")/../.." || exit 1
MAC="evan@10.1.10.221"; KEY="$HOME/.ssh/verity_mac"; R=research/dumps/recordings
DIR=${TYPES_DIR-types}
# TYPES_DIR= (empty): the sets are folders right under tools/mod/scenarios, named as they are on the Mac.
SD=tools/mod/scenarios${DIR:+/$DIR}; P=${DIR:+${DIR}_}
sets=${*:-$(ls $SD)}
for t in $sets; do
  # A set the Mac already holds (allowing 2% that fail to record) is skipped (FORCE=1 records it again).
  want=$(ls $SD/$t/*.json | wc -l)
  have=$(ssh -i "$KEY" $MAC "ls rrbtd6-regress/$R/pending/${P}$t 2>/dev/null | grep -c '[.]rec$'" 2>/dev/null | head -1)
  if [ -z "$FORCE" ] && [ "${have:-0}" -ge $((want - want / 50)) ]; then echo "$t: on the Mac already ($have)"; continue; fi
  if [ -n "$FORCE" ]; then for j in $SD/$t/*.json; do rm -f $R/$(basename $j .json).rec; done; fi
  # (Scenarios already recorded here, from a stopped run, aren't recorded again.)
  todo=$(for j in $SD/$t/*.json; do [ -f $R/$(basename $j .json).rec ] || echo $j; done)
  [ -z "$todo" ] || RECORD_BATCH=1 RECORD_SPEED=10 sh tools/mod/record.sh $todo >> /tmp/rec_${P}$t.log 2>&1
  ls $SD/$t | sed 's/\.json$/.rec/' > /tmp/${P}$t.lst
  ( cd $R && ls $(cat /tmp/${P}$t.lst) 2>/dev/null ) > /tmp/${P}$t.have
  ssh -i "$KEY" $MAC "mkdir -p rrbtd6-regress/$R/pending/${P}$t"
  ( cd $R && scp -q -p -i "$KEY" $(cat /tmp/${P}$t.have) $MAC:rrbtd6-regress/$R/pending/${P}$t/ )
  ( cd $R && for f in $(cat /tmp/${P}$t.have); do echo "$f $(stat -c %s $f)"; done ) > /tmp/${P}$t.pc
  ssh -i "$KEY" $MAC "cd rrbtd6-regress/$R/pending/${P}$t && for f in $(tr '\n' ' ' < /tmp/${P}$t.have); do echo \"\$f \$(stat -f %z \$f)\"; done" > /tmp/${P}$t.mac
  if cmp -s /tmp/${P}$t.pc /tmp/${P}$t.mac; then ( cd $R && xargs rm -f < /tmp/${P}$t.have ); else echo "$t: size check failed, PC copies kept"; fi
  echo "$t: $(wc -l < /tmp/${P}$t.have)/$(wc -l < /tmp/${P}$t.lst) recorded; $(grep -c 'done: error' /tmp/rec_${P}$t.log) errors"
  RRBTD6_JOBS=4 sh tools/rec/mac_regress.sh --brief ${P}$t 2>&1 | grep "^== "
  # Kept gzipped under the same names (the replay reads either): ~7x smaller.
  ssh -i "$KEY" $MAC "cd rrbtd6-regress/$R/pending/${P}$t && for f in *.rec; do gzip -t \$f 2>/dev/null || { gzip -c \$f > \$f.z && mv \$f.z \$f; }; done"
done
