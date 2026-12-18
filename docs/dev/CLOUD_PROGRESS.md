# Cloud overnight run: progress

Started 2026-12-18 10:02 UTC by a cloud Claude session. One PR per task, each from fresh origin/main.
Status: todo / in progress / PR #n / merged / done on main / blocked: reason.

Note: GitHub main is 0.873. The work from PRs 52-65 (crash reports, settings migrations, graphics fallback,
UI translations, launcher scaling...) was applied by hand on the owner's local main and isn't on GitHub yet, so
these PRs are based on GitHub main and name the overlap in their bodies.

| # | Task | Status | Notes |
|---|------|--------|-------|
| 1 | Log redaction | PR #66 | coop/src/redact.rs; setup.log, crash log, mod logs. crash_report.rs (#61, local only) needs a 1-line call, in the PR body. |
| 2 | Crash dialog never blocks non-interactive runs | PR #67 | message_box guarded by dialogs_allowed() (tests, CI, ssh, no display, RRBTD6_NO_DIALOG/REC/AUTOTEST); headless integration test. Covers #64's zenity once merged. |
| 3 | Presets / Custom Match store tests | PR #68 | Per-preset recovery from a damaged file (copy kept), bare-list/older files, overwrite trims, Save on a gone preset asks for a name; 10 tests; .github/game-tests/presets.txt |
| 4 | Co-op decode fuzz + VERSION handshake message | PR #69 | Wire decode fuzz + version refusal already on main (PR #51 hardening.rs); added fuzz for invites, room codes, saved secrets; fixed '+' in decode_secret |
| 5 | Settings robustness (backups, partial writes) | PR #70 | Backup/restore already on main (PR #49); fixed fs::copy backups that a full disk could cut short (profile, tower XP) and leftover .tmp on failed saves; /dev/full tests |
| 6 | Clippy: launcher, coop, non-sim renderer | PR #71, #72, #73 | Batches: mod/community files, co-op/account/save files, menus/UI. launcher+coop already clean (is_multiple_of fix in #66). Left out: game.rs, game/*, maps, visuals, main.rs, files touched by #68/#70 |
| 7 | Cross-platform setup edge cases | PR #75 | Launcher: pre-2021 libraryfolders.vdf, non-UTF-8 vdf, folder errors say why. Most edge cases (spaces/unicode, flatpak, path length) already tested on main |
| 8 | Translations for RustTD6-only strings | PR #76 | Profile screen, mods popup title, save mod buttons, account/event texts in 19 langs; test that every lang::ours literal has a row. Merges cleanly with #65. |
| 9 | Mod API docs check | PR #77 | Every SDK item documented (deny(missing_docs)); new Rust SDK reference page with compiled examples calling every function; test + mod-sdk CI job |
| 10 | Website progress page: speed, mobile, layout | PR #78 | Long row names wrapped instead of cut with ...; count column fits 905/1179 on phones; test: page current, same-site only, <220 KB. Header PNGs oversized (from tools/assets, not touched) |
| 11 | CI guard for recording scripts | PR #79 | 4 tools/rec scripts now grep profile test:true (plain game bin would win once an integration test exists); tools/check_test_exe_pick.py + game-mods job runs it on the real build JSON |
| 12 | Saved games versioning (owner's new wording, 10:07 UTC: versioned saves, convert old ones on load, a clear "couldn't be loaded" message with start fresh, temp file + swap) | PR #80 | format 2 + 1->2 conversion, unreadable save -> message + Start Fresh (keeps .damaged.json), atomic writes |
| 13 | cargo audit / deny in CI (warn only) | PR #81 (+#82-#84 bumps) | cargo deny weekly + on dep PRs, warn only; advisories listed below; sim deps (serde/serde_json) not bumped |
| 14 | Mods catalogue CI (rusttd6-mods) | rusttd6-mods PR #1 | index.json + release zips (download, sha, unpack, mod_check) + community lists public fields only; daily |
| 15 | Co-op lobby logic tests | PR #85 (part); rest blocked | rules-sync test done; blocked: OdysseyNoHeroIcon, mod-settings and Double Cash/Fast Track sync aren't on GitHub main (likely Evan's local main) |
| 16 | DEVIATIONS.md check | PR #86 | Fixed ~25 stale entries; unconfirmable ones listed under DEVIATIONS check |

## Dependency advisories (cargo deny, 2026-12-18)

Crates marked "sim" are used by the game/simulation crate code paths: not bumped (determinism risk).

| Advisory | Crate | Used by | Fix | Plan |
|---|---|---|---|---|
| RUSTSEC-2026-0367, -0368, -0369, -0429, -0545, -0548 | zip 2.6.1 | launcher (extracts its own release zips), mod catalogue | only in zip 9 (major) | owner decision |
| RUSTSEC-2026-0649, -0650, -0659 | serde_json 1.0.154 | sim, coop, launcher | >=1.0.157 | not bumped (sim) |
| RUSTSEC-2026-0391 | zstd 0.13.3 | packed assets, animations | ^0.13.4 | skipped: needs libzstd 1.6 (C lib); our read::Decoder/decode_all use isn't affected |
| RUSTSEC-2026-0398, -0403 | zstd-safe 7.3.0 | same | ^7.4.0 | skipped with zstd (legacy-frame bug is in write::Decoder, unused) |
| RUSTSEC-2026-0592 | url 2.5.8 | co-op (iroh), launcher (ureq) | >=2.5.9 | PR #82 |
| RUSTSEC-2026-0620 | curve25519-dalek 5.0.0 | co-op (iroh); AVX-512 backend only, not enabled | >=5.1.0 | PR #83 |
| yanked | serde / serde_core / serde_derive 1.0.229 | everything (sim) | newer 1.0.x | not bumped (sim) |
| yanked | pin-project-lite 0.2.17 | co-op/async | newer 0.2.x | PR #84 |

## Extra tasks (added after the list)

| # | Task | Status | Notes |
|---|---|---|---|
| E1 | Flaky mod_updates stop test | PR #74 | Race on the shared update state between tests (15/60 runs failed); tests now take turns. Turned #70's CI red |

## DEVIATIONS check (task 16): entries I couldn't confirm

- In-game-only details: the "+" buttons, sort order, "Mailbox Empty" text, accolade button (need the game running with data).
- Sections 5 (account login) and 6 (official co-op servers) are still "planned" with no code; section 6's server part conflicts with section 11 (no sign-in). Owner call whether to drop them.
- Section 13: custom maps as "future work" while mod_maps.rs exists; unclear what is still planned.
- Memory failsafe: the hard limit is Windows-only in mem_guard.rs; the doc doesn't say so. Didn't change it without checking other OSes.
- Setup timing / proof numbers need local_extracted.
- Heading numbering: no "## 12" and two "## 16"; left alone so "see section N" references keep working.
| E2 | Flaky co-op test | PR #87 | Flaky co-op test: stop flag cut off the host's goodbye; Leave now gets 1.5 s grace |
| E3 | Hotkeys | PR #88 | Hotkeys: 6 tests for keybinds.rs; a newer action's default no longer doubles up with a saved key |
| E4 | Mod projectile templates (mod_spawn.rs) | PR #89 | Mod projectile templates (mod_spawn.rs): 4 tests for the load-time checks and resolving |

## Summary

1. All 16 tasks have a PR: rrbtd6 #66-#86 (6 took three PRs, 13 took four) and rusttd6-mods #1 (task 14).
2. All merged, including #71-#73 (clippy batches) and #90 (crash-report test fix), by 18:37 UTC.
3. Extra: #87 fixes the flaky co-op test (the host's goodbye was cut off, so guests saw "Host disconnected").
4. Extra: #88 hotkeys tests, and a newer action's default key no longer fires next to a key the player saved.
5. Extra: #89 tests for mod projectile template checks. E1 (#74) merged earlier.
6. Blocked in task 15: the OdysseyNoHeroIcon path, mod-settings sync and Double Cash / Fast Track flags don't exist on main yet.
7. Owner decision: zip 2.6 advisories only fixed in zip 9 (a major bump in the launcher's extract code).
8. Not bumped on purpose: serde, serde_json (sim uses them), zstd (fix needs libzstd 1.6; our use isn't affected).
9. DEVIATIONS.md: entries I couldn't confirm are listed above (in-game details, planned sections 5 and 6, numbering).
10. Hand tests are in each PR body (moved out of docs/dev/TO_TEST.md at the owner's ask).
12. macOS runners sometimes cancel the 15-minute tools job while queued; a rerun fixes it.
13. Nothing here touches renderer/src/game.rs, game/*, maps, bosses, visuals or the recorder.

- 12:40 UTC follow-up on owner review: #79 reworked (tools/rec/pick_test_exe.py parses cargo JSON; four rec scripts use it). Hand tests moved from docs/dev/TO_TEST.md into PR bodies for #69, #70, #75, #76, #77, #79, #85, #87, #88.
- 13:15 UTC: PRs 69, 70, 75-77, 82-89 all merged. #79 (recording scripts' JSON picker) is the only open PR of mine besides 71-73 (held by owner); main merged into it twice to clear conflicts, CI running.
- 13:40 UTC: #79's game-mods failure is a test that fails on main too (headless crash test looked for the old RustTD6-crash.log; 0.874 moved reports to logs/crash-*.txt). Fixed in #90 (test-only). Commented on #79.
- 13:19 UTC: #79 merged. Open: #90 (test fix, green), 71-73 held.
- 13:45 UTC: owner asked on #71 to rebase now the release is out: rebased (kept main's control_button), clippy --fix rerun on its 19 files, 670 tests pass / same 9 data tests fail. 72, 73 still waiting.
- 14:03 UTC: rebased #72 (clean, no new fixes needed) and rebuilt #73 on main (frontend.rs/hud.rs conflicted, so reset to main, reran clippy --fix on its 15 files plus the spacing fixes). Both 670 pass / same 9 data tests fail. Open now: 71, 72, 73, 90; game-mods red on 71-73 until #90 merges.
- 14:51 UTC: #90 merged; merged main into #71, #72, #73 so game-mods picks up the fixed crash test.
- 18:37 UTC: #71, #72, #73 merged. No open PRs of mine left.

## Run 3 (2026-12-18, 18:14 UTC brief), stopped at 19:05 UTC on Evan's "find a stopping point"

1. #71, #72, #73 green (71's macOS job had been cancelled in the queue; re-ran) and merged.
2. #91 (merged): an older-protocol co-op peer gets the update message, not a desync. GitHub main is still VERSION 32, so the test uses VERSION-1.
3. #92 (merged): presets round-trip, old files, bad mod settings. Double Cash / Fast Track flags aren't on GitHub main: not covered.
4. Panics on file input: launcher and coop clean; #93 jukebox (merged); #94 mod content/tiers wrong JSON shape (rebased on main after #73).
5. Tests for untested modules: #95 startup.rs, #96 event_details.rs, #97 geraldo_shop.rs (plus an odd runtime file no longer crashes).
Left: the other untested modules are drawing code needing a window or game data (map_gizmos, instanced, coop_end, coop_defeat, level_up, sim_thread). Not started.
