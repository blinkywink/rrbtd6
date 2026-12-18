#!/bin/sh
# Compare recordings on the owner's Mac (see docs/dev/HANDOFF.md "REGRESSIONS ON THE MAC").
#   sh tools/rec/mac_compare.sh <rec path relative to research/dumps/recordings/pending> ...
# Syncs the repo's tracked files and the named .rec files to ~/rrbtd6-regress, builds the test there
# and prints the MATCH / DIFF line (and first differences) of each.
set -e
cd "$(dirname "$0")/../.."
M="ssh -o BatchMode=yes -i $HOME/.ssh/verity_mac evan@10.1.10.221"
git ls-files -z | tar --null -cf - -T - | $M 'cd ~/rrbtd6-regress && tar -xf -'
for r in "$@"; do echo "research/dumps/recordings/pending/$r"; done > /tmp/mac_recs.txt
tar -cf - -T /tmp/mac_recs.txt | $M 'cd ~/rrbtd6-regress && tar -xf -'
$M "cd ~/rrbtd6-regress/renderer && export PATH=\$HOME/.cargo/bin:\$PATH && EXE=\$(CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_TARGET_DIR=../target/check-lite cargo test -j 8 -p btd6-game --release --no-run --message-format=json 2>/dev/null | grep '\"executable\":\"[^\"]' | grep '\"name\":\"btd6-game\"' | grep '\"profile\":{[^}]*\"test\":true' | grep -o '\"executable\":\"[^\"]*\"' | tail -1 | cut -d'\"' -f4) && cd .. && for r in $*; do RUST_MIN_STACK=268435456 RRBTD6_REC=research/dumps/recordings/pending/\$r \$EXE compare_recording --ignored --nocapture 2>&1 | grep -E '^(MATCH|DIFF)|^    first (bloon|position)' | cut -c1-240; done"
