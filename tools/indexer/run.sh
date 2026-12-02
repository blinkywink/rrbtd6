#!/bin/bash
# One community-mods indexer run on the indexer host (Linux, ~/rusttd6-indexer; tools/indexer/README.md).
# Started by rusttd6-indexer.timer (every 12 h); never two at once (flock). Steps:
#   1. --check-install (no network): the client parameters are still readable from game/.
#   2. --session-status (no network): a usable session, else skip NK and leave a notice.
#   3. index (resume, popular first, one search every 8 s, at most 2,000 hits).
#   4. optional (DETAILS=1 in config.env): --details for new / changed mods (NK's public CDN).
#   5. --publish, then force-push community.json + status.json as ONE orphan commit to the
#      catalogue's `community` branch, only when the mods (not just the timestamps) or the status changed.
# A problem never stops later steps that don't need it; it is written to NOTICE.txt and status.json.
set -uo pipefail

D="${RUSTTD6_INDEXER_HOME:-$HOME/rusttd6-indexer}"
# Optional settings. DETAILS=1 also runs the --details pass (packages from NK's public CDN into
# data/packages): off by default, since community.json carries listing fields only and the client
# reads package fields from the CDN itself.
[ -f "$D/config.env" ] && . "$D/config.env"
DETAILS=${DETAILS:-0}
mkdir -p "$D/logs" "$D/data" "$D/out"
exec 9>"$D/.run.lock"
if ! flock -n 9; then
    echo "$(date -Is) another run is still going; this one exits." >&2
    exit 0
fi

LOG="$D/logs/run-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "$LOG") 2>&1
# Keep the newest 60 run logs (30 days at two runs a day).
ls -1t "$D"/logs/run-*.log 2>/dev/null | tail -n +61 | xargs -r rm -f --

PY="$D/venv/bin/python"
IX=("$PY" -I "$D/tools/assets/index_community_mods.py" --game "$D/game" --state "$D/data/state.json")
BRANCH=community
CAT="$D/catalogue"
NOTICES=()
SESSION=unknown
DAYS=

say() { echo "$(date '+%F %T') $*"; }
notice() { NOTICES+=("$*"); say "NOTICE: $*"; }

say "Run starts ($LOG)."

INSTALL_OK=1
if ! "${IX[@]}" --check-install; then
    INSTALL_OK=0
    notice "Client parameters not readable from ~/rusttd6-indexer/game: copy the current BTD6 files there (tools/indexer/sync_game_files.sh on the PC)."
fi

STATUS_LINE=$("${IX[@]}" --session-status)
case $? in
    0) SESSION=ok ;;
    2) SESSION=renew; notice "The NK session ends soon (under 30 days left). Run ~/rusttd6-indexer/sign-in.sh on the indexer host." ;;
    *) SESSION=none; notice "The indexer needs a new linking code (no usable NK session). Run ~/rusttd6-indexer/sign-in.sh on the indexer host." ;;
esac
say "Session: $STATUS_LINE"
DAYS=$(printf '%s' "$STATUS_LINE" | grep -o 'about [0-9]* days' | grep -o '[0-9]*' || true)

if [ "$INSTALL_OK" = 1 ] && [ "$SESSION" != none ]; then
    say "Indexing (search pages, 8 s apart)."
    "${IX[@]}" --gap 8 </dev/null || notice "The listing pass stopped early (see the run log); the next run resumes."
else
    say "Listing pass skipped."
fi

if [ "$DETAILS" = 1 ] && [ -s "$D/data/state.json" ]; then
    say "Details for new / changed mods (public CDN)."
    "${IX[@]}" --details </dev/null || notice "The details pass stopped early (see the run log); the next run resumes."
fi

rm -f "$D/out/community.json"
if [ -s "$D/data/state.json" ] && "${IX[@]}" --publish "$D/out"; then
    :
else
    notice "Nothing to publish (no indexed state yet, or --publish failed)."
fi

