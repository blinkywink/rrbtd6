# Contributing

Thanks for helping out. A few rules keep the project accurate and legally clean.

## The two hard rules

1. **Never commit anything from the game.** That means art, audio, maps, game data, dumps and
   recordings. `local_extracted/` and `research/dumps/` are git-ignored for this reason. Check
   `git status` before you commit.
2. **Match the real game.** A behaviour should come from the original game's logic or a recording of
   it, not a guess. Anything that differs on purpose goes in [docs/DEVIATIONS.md](docs/DEVIATIONS.md).
   If something isn't exact yet, say so in a comment (the code marks these `STAND-IN`).

## Setting up

Follow [Building](README.md#building-developers). Extraction needs your own copy of BTD6.

Most changes (launcher, co-op, mods, menus, saves, settings, the website) can be built and tested
without BTD6 or its extracted data. You need [Rust](https://rustup.rs) and, per system:

- **Linux:** the X11, OpenGL and ALSA development packages, e.g. on Debian or Ubuntu
  `sudo apt install build-essential pkg-config libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev`
  (Fedora and Arch: see the top of `tools/build_linux.sh`).
- **macOS:** the Xcode command line tools (`xcode-select --install`).
- **Windows:** nothing more. Run the `sh` commands below from Git Bash (it comes with Git for
  Windows); PowerShell and cmd can't run `.sh` files.

Without `local_extracted/`, `sh tools/check.sh --rust` skips the game tests that need the game's
data (listed in `.github/game-data-tests.txt`), as the pull request checks do. A new test that needs
the data should skip itself when the file is missing; list it there only when it can't.

## Before opening a pull request

Run what your change touches:

```sh
cargo check --workspace
cargo test -p rrbtd6-launcher -p rrbtd6-coop
sh tools/check.sh --rust
```

`check.sh` runs every Python test in `tools/tests/` and `cargo test` for the game, printing one line
per test file and only the end of a failing log.

- A change to a setup step needs its version bumped in `STEP_VERSIONS` (`tools/extract_all.py`), so
  existing installs pick it up.
- A new export has to run from `tools/extract_all.py`, or a fresh install won't get it.
- A change to the mod API needs [mods/README.md](mods/README.md) and the website docs updated
  (`python website/build_docs.py`).
- If it can only be checked in-game, add it to [docs/dev/TO_TEST.md](docs/dev/TO_TEST.md).

## Style

Match the code around you. Keep comments for what the code can't say, such as which method of the
original game a behaviour comes from. Keep each commit to one change, with a message that says what
changed for the player or developer.

## Reporting bugs

Use the [bug report form](https://github.com/blinkywink/rrbtd6/issues/new?template=bug_report.yml).
Include the steps to reproduce, versions, system and enabled mods. For setup
failures, check `setup.log` in the RustTD6 install folder. For crashes, the launcher
offers the newest report in the `logs` folder on the next start (`crash-<number>.txt`). Share the relevant excerpt after removing
private details. Leave out game files.
