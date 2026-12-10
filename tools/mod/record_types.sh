#!/bin/sh
# Record the bloon-type coverage sets (make_type_scenarios.py) one round at a time; each set goes
# to the Mac as recordings/pending/types_t<round>/, the PC copies are removed after a size check,
# and the set is compared. Usage: sh tools/mod/record_types.sh [t17 t20 ...]
cd "$(dirname "$0")/../.." || exit 1
MAC="evan@10.1.10.221"; KEY="$HOME/.ssh/verity_mac"; R=research/dumps/recordings
DIR=${TYPES_DIR:-types}
sets=${*:-$(ls tools/mod/scenarios/$DIR)}
for t in $sets; do
  RECORD_BATCH=1 RECORD_SPEED=10 sh tools/mod/record.sh tools/mod/scenarios/$DIR/$t/*.json > /tmp/rec_${DIR}_$t.log 2>&1
  ls tools/mod/scenarios/$DIR/$t | sed 's/\.json$/.rec/' > /tmp/${DIR}_$t.lst
  ( cd $R && ls $(cat /tmp/${DIR}_$t.lst) 2>/dev/null ) > /tmp/${DIR}_$t.have
  ssh -i "$KEY" $MAC "mkdir -p rrbtd6-regress/$R/pending/${DIR}_$t"
  ( cd $R && scp -q -p -i "$KEY" $(cat /tmp/${DIR}_$t.have) $MAC:rrbtd6-regress/$R/pending/${DIR}_$t/ )
  ( cd $R && for f in $(cat /tmp/${DIR}_$t.have); do echo "$f $(stat -c %s $f)"; done ) > /tmp/${DIR}_$t.pc
  ssh -i "$KEY" $MAC "cd rrbtd6-regress/$R/pending/${DIR}_$t && for f in $(tr '\n' ' ' < /tmp/${DIR}_$t.have); do echo \"\$f \$(stat -f %z \$f)\"; done" > /tmp/${DIR}_$t.mac
  if cmp -s /tmp/${DIR}_$t.pc /tmp/${DIR}_$t.mac; then ( cd $R && xargs rm -f < /tmp/${DIR}_$t.have ); else echo "$t: size check failed, PC copies kept"; fi
  echo "$t: $(wc -l < /tmp/${DIR}_$t.have)/$(wc -l < /tmp/${DIR}_$t.lst) recorded; $(grep -c 'done: error' /tmp/rec_${DIR}_$t.log) errors"
  RRBTD6_JOBS=4 sh tools/rec/mac_regress.sh --brief ${DIR}_$t 2>&1 | grep "^== "
  # Kept gzipped under the same names (the replay reads either): ~7x smaller.
  ssh -i "$KEY" $MAC "cd rrbtd6-regress/$R/pending/${DIR}_$t && for f in *.rec; do gzip -t \$f 2>/dev/null || { gzip -c \$f > \$f.z && mv \$f.z \$f; }; done"
done
