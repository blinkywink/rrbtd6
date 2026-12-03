# Handoff: current state and what to do next

Short on purpose (keep it under ~4k tokens). Current status and priorities only; details live in
the topic files below. When you finish or learn something: one line here (status/priority), the
detail in the topic file. Never paste logs or long investigations into this file.

Goal: RustTD6 exact to BTD6 **58.0** (57.4 is no longer a target). Every recording of the real
game must match the clone frame for frame; UI, visuals and setup must match the game except the
intended differences in `docs/DEVIATIONS.md`.

## Workflow (owner rules)

- Work in `C:\Users\Admin\Desktop\rrbtd6` on `master`. No worktrees, no branches, no pushing branches.
- Commit only your own paths (`git commit -- <paths>`); whole files are fine if they build.
  `sh tools/checkpoint.sh "<line>" <your paths>` commits only those (+ HANDOFF); run `sh tools/publish.sh`
  once per batch, not per commit. VERSION +0.001 once per batch of player-facing fixes; 1.0 only
  on the owner's word. The iOS IPA is never published.
- Never guess: behaviour comes from the decompile or a recording. Unproven rules are
  `HYPOTHESIS P-NAME:` (with an `RRBTD6_NO_<NAME>` switch); proven ones cite
  `VERIFIED-DECOMP @0x...` or the recording.
- Before a commit that touches `renderer/src/game.rs`: `sh tools/rec/compare.sh --root dart boomerang`
  plus the sets you touched; no set may drop (baseline below). Unit tests: `sh tools/check.sh`.
- Everything unlocked; Monkey XP display only. NK online calls allowed, never in bursts.
- Recording opens the real game on the 2nd monitor, muted; warn the owner first; discard runs they touched.
- Agents, models and token rules: `CLAUDE.md` (one main agent; cheap models for subagents).

## Who owns what (two sessions share this checkout)

- Sim session ("Continue previous agent work"): simulation, Bloonscrapper, 58.0 balance in
  game.rs, SimRecorder / recordings, matching.
- Other session: setup / extraction, BTD6_VERSION, launcher, mods (importer, Mod Editor, Mods
  screens), UI, website, CI.
Message the other session before editing its files.

## Status (2026-12-02)

