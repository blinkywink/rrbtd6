#!/bin/bash
# Interactive first (or yearly) sign-in for the indexer host: asks for a BTD6 linking code
# (BTD6: Settings > Account > Get a Linking Code), sends it in one POST /user/login/token and saves
# the session owner-only in ~/.config/rusttd6-indexer. The code and session are never printed or logged.
#     ssh -t <user>@<indexer host> ~/rusttd6-indexer/sign-in.sh
set -uo pipefail
D="${RUSTTD6_INDEXER_HOME:-$HOME/rusttd6-indexer}"
if [ ! -t 0 ]; then
    echo "Run this in an interactive terminal (ssh -t ...)." >&2
    exit 1
fi
"$D/venv/bin/python" -I "$D/tools/assets/index_community_mods.py" --game "$D/game" --state "$D/data/state.json" --sign-in || exit 1
rm -f "$D/NOTICE.txt"
echo "The next timer run uses this session (systemctl --user list-timers rusttd6-indexer.timer)."
echo "Start a run now with: systemctl --user start rusttd6-indexer.service"
