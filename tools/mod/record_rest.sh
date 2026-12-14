#!/bin/sh
# The coverage queue from the targeting set on (record_all.sh's order with map mechanics and the
# knowledge on/off sets moved up).
cd "$(dirname "$0")/../.." || exit 1
TYPES_DIR=gaps sh tools/mod/record_types.sh target boss los play
TYPES_DIR=mapmech sh tools/mod/record_types.sh $(ls tools/mod/scenarios/mapmech)
TYPES_DIR= sh tools/mod/record_types.sh chinook overclock adora_sac
# Overclock again once, with the casts moved past the cooldown (dc2ea264).
[ -f /tmp/overclock_redone ] || { FORCE=1 TYPES_DIR= sh tools/mod/record_types.sh overclock && touch /tmp/overclock_redone; }
TYPES_DIR=mkt sh tools/mod/record_types.sh primary military magic support heroes powers
TYPES_DIR=more sh tools/mod/record_types.sh mk modes combo0 combo1 combo2 combo3 combo4 combo5 combo6 combo7
TYPES_DIR=types_buff sh tools/mod/record_types.sh
TYPES_DIR=types_xpath sh tools/mod/record_types.sh
for m in chimps hard impoppable medium easy abr doublehp halfcash magic reverse apopalypse military deflation primary; do
  SET=fullgame/$m NOBUILD=1 sh tools/mod/record_full.sh
done
