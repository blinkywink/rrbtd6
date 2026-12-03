# Handoff old rules

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

# Handoff: continue exactly where the last session stopped

Every session working on rrbtd6 reads this first and keeps it current. The goal now is making
every tower's simulation **exact**: each recording of the real game matches the clone frame for
frame. A session can run out of context at any moment, so progress is saved in small steps:

1. Pick the top item of **Now** (below). Work on it.
2. As soon as something is verified (a recording newly matches, a rule is confirmed in the
   decompile, or a dead end is ruled out): update **Status**, **Now** and **Log** in this file,
   then run `sh tools/checkpoint.sh "<one line: what changed>"`. That commits on `master` in
   this folder, so the next session sees it immediately. Don't wait for a big batch.
3. Never leave work only in your head: a half-finished idea goes in **Now** as notes
   (file:line, decompile address, recording + roundTime) and gets checkpointed.

Work directly in `C:\Users\Admin\Desktop\rrbtd6` on `master`. No worktrees, no new branches,
no `git push` of branches. Every commit is published to the public repo (owner, 2026-11-23: "we are
committed to the public repo, not just the local machine"): `tools/checkpoint.sh` runs
`tools/publish.sh` after committing; after a plain `git commit`, run `sh tools/publish.sh`. The
iOS IPA is never published.

Versions (owner, 2026-11-24): `VERSION` at the root (0.651 to start). CI tests and builds every
push, but a GitHub release (tag `v<VERSION>`, title "Version <VERSION>", shown on the website) is
made only when VERSION has none yet, and that deletes every older release. Raise it by 0.001 for a
player-facing update (small steps: the numbers must last until 1.0); 1.0 only once everything looks
and plays exact with co-op working, on the owner's word. `version.json` keeps "build" (the run
number) rising for installed launchers.

POWERS (2026-11-27): scenarios take "powers": [{id, frame, x, y}] (SimRecorder: UnityToSimulation.ActivatePower after that frame, `# power frame id x y`; the harness queues it); pending/powers has the nine Powers the clone builds (Super Monkey Storm, Monkey Boost, Thrive, Dart Time, Cash Drop, Road Spikes, Glue Trap, MOAB Mine, Camo Trap): 9/9 exact once a Power acts at the start of the next step (Game.queued_powers, HYPOTHESIS P-POWERQUEUE; the UI now queues too via queue_power; co-op's Action::Power still uses use_power at once). Tower Powers (placed as their power_towers TowerModel): Banana Farmer, Tech Bot, Portable Lake, Energising Totem exact; Cave Monkey: the game made no tower at all (no W lines for it), likely the recording profile owns none (an event Power) so ActivatePower does nothing; recordings dropped. Pontoon (Logs water) exact.


## Ground rules (from the owner)

- (2026-11-01) "Done" = fully exact: bloons AND projectile positions bit-identical (float drift
  isn't done). One tower at a time, one session; re-record that tower's scenarios with `# seed`
  just before working on it (only Ninja has seeds for all; Wizard half).

- Never guess: every behaviour comes from the decompiled game or a recording. Unproven rules are
  marked `HYPOTHESIS P-NAME:` in comments; verified ones cite `VERIFIED-DISASM @0x...` or the
  recording that shows them. The only intended differences are in DEVIATIONS.md.
- Don't ask the owner which task is next: take the top of **Now**. Only stop for real blockers.
- Commit whole files, including other sessions' old uncommitted work in them, as long as it
  builds and the regression below doesn't drop.
- Everything is unlocked; Monkey XP is display only. No tower or upgrade locks.
- NK online calls: allowed for features, never in bursts.
- Memory files live in `C:\Users\Admin\.claude\projects\C--Users-Admin-Desktop-rrbtd6\memory\`.

