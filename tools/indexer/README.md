# Community indexer host

Runs `tools/assets/index_community_mods.py` every 12 hours on a small always-on Linux box and
publishes `community.json` to the catalogue repo's `community` branch, so nobody types a linking
code again until the NK session runs out (a year after sign-in). Design: docs/dev/COMMUNITY_MODS.md,
"Indexer" and "Indexer host".

## Layout on the host (`~/rusttd6-indexer`, 0700)

| Path | What |
| --- | --- |
| `tools/assets/index_community_mods.py`, `tools/il2cpp/{codegen,metadata_v39,literal}.py` | the indexer (stdlib only) |
| `venv/` | `python3 -m venv --without-pip` (no packages needed) |
| `game/GameAssembly.dll`, `game/BloonsTD6_Data/il2cpp_data/Metadata/global-metadata.dat` | the user's own BTD6 files (0600), read for the client parameter; never in a repo |
| `data/` | `state.json`, `challenges_state.json`, `maps_state.json`, `details.json`, `packages/` (resume points and CDN copies) |
| `catalogue/` | shallow clone of blinkywink/rusttd6-mods (used only as a git object store for the push) |
| `deploy_key` | ed25519 deploy key with write access to blinkywink/rusttd6-mods only |
| `logs/run-*.log` | one log per run, newest 60 kept; also in `journalctl --user -u rusttd6-indexer` |
| `NOTICE.txt` | present only when the last run needs attention (new linking code, stale game files, push failed) |
| `~/.config/rusttd6-indexer/session-community.json` | the NK session (0600, folder 0700) |

## Commands

- Install / update from the PC (Git Bash): `tools/indexer/deploy.sh <user>@<indexer host>`
  (`--seed-data` copies research/dumps/community over the host's `data/`: only before the first run).
- After a BTD6 update: `tools/indexer/deploy.sh <user>@<indexer host> --game-only` (copies the two
  game files only when their SHA-256 changed).
- Sign in (first time, then yearly): `ssh -t <user>@<indexer host> ~/rusttd6-indexer/sign-in.sh`
- Settings: `~/rusttd6-indexer/config.env` (sourced by run.sh), e.g. `DETAILS=1` adds the `--details` CDN pass (off by default: community.json has listing fields only).
- Run now: `ssh <user>@<indexer host> systemctl --user start rusttd6-indexer.service`
- Maps index, once after signing in: check the name key of a map hit (one search; prints key
  names only, no values). If the hit has none of `mapName` / `contentName` / `name` /
  `challengeName`, add the key it shows to `map_record` in tools/assets/index_community_mods.py:
  `ssh <user>@<indexer host> 'cd ~/rusttd6-indexer && venv/bin/python -I tools/assets/index_community_mods.py --game game --index maps --show-fields'`
- Timer: `systemctl --user list-timers rusttd6-indexer.timer` (03:00 and 15:00 UTC + up to 2 h
  random delay, Persistent, lingering user so it runs without a login).

## A run (`run.sh`)

flock (a second start exits at once) -> `--check-install` -> `--session-status` (no usable session:
skip NK, notice) -> list pass (the first 5,000 of each sort: most upvoted, most played, newest; 100 per search, 8 s between searches; records in no list are dropped)
-> the same for the challenges index (`--index challenges`, `data/challenges_state.json`) and the maps index (`--index maps`, `data/maps_state.json`) -> optional `--details` (DETAILS=1) -> `--publish` -> when the mods or the
status differ from the branch (run timestamps ignored), one orphan commit with `community.json`, the chunk files (`mods/<sort>/<n>.json`, `challenges/<sort>/<n>.json`, `maps/<sort>/<n>.json`, `<index>/meta.json`: 96 entries per chunk) and
`status.json`, force-pushed to `community` as blinkywink. History never accumulates on that branch.

Client URL: `https://raw.githubusercontent.com/blinkywink/rusttd6-mods/community/community.json`
(`status.json` next to it says whether the indexer needs a new linking code).
