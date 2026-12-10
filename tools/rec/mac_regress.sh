#!/bin/sh
# Run the recording regression (tools/rec/compare.sh) on the owner's Mac instead of this PC.
#   sh tools/rec/mac_regress.sh [compare.sh args...]     e.g. --brief $(cat sets.txt)
#   RRBTD6_BASELINE=<before file on this PC> sh tools/rec/mac_regress.sh --brief <sets>
# Syncs this checkout's tracked files (working-tree content, uncommitted edits included) to ~/$MAC_DIR
# (default ~/rrbtd6-regress-tower, whose local_extracted and research link to ~/rrbtd6-regress) and the
# game data the sim reads (local_extracted/game/*.json, maps/*/map.json: only files that differ in
# size) to ~/rrbtd6-regress, then runs compare.sh there with RRBTD6_JOBS (default 8). Recordings are
# already on the Mac (tools/rec/sync_mac.sh). Output and website/regression_last.txt come back here.
set -e
cd "$(dirname "$0")/../.."
M="ssh -o BatchMode=yes -i $HOME/.ssh/verity_mac evan@10.1.10.221"
D=${MAC_DIR:-rrbtd6-regress-tower}   # code folder; local_extracted + research are symlinks to ~/rrbtd6-regress
git ls-files -z | grep -zv '^research/' | tar --null -cf - -T - | $M "cd ~/$D && tar -xf - --exclude=research --exclude=local_extracted"
# Game data: send files whose size differs.
(find local_extracted/game -maxdepth 1 -name '*.json'; find local_extracted/game/mk local_extracted/maps local_extracted/map_editor -name '*.json') \
  | while read -r f; do printf '%s %s\n' "$f" "$(wc -c < "$f" | tr -d ' ')"; done | sort > /tmp/mac_data_pc.txt
$M 'cd ~/rrbtd6-regress && (find local_extracted/game -maxdepth 1 -name "*.json"; find local_extracted/game/mk local_extracted/maps local_extracted/map_editor -name "*.json") | while read -r f; do printf "%s %s\n" "$f" "$(wc -c < "$f" | tr -d " ")"; done | sort' > /tmp/mac_data_mac.txt
comm -23 /tmp/mac_data_pc.txt /tmp/mac_data_mac.txt | sed 's/ [0-9]*$//' > /tmp/mac_data_send.txt
[ -s /tmp/mac_data_send.txt ] && { echo "sending $(wc -l < /tmp/mac_data_send.txt) data files"; tar -cf - -T /tmp/mac_data_send.txt | $M 'cd ~/rrbtd6-regress && tar -xf -'; }
BASE=""
if [ -n "$RRBTD6_BASELINE" ]; then
  $M "cat > ~/$D/.baseline.txt" < "$RRBTD6_BASELINE"; BASE="RRBTD6_BASELINE=\$HOME/$D/.baseline.txt"
fi
$M "cd ~/$D && export PATH=\$HOME/.cargo/bin:\$PATH && $BASE RRBTD6_JOBS=${RRBTD6_JOBS:-8} sh tools/rec/compare.sh $*"
$M "cat ~/$D/website/regression_last.txt" > website/regression_last.txt 2>/dev/null || true
$M "cat ~/$D/website/regression_matched.txt" > website/regression_matched.txt 2>/dev/null || true
