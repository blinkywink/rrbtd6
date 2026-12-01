<p align="center">
  <img src="website/public/logo.png" alt="RustTD6 logo" width="120">
</p>

<h1 align="center">RustTD6</h1>

<p align="center">
  <strong>Bloons TD 6 on a new engine, written from scratch in Rust.</strong><br>
  Free and fan-made. Bring your own copy of the game.
</p>

<p align="center">
  <a href="https://rusttd6.com">Website</a> ·
  <a href="https://github.com/blinkywink/rrbtd6/releases/latest">Download</a> ·
  <a href="https://rusttd6.com/docs/">Mod API</a> ·
  <a href="docs/README.md">Documentation</a>
</p>

> **This repository contains code only.** It ships no Ninja Kiwi art, audio, maps or game data.
> Everything the game needs is extracted on your own PC from your own legitimately owned copy of
> Bloons TD 6, and nothing extracted from the game is ever committed or redistributed.
> RustTD6 is an unofficial project, not affiliated with or endorsed by Ninja Kiwi.

## What it is

RustTD6 aims to play identically to the original, apart from the changes listed in
[docs/DEVIATIONS.md](docs/DEVIATIONS.md). Mechanics are read from the original game's own logic,
then recorded in BTD6 and compared frame by frame.

- **Everything unlocked:** every tower, upgrade and hero from the start, with no account needed.
- **Co-op:** private, encrypted peer-to-peer rooms. A host can share their mods with the room.
- **Mods:** new towers, bloons, modes, UI and custom models. See the [Mod API docs](https://rusttd6.com/docs/).
- **Your settings:** render scale, sharpening, anti-aliasing, VSync, an FPS limit and a tidier HUD.
- **Your data stays yours:** it never changes BTD6, your save or your account.

The project is early. Towers are matched one at a time; [docs/dev/TOWERS.md](docs/dev/TOWERS.md)
has the checklist.

## Installing (players)

You need your own copy of Bloons TD 6. Everything else comes from the
[latest release](https://github.com/blinkywink/rrbtd6/releases/latest):

- **Windows:** download `RustTD6Setup.exe` and run it. If Windows warns you, choose More info, then Run anyway.
  It installs itself into `%LOCALAPPDATA%\RustTD6`, finds BTD6 (Steam or Epic), reads the art and data from your
  copy (the first time takes 10 to 30 minutes) and offers desktop and Start menu shortcuts.
- **macOS (Apple Silicon):** RustTD6 reads BTD6's Windows files, which Steam downloads on a Mac too. Unzip
  `RustTD6-macOS.zip`, drag RustTD6 into Applications and open it (the first time: right-click it, choose Open, then
  Open; or allow it under System Settings > Privacy & Security). If it can't find the Windows files it shows how to
  get them: in Steam's console (`steam://open/console`) type `download_depot 960090 960091`. Once setup has read
  them it deletes them again. It installs into `~/Library/Application Support/RustTD6`.
- **Linux:** Steam installs BTD6 through Proton, which is the Windows version RustTD6 reads. Unpack
  `RustTD6-linux.tar.gz` and run `RustTD6`. It installs into `~/.local/share/RustTD6` and offers desktop and app-menu
  shortcuts.

Start RustTD6 from its shortcut (or the app) from then on: it updates itself and the game every time, and reads your BTD6 files
again after BTD6 updates. BTD6 doesn't need to be running, and MelonLoader isn't needed. If something goes wrong,
setup retries and repairs itself first; if it still can't finish it says what to do, and `setup.log` in the install
folder has the details.

The installer and launcher only contact GitHub, python.org and PyPI. They never contact Ninja Kiwi.

## How it works

<p align="center">
  <img src="docs/images/architecture.svg" alt="The installer sets things up, extraction reads your BTD6 install into local data, and the Rust game loads that data." width="820">
</p>

| Folder | What's in it |
|---|---|
| [`renderer/`](renderer/README.md) | The playable game: simulation, graphics, menus and audio (macroquad) |
| [`engine/`](engine/README.md) | An earlier headless simulation core, used by the benchmarks and compatibility tests, not the game |
| [`coop/`](coop/README.md) | Peer-to-peer co-op |
| [`launcher/`](launcher/README.md), [`installer_mod/`](installer_mod/README.md) | The setup program and launcher (Windows, macOS, Linux), and the legacy MelonLoader installer mod |
| [`tools/`](tools/README.md) | Asset extraction from a local BTD6 install, build scripts and research helpers |
| [`mods/`](mods/README.md) | The mod API reference and an example mod |
| [`website/`](website/README.md) | The static [rusttd6.com](https://rusttd6.com) site and mod docs |
| [`research/`](research/) | Notes on the original game's formats and behaviour |
| [`benchmarks/`](benchmarks/README.md), `tests/`, `specs/` | Performance runs, conformance tests and compatibility notes |
| `vendor/` | Third-party code carried with local changes |

## Building (developers)

You need [Rust](https://rustup.rs), Python 3 and Bloons TD 6 on Windows.

1. Install Bloons TD 6 (MelonLoader isn't needed).
2. Extract the game data from your install:

   ```sh
   BTD6_DIR="<BTD6 folder>" sh tools/build_local_assets.sh
   ```

3. Build, then run `BTD6.exe`:

   ```sh
   sh tools/build_exe.sh
   ```

Run the tests with `cargo test -p btd6-game` and `python -I tools/tests/test_<name>.py`.
See [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

### macOS (development builds)

Players use the release's `RustTD6-macOS.zip`. To build one yourself with a game data folder inside it
(`local_extracted`, from the app's install folder or a Windows install), with the Xcode command line tools and
[Rust](https://rustup.rs) installed, from this checkout:

```sh
sh tools/build_macos.sh path/to/local_extracted
```

This builds `RustTD6.app` here (git-ignored) with the game's data inside it (about 3 GB);
add `--link` to link to the data folder instead. A crash leaves its reason in
`~/RustTD6-crash.log`.

### Linux (development builds)

Players use the release's `RustTD6-linux.tar.gz`. To build from source, put a `local_extracted` folder (from an
install's folder or a Windows install) into this checkout, install Rust and the X11 /
OpenGL / ALSA development packages (listed in the script), then run `sh tools/build_linux.sh`
and start `./RustTD6-linux`.

### iPhone and iPad (personal builds, sideloaded)

Built on Windows with [Zig](https://ziglang.org) as the linker and an iPhoneOS SDK folder:

```sh
rustup target add aarch64-apple-ios
sh tools/build_ios.sh path/to/iPhoneOS.sdk
```

This makes an unsigned `RustTD6.ipa` (git-ignored, about 3 GB) for a sideloading tool to sign and
install. Taps act as mouse clicks. Mods and custom music go in the app's folder in the Files app.

## License

The code in this repository is available under the [MIT License](LICENSE). The license doesn't
cover Bloons TD 6 or anything extracted from it, which remain the property of Ninja Kiwi. Code in
`vendor/` and the fonts in `website/public/fonts/` keep their own licenses.