# status.json: what the catalogue's community branch says about the indexer (no account data).
NOTICE_TEXT=$(printf '%s\n' "${NOTICES[@]+"${NOTICES[@]}"}")
SESSION="$SESSION" DAYS="$DAYS" NOTICE_TEXT="$NOTICE_TEXT" "$PY" -I - "$D/out/status.json" <<'EOF'
import json, os, sys
notices = [n for n in os.environ['NOTICE_TEXT'].split('\n') if n]
# Days left only while renewal is due (so an unchanged run doesn't change the file every day).
st = {'session': os.environ['SESSION'], 'needs_linking_code': os.environ['SESSION'] in ('none', 'renew'), 'notices': notices}
if os.environ['SESSION'] == 'renew' and os.environ['DAYS']:
    st['session_days_left'] = int(os.environ['DAYS'])
open(sys.argv[1], 'w', encoding='utf8').write(json.dumps(st, indent=1, sort_keys=True) + '\n')
EOF

if [ ${#NOTICES[@]} -gt 0 ]; then
    { echo "RustTD6 community indexer, $(date -Is):"; printf -- '- %s\n' "${NOTICES[@]}"; } > "$D/NOTICE.txt"
else
    rm -f "$D/NOTICE.txt"
fi

# Publish: compare with what the branch has now (ignoring the run timestamps).
if [ -s "$D/out/community.json" ] && [ -d "$CAT/.git" ]; then
    export GIT_SSH_COMMAND="ssh -i $D/deploy_key -o IdentitiesOnly=yes -o BatchMode=yes"
    export GIT_AUTHOR_NAME=blinkywink GIT_AUTHOR_EMAIL=blinkywink@users.noreply.github.com
    export GIT_COMMITTER_NAME=blinkywink GIT_COMMITTER_EMAIL=blinkywink@users.noreply.github.com
    rm -rf "$D/out/remote" && mkdir -p "$D/out/remote"
    if git -C "$CAT" fetch -q --depth 1 origin "+refs/heads/$BRANCH:refs/remotes/origin/$BRANCH" 2>/dev/null; then
        git -C "$CAT" show "origin/$BRANCH:community.json" > "$D/out/remote/community.json" 2>/dev/null || true
        git -C "$CAT" show "origin/$BRANCH:status.json" > "$D/out/remote/status.json" 2>/dev/null || true
    fi
    # FORCE_PUSH=1 pushes even when nothing changed.
    if [ "${FORCE_PUSH:-0}" != 1 ] && "$PY" -I - "$D/out" <<'EOF'
import json, sys
from pathlib import Path
out = Path(sys.argv[1])
def load(p):
    try:
        return json.loads(p.read_text('utf8'))
    except Exception:
        return None
def strip(c):
    return {k: v for k, v in c.items() if k not in ('updated', 'details_updated')} if isinstance(c, dict) else c
same = strip(load(out / 'community.json')) == strip(load(out / 'remote' / 'community.json')) \
    and load(out / 'status.json') == load(out / 'remote' / 'status.json')
sys.exit(0 if same else 1)
EOF
    then
        say "community.json and status.json unchanged; nothing pushed."
    else
        BLOB_C=$(git -C "$CAT" hash-object -w "$D/out/community.json")
        BLOB_S=$(git -C "$CAT" hash-object -w "$D/out/status.json")
        TREE=$(printf '100644 blob %s\tcommunity.json\n100644 blob %s\tstatus.json\n' "$BLOB_C" "$BLOB_S" | git -C "$CAT" mktree)
        SUMMARY=$("$PY" -I -c 'import json,sys; c=json.load(open(sys.argv[1],encoding="utf8")); print(c.get("indexed"), "of", c.get("total"), "BTD6 mods")' "$D/out/community.json")
        COMMIT=$(git -C "$CAT" commit-tree "$TREE" -m "Community: $SUMMARY (indexer $(date -u +%FT%TZ))")
        if git -C "$CAT" push -q -f origin "$COMMIT:refs/heads/$BRANCH"; then
            say "Pushed $BRANCH: $SUMMARY."
        else
            notice "Push to the catalogue's $BRANCH branch failed (deploy key / network); the next run retries."
            { echo "RustTD6 community indexer, $(date -Is):"; printf -- '- %s\n' "${NOTICES[@]}"; } > "$D/NOTICE.txt"
        fi
    fi
fi

say "Run ends."
[ ${#NOTICES[@]} -eq 0 ]