- **Recordings:** live per-set counts are in `website/regression_last.txt` (written by every
  compare.sh run; authoritative, don't copy counts here). All 57.4 tower sets were full; the
  per-tower notes are in `docs/dev/research/sim/tower-status.md`.
  Not full at the last run: sky 26/39 and druid 23/35 (58.0 wind rule; being re-recorded), mk_sub
  83/92, mk_combo 14/19, mk_ab 22/25, hero_levels 280/285, lives 398/400, map_features_suspect 1/5,
  paragon_probe 8/10, mk_up 96/98, mortar 26/27, t5_maps 24/25, a few *_open sets.
- **58.0 port:** setup clean on 58.0 (Mac 430 s). Re-recording of the 363 recordings that use a
  changed tower/hero plus 147 new scenarios is queued/in progress: plan and steps in
  `research/btd6-58-recordings.md`; impact list `BTD6_58_IMPACT.md`.
- **Bloonscrapper** (58.0's new tower): port in progress, see `research/towers/bloonscrapper.md`.
- **Mods:** BTD6 Mod Editor mods import as RustTD6 mods: 22 of 41 popular real mods
  (`research/mods-import.md`, blockers: new tower families 8 mods, round sets we lack 6, heroes /
  power roots 4). Mods screens follow 58.0's Content Browser / Mod Manager / Creator Hub
  (DEVIATIONS section 7 lists what's left out). Community list: mini PC indexer every 12 h
  (`COMMUNITY_MODS.md`).
- **Release:** 0.835 published 2026-12-02. Later commits (Creator Hub, round-set import) wait for
  the next batch.

## Unattended queue (credit runs: take the first unchecked chunk; tick it with a one-line result)

Small, self-contained pieces of the bigger items below. Lanes let two runs work at once without
touching the same files: [mods] = importer / mod code (official_mods.py, mod_content.rs,
build_game_data.py); [research] = decompile reading, notes, sim (game.rs). A run given a lane takes
only that lane's chunks; edit only your own chunk's line here. New chunks get a lane tag. Each needs no owner, no recording and no
real game. Verify as CLAUDE.md says; if a chunk turns out bigger than one run, split it here.

- [x] [research] 58.0 re-read: DONE 2026-12-02 (credit runs, ~20 methods; findings in research/sim/current-notes.md: Desperado PreDegrade gone, Silas FreezeDurationSupport missing from clone, Trojan additionalCash open): the next method on the item-2 list (one per run until the list is done).
- [ ] [mods] Mods: allow the `heroes`, `power_towers`, `power_projectiles` Set roots: `validate` in
      renderer/src/mod_content.rs + SET_ROOTS in tools/assets/official_mods.py; check UEV, HGE, CRY,
      AMT in research/realmods now import (research/mods-import.md); tests: `sh tools/check.sh --only official_mods`
      and `cargo test -j 2 --bin btd6-game mod`.
- [ ] [mods] Mods: DamageStateModel removal (GSP): what build_game_data.py would need; implement if small.
- [ ] [mods] Mods: ApplyModModel (VXM): same.
- [ ] [mods] Mods: which of the Mastery / Endurance / Accelerated / Rogue round sets setup already exports
      (grep tools/assets/build_game_data.py, local_extracted/game); write the answer in
      research/mods-import.md and add the missing ones as separate chunks here.
- [ ] [research] Mods: TowerFamily research only: decompile the addresses listed in research/mods-import.md
      (TowerFamilySources.*, TowerFamilyModel.*, ModGuidScope.get_DeriveMask, the Derive lambda) and
      write the guid/rename rules there. No code.
- [ ] [research] Bloonscrapper: scrapper_000_r40's MOAB leak at rt 1834: read ApplyWindToMoab and how
      moabsBlockBloons is used (decompile), write the rules in research/towers/bloonscrapper.md.
      Port only if it's a contained change behind RRBTD6_SCRAPPER, with `compare.sh` on the scrapper set.
- [ ] [research] Bloonscrapper: HoverMovement (tiers 003-005): decompile Process @0x181056020 and its model's
      fields; transcribe the rules into research/towers/bloonscrapper.md (code in a later chunk).

## Now (top = next)

Unattended runs (claude -p, API credits): take the first unchecked chunk of the Unattended queue above instead.

0. (2026-12-02) A ~1,100-recording batch of new scenarios runs unattended: `tools/rec/after_batch.sh` (log
   `%TEMP%\states58.log`) waits for the 58 re-record, runs `rec_diff --sort`, then records the scenarios from
   `gen_state_scenarios.py` (states 822, extras 141, paragons 151, big families ~1,130: maps, random teams,
   long runs, modes, hero extras), 50 at a time, moving each chunk to the Mac (`pending/update58`) and stopping if
   C: has < 8 GB. Rules: `research/recording-rules.md`. When it ends: check the log for failed scenarios, run a
   full regression on the Mac with `compare.sh --brief` (+ `RRBTD6_BASELINE`), and list the real failures; park
   the hard ones. Monkey Knowledge cases (count the sim-changing nodes first) are not generated yet.
1. Sim: finish the 58.0 re-record (sort with `tools/rec/rec_diff.py --sort`, restore SAME druid/sky
   ones), then match the changed sets. Open: `druid_420_last` on 58.0 (Ball Lightning vs a carried
   Red's grid cell; `research/sim/open-issues.md`).
2. Sim: 58.0 code re-read list (FlagshipAttackSpeedIncrease.CanBuff and Slow.Collide (58.0 @0x180ffe470, Permafrost immunity unchanged) and GalvanizedBehavior.OnBloonDamaged done 2026-12-02, clone matches; FlightBoostAbility read 2026-12-02 (58.0 stops toggling pursuit off in Deactivate; confirm with a 58.0 Rosalia re-record, notes in current-notes); WindlashBehavior.Process and TowerManager costs done 2026-12-02 (clone matches; new additive discount is Rogue-only); ArriveAtTarget.SetTarget done 2026-12-02 (clone matches; only a de-duplicated destroy watch); RotateToTarget.Process / ApplyRotation done 2026-12-02 (clone matches; new ignoreMainAttackIfPaused is off in scrapper data); Pickup.Process done 2026-12-02 (clone matches; cursor part inlined only); FreezeNearbyWater.* done 2026-12-02 (clone matches); BloonWorthMutator.Mutate done 2026-12-02 (matches; Trojan zeroing a tagged bloon's additionalCash is open, see current-notes); ChimpsModModel.Mutate done 2026-12-02 (matches; only a mutator-cache reset added); Bloon.PreCheckDamageOutcome done 2026-12-02 (58.0 @0x180fd4160 identical to 57.4 apart from addresses, clone matches); MutatorTower.Mutate Monkey City done 2026-12-02 (58.0 also scales GiveCashOnPop flat/mult; open, see current-notes); MutatorTower.Mutate RangeSupport done 2026-12-02 (@0x18109c300, matches 57.4); MutatorTower.Mutate @0x181060500/670/730 and @0x18100be90 decompiled 2026-12-02, owners unnamed (57.4 @0x180d27500 is really ColdChainBuff.ApplyBuffToTowers, model has only bloonTypes; owner of @0x181060730 still unknown, see current-notes; twin of 57.4 @0x180d27500, a lifespan additive/mult, see current-notes); ColdChainBuffMutator.Mutate is @0x181554d60 (bloonTypes filter write, no numeric effect; the @0x181227850 in the notes was a bad address); owners of the 4 unnamed MutatorTower.Mutate inferred by layout 2026-12-02 (FreezeDurationSupport @0x181060730 = Silas L5+ x1.5 freeze duration on other towers; clone lacks it, needs a Silas+freeze-tower recording, see current-notes); DesperadoMark.PreDegrade gone done 2026-12-02 (58.0 dropped popCashMultiplier; clone already x1 via data; no change); methods whose calls changed in 58.0; FlagshipAttackSpeedIncrease,
   Slow.Collide, Windlash, TowerManager costs, ...): `research/sim/current-notes.md`.
3. Sim: Bloonscrapper exact.
4. Sim: knowledge subsets (mk_sub) and the other not-full sets above:
   `research/sim/current-notes.md`, `research/modes-and-knowledge.md`.
5. Sim: Geraldo shop items in recordings (SimRecorder `geraldo` buys nothing yet): `research/sim/current-notes.md`.
6. Mods: new tower families, missing round sets, heroes/power roots in the importer (`research/mods-import.md`).
7. UI: 58.0 SafeArea change is modelled; hand-laid-out screens may need a look (`research/sim/current-notes.md`, "58.0 UI").
8. Owner-reported items still open (check before starting; some may be done):
   `research/owner-requests.md` (Village fire flicker / buff icons and stack counts / middle-path
   ability, Alchemist buff icons, Banana pickup sound, Sandbox click-through, Beast Handler
   sub-tower jump on upgrade, Wall of Fire angle, Powers menu).

## Regression baseline (must not drop)

Every set at its last full count (see `website/regression_last.txt`). The full command list:
`research/tools.md` and `history/regression-baseline.md`. Quick pre-commit check:
`sh tools/rec/compare.sh --root dart boomerang` + touched sets (~1.5 min, RRBTD6_JOBS≈4).

## Where things are (read only what your task needs)

| Topic | File |
|---|---|
| Per-tower research (tower notes moved from this file) | `docs/dev/research/towers/<tower>.md`, longer notes `docs/dev/TOWERS.md` |
| Tower status detail (old Status table, full notes) | `docs/dev/research/sim/tower-status.md` |
| Heroes (levels, maps, Etienne, Corvus, Psi, ...) | `docs/dev/research/heroes.md` |
| Open sim issues, strict state compare, long recordings, Mac regressions | `docs/dev/research/sim/open-issues.md` |
| Notes behind "Now" items | `docs/dev/research/sim/current-notes.md` |
| Tower parity checklist | `docs/dev/research/sim/tower-parity.md` |
| Modes, Monkey Knowledge | `docs/dev/research/modes-and-knowledge.md` |
| 58.0 recording plan / impact | `docs/dev/research/btd6-58-recordings.md`, `docs/dev/BTD6_58_IMPACT.md`, `docs/dev/UPDATE_DAY.md` |
| Owner-reported requests | `docs/dev/research/owner-requests.md` |
| Solved sim problems (DONE/FIXED entries, newest first) | `docs/dev/history/sim-fixes-done.md` |
| Old checkpoint log | `docs/dev/history/handoff-log.md` |
| Tools, recorder, compare, scenarios | `docs/dev/research/tools.md` |
| Recording counts per tower/hero, retiring old ones | `docs/dev/research/recording-rules.md` |
| Asset formats (2026-11-01 change) | `docs/dev/research/extraction/asset-formats.md` |
| Mods: importer / editor / community | `docs/dev/research/mods-import.md`, `OFFICIAL_MODS.md`, `MOD_EDITOR.md`, `COMMUNITY_MODS.md` |
| Co-op, UI, visuals, maps, bosses, pets | `COOP.md`, `UI_HANDOFF.md`, `VISUALS.md`, `MAP_FEATURES.md`, `BOSSES.md`, `PETS.md` |
| Intended differences from BTD6 | `docs/DEVIATIONS.md` |
| Decompiles / dumps (not docs) | `research/dumps/decomp/`, `research/dumps/towers/` |

Find before reading: `grep -n "<name or P-NAME>" -r docs/dev` and open only the matching section.
