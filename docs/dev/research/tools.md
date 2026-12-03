# Tools

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

## Tools

- **Compare recordings**: `sh tools/rec/compare.sh wizard sub` (pending sets),
  `sh tools/rec/compare.sh --root dart boomerang` (top-level), `sh tools/rec/compare.sh --one
  pending/wizard/wizard_005.rec` (one, with the first-difference report). In `renderer/`,
  `RRBTD6_REC_AT=a..b` dumps the clone's bloons / darts / towers per roundTime for that range.
  Compare only CHIMPS (`mode=Clicks`) recordings: Monkey Knowledge is on in the owner's
  Standard games and absent in the clone.
- **Recording format** (`research/dumps/recordings/**.rec`): `F frame roundTime round cash`,
  `B id kind distance x y hp`, `W towerId weaponIndex lastEmission animStart rateFrames
  missedRate rotation x y`, `P id x y pierce rotation startX startY ...`, `H projectile bloon
  ...` (hits). Game coordinates; the clone's y is flipped.
- **Record in the real game**: `sh tools/mod/record.sh tools/mod/scenarios/<name>.json` (one
  launch per scenario, kills the game, replaces the Monkey Meadow save). First check
  BloonsTD6 isn't running (the owner may be playing). The game's `Mods` folder must hold only
  `SimRecorder.dll` (and `RustTD6SetupPreview/`); the owner's own mods (Mod Helper,
  HiddenIdentities) live in `DisabledMods` while recording. New recordings carry `# seed`
  (the game's random seed); copy them into `research/dumps/recordings/pending/<set>/`.
  Menu screenshots: a scenario with `"menu": "<MenuName>"`, optional `"menu_clicks"`.
  Rebuild the recorder after editing it: `sh tools/mod/build.sh`.
  Never let a scenario reach a game's last round end (CHIMPS round 100): the win still reached
  RewardsUI and gave the owner an Insta Monkey on 2026-11-02 (wizard_500_bad, now capped at
  7400 frames, before round 100's end at 7498).
- **Decompile**: `python tools/il2cpp/decompile.py "Type::Method"` (or a VA; it uses the newest Ghidra under
  tools/external/ghidra: the project is saved by 12.2 and 12.1.4 refuses it, every function then "missing"),
  `python tools/il2cpp/methods_of.py "Type"`, offsets in `research/dumps/field_offsets.json`,
  string/float literals `python tools/il2cpp/literal.py 0x...`, the class behind a TypeInfo slot
  `python tools/il2cpp/type_usage.py 0x...`. A vtable call at offset X is
  slot (X - 0x138) / 16.
- **Game data**: after editing `tools/assets/build_game_data.py`, regenerate with
  `ROOT=$(tail -c 4 local_extracted/game_model/sim_model.bytes | python -I -c "import
  sys,struct;print(struct.unpack('<i',sys.stdin.buffer.read())[0])"); python -I
  tools/assets/build_game_data.py local_extracted tutorial "$ROOT"`.
- **Performance**: `sh tools/simbench.sh` (five sim_bench runs of the test exe, late-game step
  averages; noisy, compare sorted medians). Profile without admin rights:
  `python -I tools/sample_prof.py -- <exe> sim_bench --ignored --nocapture` (build the test exe
  with `CARGO_TARGET_DIR=../target/prof CARGO_PROFILE_RELEASE_DEBUG=limited` for names; samply
  needs elevation here). Frames: `python -I tools/benchmark_frames.py --exe BTD6.exe --round 200
  --baseline-only --pairs 1 --frames 8000`, add `--profile` (with a game build from
  `CARGO_TARGET_DIR=target/gameprof CARGO_PROFILE_GAME_DEBUG=limited cargo build --profile game
  -p btd6-game`) for a `<label>.prof` report. `RRBTD6_BIDX_CHECK=1` checks every bloon index
  lookup against a scan (run the regression with it after touching bloon list mutation).
- **Build the game**: `RUST_MIN_STACK=268435456 CARGO_BUILD_JOBS=2 sh tools/build_exe.sh`
  (BTD6.exe in the project folder). If a build fails with a linker "unresolved external" after
  a crash, delete `target/game/game/incremental/btd6_game-*` and build again.
