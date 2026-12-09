#!/bin/bash
# One community-mods indexer run on the indexer host (Linux, ~/rusttd6-indexer; tools/indexer/README.md).
# Started by rusttd6-indexer.timer (every 12 h); never two at once (flock). Steps:
#   1. --check-install (no network): the client parameters are still readable from game/.
#   2. --session-status (no network): a usable session, else skip NK and leave a notice.
#   3. index mods: rebuild the first 5,000 of each sort (most upvoted, most played, newest), 100 per
#      search, one search every 8 s; then the same for the challenges and maps indexes (own state
#      files).
#   4. optional (DETAILS=1 in config.env): --details for new / changed mods (NK's public CDN).
#   5. --publish (community.json, mods/, challenges/ and maps/ chunk files, status.json), then force-push them as
#      ONE orphan commit to the catalogue's `community` branch, only when something but the run
#      timestamps changed.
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
IXC=("$PY" -I "$D/tools/assets/index_community_mods.py" --game "$D/game" --index challenges --state "$D/data/challenges_state.json")
IXM=("$PY" -I "$D/tools/assets/index_community_mods.py" --game "$D/game" --index maps --state "$D/data/maps_state.json")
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
    say "Indexing challenges (search pages, 8 s apart)."
    "${IXC[@]}" --gap 8 </dev/null || notice "The challenges pass stopped early (see the run log); the next run resumes."
    say "Indexing maps (search pages, 8 s apart)."
    "${IXM[@]}" --gap 8 </dev/null || notice "The maps pass stopped early (see the run log); the next run resumes."
else
    say "Listing pass skipped."
fi

if [ "$DETAILS" = 1 ] && [ -s "$D/data/state.json" ]; then
    say "Details for new / changed mods (public CDN)."
    "${IX[@]}" --details </dev/null || notice "The details pass stopped early (see the run log); the next run resumes."
fi

rm -rf "$D/out/community.json" "$D/out/mods" "$D/out/challenges" "$D/out/maps"
if [ -s "$D/data/state.json" ] && "${IX[@]}" --publish "$D/out"; then
    :
else
    notice "Nothing to publish (no indexed state yet, or --publish failed)."
fi
if [ -s "$D/data/challenges_state.json" ]; then
    "${IXC[@]}" --publish "$D/out" || notice "The challenges listing could not be written (see the run log)."
fi
if [ -s "$D/data/maps_state.json" ]; then
    "${IXM[@]}" --publish "$D/out" || notice "The maps listing could not be written (see the run log)."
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

# Publish: everything in out/ (community.json, mods/, challenges/, maps/, status.json) as one orphan commit,
# only when it differs from the branch ignoring the run timestamps ("updated").
if [ -s "$D/out/community.json" ] && [ -d "$CAT/.git" ]; then
    export GIT_SSH_COMMAND="ssh -i $D/deploy_key -o IdentitiesOnly=yes -o BatchMode=yes"
    export GIT_AUTHOR_NAME=blinkywink GIT_AUTHOR_EMAIL=blinkywink@users.noreply.github.com
    export GIT_COMMITTER_NAME=blinkywink GIT_COMMITTER_EMAIL=blinkywink@users.noreply.github.com
    rm -rf "$D/remote" && mkdir -p "$D/remote"
    if git -C "$CAT" fetch -q --depth 1 origin "+refs/heads/$BRANCH:refs/remotes/origin/$BRANCH" 2>/dev/null; then
        git -C "$CAT" archive "origin/$BRANCH" | tar -x -C "$D/remote" 2>/dev/null || true
    fi
    # FORCE_PUSH=1 pushes even when nothing changed.
    if [ "${FORCE_PUSH:-0}" != 1 ] && "$PY" -I - "$D/out" "$D/remote" <<'EOF'
import re, sys
from pathlib import Path
def tree(root):
    root = Path(root)
    return {f.relative_to(root).as_posix(): re.sub(r'"(updated|details_updated)": [^,\n]*', '"updated": 0', f.read_text('utf8'))
            for f in sorted(root.rglob('*')) if f.is_file()}
a, b = tree(sys.argv[1]), tree(sys.argv[2])
sys.exit(0 if a == b else 1)
EOF
    then
        say "Nothing but run timestamps changed; nothing pushed."
    else
        export GIT_INDEX_FILE="$D/out.index"; rm -f "$GIT_INDEX_FILE"
        (cd "$D/out" && find . -type f | sed 's|^\./||' | sort) | while read -r rel; do
            blob=$(git -C "$CAT" hash-object -w "$D/out/$rel") && git -C "$CAT" update-index --add --cacheinfo "100644,$blob,$rel"
        done
        TREE=$(git -C "$CAT" write-tree)
        rm -f "$GIT_INDEX_FILE"; unset GIT_INDEX_FILE
        SUMMARY=$("$PY" -I -c 'import json,sys
def n(p):
    try:
        return json.load(open(p,encoding="utf8"))["sorts"]["upvotes"]["count"]
    except Exception:
        return None
print(n(sys.argv[1]), "mods,", n(sys.argv[2]), "challenges,", n(sys.argv[3]), "maps (first sort)")' "$D/out/mods/meta.json" "$D/out/challenges/meta.json" "$D/out/maps/meta.json")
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
