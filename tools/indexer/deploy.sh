#!/bin/bash
# Install / update the community indexer on a Linux host from this checkout (run on the PC, Git Bash):
#     tools/indexer/deploy.sh <user>@<indexer host>              # tools, units, game files if changed
#     tools/indexer/deploy.sh <user>@<indexer host> --game-only  # after a BTD6 update: game files only
#     tools/indexer/deploy.sh <user>@<indexer host> --seed-data  # also copy research/dumps/community (once)
# The game files (GameAssembly.dll, global-metadata.dat) go to the host's private ~/rusttd6-indexer/game
# (0700), never into a repository; they are copied only when their SHA-256 differs from the host's copy.
# README: tools/indexer/README.md.
set -euo pipefail
HOST=${1:?usage: deploy.sh user@host [--game-only] [--seed-data]}
shift
GAME_ONLY=0; SEED=0
for a in "$@"; do
    case $a in --game-only) GAME_ONLY=1 ;; --seed-data) SEED=1 ;; *) echo "unknown option $a" >&2; exit 2 ;; esac
done
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BTD6=${BTD6_DIR:-"/c/Program Files (x86)/Steam/steamapps/common/BloonsTD6"}
R='~/rusttd6-indexer'
META_REL=BloonsTD6_Data/il2cpp_data/Metadata/global-metadata.dat

ssh "$HOST" "mkdir -p $R/game/BloonsTD6_Data/il2cpp_data/Metadata $R/tools/assets $R/tools/il2cpp $R/data $R/logs ~/.config/systemd/user && chmod 700 $R $R/game"

# Game files, only when changed.
for f in GameAssembly.dll "$META_REL"; do
    here=$(sha256sum "$BTD6/$f" | cut -d' ' -f1)
    there=$(ssh "$HOST" "sha256sum $R/game/$f 2>/dev/null | cut -d' ' -f1" || true)
    if [ "$here" != "$there" ]; then
        echo "Copying $f (changed)."
        scp -q "$BTD6/$f" "$HOST:rusttd6-indexer/game/$f.tmp"
        ssh "$HOST" "mv $R/game/$f.tmp $R/game/$f && chmod 600 $R/game/$f"
    else
        echo "$f unchanged."
    fi
done
[ "$GAME_ONLY" = 1 ] && exit 0

scp -q "$ROOT/tools/assets/index_community_mods.py" "$HOST:rusttd6-indexer/tools/assets/"
scp -q "$ROOT/tools/il2cpp/codegen.py" "$ROOT/tools/il2cpp/metadata_v39.py" "$ROOT/tools/il2cpp/literal.py" "$HOST:rusttd6-indexer/tools/il2cpp/"
scp -q "$ROOT/tools/indexer/run.sh" "$ROOT/tools/indexer/sign-in.sh" "$HOST:rusttd6-indexer/"
scp -q "$ROOT/tools/indexer/systemd/rusttd6-indexer.service" "$ROOT/tools/indexer/systemd/rusttd6-indexer.timer" "$HOST:.config/systemd/user/"
if [ "$SEED" = 1 ]; then
    tar -C "$ROOT/research/dumps/community" -cf - state.json details.json packages | ssh "$HOST" "tar -C $R/data -xf -"
fi
ssh "$HOST" bash -s <<'EOF'
set -euo pipefail
R=~/rusttd6-indexer
chmod 755 $R/run.sh $R/sign-in.sh
[ -x $R/venv/bin/python ] || python3 -m venv --without-pip $R/venv
[ -f $R/deploy_key ] || ssh-keygen -q -t ed25519 -N '' -C rusttd6-indexer-deploy -f $R/deploy_key
if [ ! -d $R/catalogue/.git ]; then
    GIT_SSH_COMMAND="ssh -i $R/deploy_key -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=accept-new" \
        git clone -q --depth 1 git@github.com:blinkywink/rusttd6-mods.git $R/catalogue \
        || echo "Catalogue clone failed: add $R/deploy_key.pub as a write deploy key to blinkywink/rusttd6-mods, then deploy again."
fi
loginctl show-user "$USER" -p Linger | grep -q yes || loginctl enable-linger "$USER"
systemctl --user daemon-reload
systemctl --user enable --now rusttd6-indexer.timer
EOF
echo "Deployed to $HOST. Sign in once: ssh -t $HOST ~/rusttd6-indexer/sign-in.sh"
