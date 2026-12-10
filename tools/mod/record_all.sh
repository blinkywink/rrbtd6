#!/bin/sh
# The whole coverage queue, in order (each step sends its recordings to the Mac, compares them and
# keeps them gzipped there): Quincy's missing type / BAD recordings, the gap sets, the wide sets,
# the crosspath and buff type sets, then a full game on every map in every mode.
cd "$(dirname "$0")/../.." || exit 1
MAC="evan@10.1.10.221"; KEY="$HOME/.ssh/verity_mac"; R=research/dumps/recordings
sh tools/mod/build.sh 2>&1 | tail -1
# Quincy (left out of the first type / BAD batches): into the sets the others are in.
q=$(ls tools/mod/scenarios/types/*/quincy_*.json tools/mod/scenarios/bad/quincy_*.json)
RECORD_BATCH=1 RECORD_SPEED=10 sh tools/mod/record.sh $q > /tmp/rec_quincy.log 2>&1
for f in $q; do
  n=$(basename $f .json); set=$(basename $(dirname $f)); [ "$set" = bad ] || set=types_$set
  [ -f $R/$n.rec ] && scp -q -p -i "$KEY" $R/$n.rec $MAC:rrbtd6-regress/$R/pending/$set/ && rm -f $R/$n.rec
done
echo "quincy: $(grep -c 'done:' /tmp/rec_quincy.log) recorded"
TYPES_DIR=gaps sh tools/mod/record_types.sh abil midact stack target boss los play
TYPES_DIR=more sh tools/mod/record_types.sh mk modes combo0 combo1 combo2 combo3 combo4 combo5 combo6 combo7
TYPES_DIR=types_buff sh tools/mod/record_types.sh
TYPES_DIR=types_xpath sh tools/mod/record_types.sh
for m in chimps hard impoppable medium easy abr doublehp halfcash magic reverse apopalypse military deflation primary; do
  SET=fullgame/$m NOBUILD=1 sh tools/mod/record_full.sh
done
