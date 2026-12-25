# Things to test by hand

Added without a hands-on check. Tick them off (or note what's wrong) when you play. Newest at the top.

## Army War, the example mod (Claude, 2026-12-25)

Played in the cloud only on made-up towers and rounds, never with BTD6's data, art or on a real screen. Copy
`tools/mod_examples/army-war` into the Mods folder (Mods > Open Mods Folder), press Reload Mods, switch it on, start any map:

- [ ] The map fills the screen as always, with small monkeys on it. Mouse wheel over the map goes in and out where you point; the
      middle button drags. Does the map's art line up with the road the bloons walk and the land you can build on?
- [ ] The shop holds your hero and six squads, nothing else. The hero costs a tenth of its price: is it worth buying, and not too good? Do their names, prices, icons and upgrade texts all show? Any upgrade with a wrong or
      missing icon?
- [ ] With a squad in hand the whole formation shows. Place, upgrade each path to the top, retarget, sell: always one thing.
- [ ] Infantry's Special 4 and 5: does the ability turn darts of the squad into super monkeys?
- [ ] Air Force: do the planes fly and land with the squad when it's sold? Navy: only on water, with all of it afloat?
- [ ] Base Camp: do the farms pay without clicking? Do its drums, radar and Call to Arms reach the squads beside it?
- [ ] Mortars pick their own targets. Does pointing the squad somewhere (its target button) send all of them there?
- [ ] Balance: which round do you get to with one kind of squad? Too easy or too hard: the mod's settings have squad prices, how many
      bloons come for one, and the map's size. Write down what felt right.
- [ ] Frame rate at round 40 and 60, at 1x and 3x (F3 or the performance overlay).
- [ ] `cargo test --profile game -p btd6-game army_balance -- --ignored --nocapture`: with your game's data it prints how far simple
      strategies get in the normal game and in the army war.
- [ ] Save in the middle of a match and go on: the squads are back in the same places.
- [ ] Switch the mod off: the next match is the ordinary game, camera included.

## Squads and crowds for mods (Claude, 2026-12-25)

Tested in the cloud on made-up towers only. With a mod that has `mod.squad`, `mod.crowd` and `mod.shop_only`:

- [ ] A squad's members look, aim and shoot like the real towers they are, and the place where the squad was clicked shows no tower of its own.
- [ ] Buying, upgrading, retargeting and selling treat it as one tower. Its panel shows the squad's pops.
- [ ] Co-op: a squad placed by each player, a few upgrades and sales, no desync for ten rounds.
- [ ] Without such a mod nothing in the shop, the towers' panels or the rounds has changed.

## Larger worlds for mods (Claude, 2026-12-25)

Tested in the cloud on a made-up map only. With a mod that has `mod.world(4)` (the Army War example does):

- [ ] The map's art lines up with the road the bloons walk and with the land you can build on, at both ends and in the corners.
- [ ] Mouse wheel over the map: in and out where you point. Middle button: drags it. The wheel over the shop still scrolls the shop.
- [ ] Projectiles, range circles, shadows and effects are where the towers are, zoomed in and out.
- [ ] Without such a mod the wheel does nothing over the map and the picture is as it always was.

## Controller 10: the right stick with a tower in hand (Claude, 2026-12-24)

Tested in the cloud on made-up maps and towers:

- [ ] A few towers down, a Dart Monkey in hand, right stick: it hops beside the tower you mean, and the ring always shows that it fits.
- [ ] After a hop, left stick or D-pad, then A: does it end up where you want it? Is the side it lands on the one you'd pick?
- [ ] A big tower among small ones, and a water tower: a tower with no room near it is passed over. Confusing, or right?
- [ ] No towers yet: nothing happens. Let go of the right stick only after A: the new tower stays selected.
- [ ] Co-op: it hops beside a teammate's towers too.

## Controller 9: the D-pad goes to an upgrade, A buys it (Claude, 2026-12-24)

Tested in the cloud with a made-up tower panel; the real one wasn't there to try:

- [ ] A tower selected: D-pad up, right, down, left without A. The hand goes to the top, middle and bottom upgrade and to the
      targeting arrow, and the cash stays.
- [ ] D-pad up, A, A: two tiers, and the hand stays. A path that's closed, at its top or too dear: nothing is bought ("Not enough cash").
- [ ] B: the tower is let go of and the hand is back on the map. The left stick: the hand goes on from the map.
- [ ] Right after placing a tower, D-pad and A at once: it upgrades, and doesn't click on the map as the panel slides in.
- [ ] A hero (any direction: its next level), a tower with two targeting rows (Robo Monkey), a Mortar, the temple and a Paragon.

## Controller 8: the D-pad in the shop (Claude, 2026-12-23)

Tested in the cloud with a made-up shop of two tiles in a row; the real one wasn't there to try:

- [ ] No tower selected: D-pad down, down, right, up. Each press goes to the tile you mean, the tile is marked and its name shows.
- [ ] Down to the last tower and back up: the shop scrolls along, no row is cut off, and the hand doesn't jump about.
- [ ] The same in a narrow window (the shop at the bottom), and with towers locked by the mode.
- [ ] Does the hand cover the price or the picture?
- [ ] A puts the tower in hand and the hand is back on the map. B and the left stick go back with nothing taken.
- [ ] A on a tower you can't afford: "Not enough cash", and the hand stays.
- [ ] Place a tower, then D-pad: it goes to its upgrades. B, then D-pad: the shop. Do you ever land in the shop when you wanted an upgrade?
- [ ] Is holding the D-pad quick enough, and can you stop where you want?
- [ ] Sandbox and Powers: with their menu open the D-pad stays in the menu.

## Controller 7: gliding through the menus (Claude, 2026-12-23)

- [ ] Main menu to a match with only the left stick and A: does each flick go to the button you mean? Note any that goes elsewhere.
- [ ] Is the glide too slow, too quick? Does the hand cover what you want to read?
- [ ] Held stick: can you stop where you want?
- [ ] Settings > Advanced and Hotkeys, the mod browser, trophies: down, down, down. The list scrolls along smoothly and no row is
      skipped or cut off.
- [ ] An open dropdown: the stick stays in its list.
- [ ] A slider: go to its handle, hold A, push the stick.
- [ ] Anything that can be clicked and the stick doesn't go to: hold LT, move there, press A, and note what it was.
- [ ] A new screen: the hand goes to a button by itself. A tapped twice doesn't press anything on the second screen.

## Controller 6: how a match feels (Claude, 2026-12-23)

- [ ] Right stick, RT, B: can you follow the hand with your eyes? Does it feel late anywhere?
- [ ] RT with many abilities: D-pad left and right go along the bar. Do you ever buy an upgrade there by mistake, with up or down?
- [ ] Right stick in a crowded base: does it go to the tower you mean? Held, and rolled from one way to another: can you stop on
      the right one?
- [ ] An ability that wants a tower (Overclock): right stick from tower to tower, A.
- [ ] A Power, a Geraldo item, a target button in the tower panel: the hand is back on the map at once, and the first A there aims.
- [ ] RT, then push the left stick: the hand carries on where it was. Is that what you expect, or confusing?
- [ ] A where the tower in hand doesn't fit: the game's own message shows.
- [ ] Co-op: the right stick skips a teammate's towers.
- [ ] A tower in hand, D-pad: one press is a small, clear step? Can you fill a gap that just fits?
- [ ] Lose while pressing A again and again: the defeat screen stays until you mean it.
- [ ] Challenge editor, towers: Y held and A on an included tower opens its path limits.

## Controller 5: every control, and the screen stays on (Claude, 2026-12-23)

- [ ] With the D-pad only: Settings > Advanced (sections, switches, sliders, an open dropdown's list), text fields, the co-op lobby's
      dropdowns, the custom rules. Note anything it skips, or a place it stops at that isn't a button.
- [ ] A screen has just opened: the first press of the D-pad, any way, puts the hand on a button.
- [ ] Play longer than the display's sleep time with only a controller: the screen stays on (each system; on Linux it needs
      xdg-screensaver). Put the controller down: it goes to sleep as ever.
- [ ] Play with the mouse while a wireless controller switches itself off: the match goes on.

## Controller 4: Settings > Advanced > Controller (Claude, 2026-12-22)

- [ ] The section is last in the list on the left, fits the list's box, and all of its rows can be scrolled to.
- [ ] A on a button's row shows "...", then the next controller button is bound. It swaps with the row that had it, works in a
      match and after a restart. The box around the button's name looks right (it's a dropdown's, without its list).
- [ ] B, Escape or a mouse click while a row waits cancels, and the screen stays open. The same button again takes it off.
- [ ] Button Layout says Custom after a change; picking Default brings every button back.
- [ ] Cursor Speed, Swap Sticks and both dead zones work at once and after a restart.
- [ ] Settings and Hotkeys look as before.

## Controller 3: menus (Claude, 2026-12-22)

Tested in the cloud with made-up screens; the game's real screens weren't there to try:

- [ ] Go through every screen with the D-pad and A only: main menu, maps, modes, heroes, monkeys, settings, hotkeys, store,
      profile, co-op lobby, custom rules, Mod Manager, Mod Editor. Note any button the D-pad can't reach or jumps past.
- [ ] A popup is open: the D-pad stays inside it. On the main menu B closes it and never quits the game.
- [ ] Long lists: down at the last row scrolls on, and the new rows can be reached.
- [ ] Volume sliders: D-pad onto the handle, hold A, left and right move it.
- [ ] Maps and monkeys: LB / RB turn the pages.
- [ ] Steam Deck, started from Steam: A on a name, a room code or the mod search opens Steam's keyboard, and it closes
      after. Started from Big Picture on a PC: the same. Clicked with a mouse: it stays away.
- [ ] In a match, View, then the D-pad through Powers; the same with Geraldo's shop and the bloon menu.

## Controller 2: in a match (Claude, 2026-12-22)

Tested in the cloud with made-up pads against made-up matches and the determinism fixture; no real controller, no real game
data:

- [ ] Give someone the button sheet (docs/dev/CONTROLLER.md) and nothing else. Which lines do they forget or get wrong?
- [ ] RB / LB: the tower comes into the hand, the shop marks its tile, shows its name and scrolls to it, also in the narrow
      window's bottom shop. Greyed tiles are skipped. Held, it runs through at a speed you can stop on.
- [ ] A on a shop tile takes that tower.
- [ ] Right stick from tower to tower: does it go where you mean, also in a crowded base? Is the repeat while held right?
- [ ] A tower under the upgrade panel: jumping onto it closes the panel and selects it, and never presses a button in it.
- [ ] D-pad upgrades, targeting, and the temple and Paragon prompts behave like their hotkeys.
- [ ] RT: the hand lands on the ability icons, A uses one and moves on, and it goes back where it was. One that needs a target
      waits for A on the map.
- [ ] Hold Y: the hand goes to the Sell button, and half a second later the tower is sold. Let go early and it isn't.
- [ ] A in a tight gap places the tower; where it doesn't fit nothing happens and it stays in hand. Also with Lock & Drop.
- [ ] View opens Powers, and the bloon menu in sandbox.
- [ ] Co-op with one player on a controller: the same as with a mouse, no desync.

## Controller 1: cursor and buttons (Claude, 2026-12-22)

Tested in the cloud with made-up pads (unit tests on all three systems) and a real window on Linux; no real controller, no
real game data:

- [ ] Any pad, on each system you have: left stick moves the hand cursor, A clicks, B goes back, right stick scrolls lists.
- [ ] Is the default speed right? It's Cursor Speed in Settings > Advanced > Controller: does dragging it with the pad
      work, is it kept after a restart?
- [ ] Left trigger slows the cursor. A tower can be put exactly where you want it with it and the D-pad.
- [ ] Main menu: B does nothing. In a match with nothing selected: B does nothing, Menu pauses, Menu again resumes.
- [ ] Hold a tower, pull the cable or switch the pad off: the game pauses, the tower isn't placed. Plug in again: works.
- [ ] Start the game with no pad, then connect one. Same frame rate with and without.
- [ ] Alt-tab away and press buttons: nothing happens in the game (Wayland: not covered).
- [ ] Steam Deck, added as a non-Steam game: one press is one press, not two.
- [ ] A Nintendo pad: A is the button at the bottom (marked B there).

## Log redaction (Claude, 2026-12-18)

Tested in the cloud with unit tests on Linux (made-up paths, addresses, codes and ids); no real setup.log, crash log
or mod log read on Windows or macOS:

- [ ] Run setup on Windows: setup.log shows `~\` where `C:\Users\<you>` was, and no account name.
- [ ] Make a mod print a path, an IP and a room code (`log("C:/Users/x 10.0.0.2 ABCD-2345")`): the mod log line shows
      `<user>`, `<ip>`, `<room code>`.
- [ ] After any crash: RustTD6-crash.log's data folder line starts with `~`.
- [ ] Nothing useful went missing from setup.log (versions, BTD6 build numbers, file hashes, download sizes stay).
## Crash dialog in non-interactive runs (Claude, 2026-12-18)

Tested in the cloud on Linux: unit tests for the decision, and a test that starts the game with no display and checks
it exits within seconds with its crash log; not run on Windows or macOS:

- [ ] Windows and macOS, a normal crash from the desktop: the dialog still shows and waits for OK.
- [ ] Same crash with `RRBTD6_NO_DIALOG=1`, or started over ssh: no dialog, the text on the console, the game exits.
- [ ] A recording run (`compare.sh`) that panics doesn't sit waiting.
## Custom match presets: damaged and older files (Claude, 2026-12-18)

Tested in the cloud with unit tests on Linux; the Presets list wasn't opened in the game:

- [ ] Save two presets, apply one, change a rule, press Save: only the applied preset changes.
- [ ] Delete the applied preset from the Presets list, then press Save: it asks for a name (before, nothing happened).
- [ ] Break one preset in custom_presets.json by hand (`"cash": "lots"`): the others still show, and
      custom_presets.damaged.json holds the original file.

## Progress page on phones and desktop (Claude, 2026-12-18)

Open https://rusttd6.com/progress/ (or `website/public/progress/index.html` from a local server) after this ships.
- [ ] Desktop, wide window: long rows ("Every tier vs fortified ceramic (round 46)", "Ability timing (early, ...)")
      show their whole name on two lines instead of ending in "...", and their bars still line up.
- [ ] Phone (or a 360 px wide window): no row pushes the page sideways; counts like "905/1179" sit inside the card.
- [ ] The home page's Progress card looks the same as before.

## Saved games across versions (Claude, 2026-12-18)

- [ ] With a save made by 0.873 (or older) on a map, update to this build: the map's Continue loads it
      (round, cash, towers as they were). Before, it said "made with another version".
- [ ] Damage a save by hand (`saved-games/<map>.json`: cut it in half): the map still shows Continue;
      Continue shows "This save couldn't be loaded (it may be from a different version or damaged)"
      with Start Fresh and Cancel. Cancel leaves it; Start Fresh hides Continue and leaves
      `<map>.damaged.json` beside the saves; a new game on that map then saves normally.
- [ ] Same with the Custom match's slot (`_custom_match.json`).
- [ ] The damaged save's Continue panel text (mode, difficulty, round) looks acceptable when nothing
      can be made out of the file.

## Dependency check (Claude, 2026-12-18)

- [ ] On GitHub, Actions > deps > Run workflow on main: the job is green and its summary lists the
  advisories as a table (14 RustSec advisories and 4 yanked crates on 2026-12-18; the list is in
  docs/dev/CLOUD_PROGRESS.md on the cloud/progress branch).
- [ ] Decide when to make it fail the build (drop `set +e` in .github/workflows/deps.yml), and what
  to do about `zip` 2.x (fixed only in a new major version; the launcher extracts its own release
  zips with it).

## Co-op hardening (Claude, 2026-12-17)

Tested in the cloud with in-process pipes, paused clocks and loopback connections on one Linux machine; never between
two real machines, on Windows or on macOS:

- [ ] Two machines (Windows and macOS if you can): host, join, play a few rounds; nothing new looks different.
- [ ] Host closes the room from the lobby: the guest sees "The host closed the room." right away.
- [ ] A guest on an older and one on a newer build try to join: the guest sees which side should update, and the host's
      lobby says a player on another version was turned away.
- [ ] Pull the network cable on either side in the lobby: after about 15 s the guest sees "The host stopped answering…"
      and the host's lobby frees the seat.
- [ ] A room with a large mod (several MiB of files): the guest downloads it and the match starts.
- [ ] Mid-match: a guest drops and rejoins, a guest leaves, the host leaves; the match goes on each time.
## Launcher: damaged downloads and read-only folders (Claude, 2026-12-17)

Tested in the cloud on Linux with a local test server and made-up files (CI runs the same tests on Windows and macOS);
not run against a real release or on a real damaged network:

- [ ] Update from the previous release on Windows, macOS and Linux: it installs as before (the tools zip is now read
      through once before unpacking, and a file that fails its checksum is downloaded a second time).
- [ ] macOS: copy RustTD6 onto a mounted read-only disk image and start it there: the setup window says
      "RustTD6's folder can't be written to", not "Setup couldn't finish".
- [ ] Windows: a write-protected USB stick, same check (the error is "os error 19").
- [ ] Fill the install drive during an update (Linux: a small loop-mounted file system): "Not enough disk space", and the
      old version still starts.
## Saves written in one step, damaged files kept aside (Claude, 2026-12-17)

Tested in the cloud on Linux with made-up files; not run in the game, on Windows or on macOS:

- [ ] Mods screen: drag two mods into a new order, restart: the order is kept; no `.mod_order.json.tmp` in `mods/`.
- [ ] Close the game, put `garbage` in `mods/.mod_order.json`, start it: the Mods screen opens in its default order and
      `mods/.mod_order.damaged.json` holds the garbage.
- [ ] Same with `local_extracted/community_favourites.json` (content browser favourites): empty favourites, no crash,
      `community_favourites.damaged.json` kept.
- [ ] Same with `mods/.mod_updates.json`: the Mods screen still opens and checks for updates again.
- [ ] Co-op: leave a match mid-game, close the game, put `garbage` in `local_extracted/coop-rejoin.json`, start it: no
      Rejoin offer, no crash. A normal rejoin still works.
- [ ] First start (welcome popup): pick choices, close, start again: the choices are kept and settings.json is intact.
- [ ] Windows: all of the above work while an antivirus is scanning (the rename over the old file).
## Mods that fail are stopped, the game goes on (Claude, 2026-12-17)

Tested in the cloud with an empty test map (no game data): 22 kinds of broken Rhai and Wasm mods (throwing, endless
loops, recursion, huge strings, arrays, maps and state, malformed commands, a bug in the game's own code) are each
stopped with a toast saying why while a second mod and the match go on, and two co-op games stay in step. Not seen in
the game:

- [ ] Put a Rhai mod with `fn on_tick(ctx) { loop {} }` next to a normal mod and start a match: a toast says
      "Mod script ... stopped in on_tick: Ran too long ...", the other mod keeps working, nothing freezes.
- [ ] A mod whose hook runs into a crash in the game's own code (none known): the toast says "The game failed while
      running it ... please report this", no crash dialog appears, and `RustTD6-crash.log` gets the details.
- [ ] Two heavy Rhai mods together (each using most of its budget every tick): neither stops the other now.
- [ ] Co-op with a mod that fails a few rounds in, on two machines: both stop it at the same moment and stay in step.
- Known gap, not fixed: a Rhai mod that copies large nested arrays or maps in a loop can still make each step take
  seconds without being stopped (Rhai doesn't count copying as work, and a time limit would break co-op). Wasm mods
  don't have this gap.
## Pull request checks reuse caches from main (Claude, 2026-12-17)

`pr-cache.yml` builds the launcher, co-op and game tests on main so pull requests start with warm Rust caches, and
the apt and pip downloads are now cached. It only runs after a merge, so it couldn't be tried from its own pull request:

- [ ] After this is merged, the `pr-cache` workflow runs once on main and all four jobs pass.
- [ ] On the next new pull request, the `launcher-and-coop` and `game-mods` logs say "Cache restored" in the
      rust-cache step (not "No cache found"), and the test build steps take well under a minute.
- [ ] The next release's `tests` and `linux` jobs still pass (only caching changed there).
## Clippy clean launcher and co-op (Claude, 2026-12-17)

Pull requests now run `cargo clippy -p rrbtd6-launcher -p rrbtd6-coop --all-targets -- -D warnings` on all three
systems. The only behaviour change is in the setup window: it no longer holds its state lock while waiting for the
next frame.

- [ ] Run a fresh install or update with the setup window open: the progress bar and tips still move, and Stop setup
      still asks first and then closes.
## Linux AppImage (Claude, 2026-12-17)

Releases now include `RustTD6-x86_64.AppImage` (the launcher and game in one file) next to the Linux tarball. CI
packs it and checks that both programs inside start with `--version`; nothing in it has been run on a desktop. The
release notes don't list it yet, so add it there once it works:

- [ ] On a Linux desktop (ideally an older one like Ubuntu 22.04 and a newer one), `chmod +x RustTD6-x86_64.AppImage`
      and run it: the setup window opens and installs RustTD6 as the tarball's `RustTD6` does.
- [ ] Run it again after setup: it starts the installed game, and an update still installs.
- [ ] `./RustTD6-x86_64.AppImage --game` starts the bundled game program directly.
- [ ] On a system without libfuse2, it either runs or prints how to run it (`--appimage-extract-and-run`).
## Mod API reference and example mods (Claude, 2026-12-17)

Pages rebuilt and checked by tests in the cloud (every hook, Rhai function, helper, Wasm import, op, op field and
widget field is named in the docs; the Rhai example mods run with no game data); no page opened in a browser:

- [ ] Docs > Custom UI: the new "Widget fields" table reads well and its links work.
- [ ] Docs > WebAssembly mods: the "Host imports" tables (sim and presentation) and the `rtd6_mod::sqrt` note read well.
- [ ] Docs > Event scripts: the new "Math" table; try `hypot(3.0, 4.0)` and `atan(1.0, 1.0)` in a mod and check the values.
- [ ] Docs > Fields: the note on the Rust SDK's typed helpers (`rtd6_mod::fields::tower_ref::point_x`) matches what the SDK offers.
- [ ] With game data: `cargo test -p btd6-game mod_example` still passes (the full example runs in `game/mod_example_tests.rs`).

## Mod download safety (Claude, 2026-12-18)

Tested in the cloud on Linux with crafted and randomly damaged zips; not run in the game, on Windows or on macOS:

- [ ] Mods screen > Browse: install a catalogue mod, then uninstall it and install it again: it installs
      as before, and no `.installing-…` folder is left in `local_extracted/mods`.
- [ ] Windows: same, and the mod's files open in the game (names are unchanged; nothing in the real catalogue is refused).
- [ ] Co-op: join a room with a mod you don't have: its art and pictures download and the match starts.
- [ ] Co-op (Linux or macOS): replace a room-downloaded mod's `assets` folder with a link to another folder, join the room
      again: the lobby says "the mod's folder has a link in the way" and nothing is written through the link.

## Linux picture chooser through the desktop portal (Claude, 2026-12-17)

Tested in the cloud on Ubuntu 24.04 with the real xdg-desktop-portal and its GTK dialog on a virtual screen (a file
chosen, Escape, no session bus, a bus with no portal); not seen on a real desktop, in the game, on KDE or in Flatpak:

- [ ] Linux (GNOME and KDE): Profile > click the empty custom avatar or banner slot: the desktop's own file dialog opens at
      once, titled "Choose a picture", with a "Pictures" filter (png, jpg, jpeg, webp). The game keeps drawing behind it.
- [ ] Choose a picture from a folder with a space or an accent in its name: it becomes the avatar / banner.
- [ ] Choose a .webp picture on Linux: it works like a PNG.
- [ ] Cancel, Escape and the dialog's close button all just close it: no second (zenity) dialog opens after.
- [ ] A Linux system without xdg-desktop-portal (or `DBUS_SESSION_BUS_ADDRESS=x ./rrbtd6-linux`): zenity opens as before,
      or kdialog when zenity isn't installed.
- [ ] Windows and macOS: the picture chooser is as before (their code wasn't changed; WebP is still refused there).
- By hand without the game: `cargo test -p btd6-game portal_dialog_by_hand -- --ignored --nocapture` opens the dialog
  and prints the chosen path.

## Mod Editor: damaged package files (Claude, 2026-12-18)

Tested in the cloud on Linux with made-up files; not run in the game:

- [ ] Mod Editor: open a mod you made, change a value, save, close and reopen it: the change is there, as before.
- [ ] Close the game, cut a file in `mods_btd6_created` in half (or empty it), start the game and open the Mod Editor: the game
      doesn't crash, and the log has a line "Mod Editor: <file>: the file is cut short …" (or "is empty").
- [ ] A package saved by Notepad with a byte order mark opens like any other.

## Damaged settings file recovery (Claude, 2026-12-17)

Tested in the cloud on Linux with made-up files; not run in the game, on Windows or on macOS:

- [ ] Start the game once, close it: `local_extracted/settings.backup.json` exists and matches `settings.json`.
- [ ] Close the game, replace `settings.json` with an empty file (or delete its second half), start the game: mods,
      hotkeys, hero and volumes are as before; `settings.damaged.json` holds the bad file.
- [ ] Change a setting in the game (a volume slider, a hotkey): it is still there after a restart, and no
      `settings.json.tmp` is left in the folder.
- [ ] Delete `settings.json` (leave the backup): the game starts with default settings, as before.

## Crash reports (Claude, 2026-12-18)

Cloud tests cover the report's text, the log tail, file names and pruning, and the issue link (no
paths, user name or log lines in it). Never seen on a real machine:

- [ ] Start through the launcher and play a little: `logs/game.log` beside the game fills with the
      game's output; starting again moves it to `game.prev.log`.
- [ ] Force a crash (for example a debug build with a `panic!` in a menu): the crash dialog names
      `logs/crash-<number>.txt`, and that file has the version, OS, graphics card, backtrace and the
      log's last lines.
- [ ] Start again through the launcher: the "RustTD6 closed unexpectedly" notice shows once.
      Open folder opens `logs`; Report on GitHub opens the bug report form with the version, system
      and first backtrace lines filled in, and nothing with your user name or a folder path. The
      third start shows no notice.
- [ ] Windows, macOS and Linux each open the folder and the browser.

## Website: downloads, Progress and What's new pages (Claude, 2026-12-13)

Built and link-checked in the cloud; no page was opened in a browser:

- [ ] Home page: the big button reads "Download / for Windows", with "Download for Mac" and "Download for Linux" under it; it
      looks right on a phone too.
- [ ] Pressing each of the three starts its download and opens the install steps for that system; Close, Escape and a
      click outside the box all close it. The box is readable (white box, dark text).
- [ ] Top menu: Download, Progress, What's new, FAQ, Mod API fit on one line from 700px up; the phone menu lists them.
- [ ] `/progress/` and `/whats-new/` look like the home page (header, footer, blue page) and their menu link is lit.
- [ ] The home page's Progress section is now the summary card and a "See every tower, hero and map" button.
- [ ] `tools/publish.sh` still commits the progress update (it now adds `website/public/progress/index.html` too).
- Home page about text: reads as a real semi-bold (Inter 600, white, 18px) in a browser, and `/fonts/InterVariable.woff2` loads.

## Settings from older versions (Claude, 2026-12-18)

Cloud tests load one saved "advanced" object for each of the 18 versions of the settings struct in
the git history and check every field is kept or defaulted, and that keys from a newer version
survive a save. On a real machine:

- [ ] Copy a `settings.json` from an older install (or back up yours), start this build: volumes,
      language, hero, Accessibility toggles and Window Size are as they were.
- [ ] Add `"from_a_newer_version": 1` inside `"advanced"` in `settings.json`, change any
      Accessibility toggle in game, close: the key is still there.

## Docs site upgrades (Claude, 2026-12-13)

Generated and link-checked in the cloud; no page was opened in a browser:

- [ ] `/docs/`: typing in "Search the docs" lists matches; arrows, Enter and Escape work; "/" puts the cursor in the box.
- [ ] Every code block shows a Copy button that copies the code without the colours; colours read well in light and dark.
- [ ] Sidebar search box and the Language / API selectors stay usable on a phone-width window.
- [ ] `/docs/first-wasm/` followed on Windows PowerShell from a fresh folder: the mod builds and shows in Mods.
- [ ] The Language / API selectors still hide and show the split pages (Shader targets, Shader data, Presentation in Rhai,
      Presentation: effects and messages, Versus examples) with their parents.
- [ ] `/docs/fields/` reads well: the wide Commands and Specs tables scroll sideways instead of breaking the page.
- [ ] VS Code with the `json.schemas` setting from `/docs/manifest/#editor` completes and checks a `mod.json`
      (needs the site deployed, or point `url` at the local `mods/mod.schema.json`).
- [ ] A Python SDK mod using `mod.setting`, `mod.upgrade_rules` and `mod.generate_tiers` loads and its slider works in Mods.

## Launcher scaling and keyboard (Claude, 2026-12-18)

The setup window (launcher) on high-DPI and small screens, and with the keyboard only.

- [ ] Windows at 100%, 150% and 200% display scale: the setup window, its text and its buttons are sharp and the same size relative to the screen; nothing is cut off.
- [ ] A 1366x768 screen (or a window resolution set to it): a long message (for example the "Your game data needs updating" one, or any with tick boxes) fits above the taskbar; when it's too long, its text ends with "..." and the buttons are still shown.
- [ ] Linux at 150% or 200% (Xft.dpi 144 / 192): the window opens big enough for what's drawn in it (it used to show only the top-left part until it resized).
- [ ] macOS (Retina and not): window size unchanged from before.
- [ ] Keyboard, on each OS, on a message with tick boxes and buttons: Tab moves a ring over each tick box, then each button, and wraps round; Shift+Tab goes back; the arrows move too; Space ticks the ringed box or presses the ringed button; Enter presses the ringed button (the first, blue one when nothing is ringed); Esc picks the last button (the same as closing the window).
- [ ] macOS / Linux, while setup is working: Esc asks "Stop setting up RustTD6?"; Esc again (or Enter) keeps going.

## Mod debug lines (Claude, 2026-12-13)

Tested in the cloud with unit tests and built example modules only; not run in the game or on Windows:

- [ ] A Rhai script with `print("hi")` in a hook, game started with `$env:RRBTD6_MOD_LOG = "screen"`: a toast
      "Mod log <mod>:<script>: hi" shows. Without the variable nothing shows in the game.
- [ ] `$env:RRBTD6_MOD_LOG = "mod_log.txt"`: the lines are added to that file (in the folder the game was started from).
- [ ] A Rust module that calls `rtd6_mod::log` in `on_round_end` does the same, and a co-op match with it stays in sync.

## Graphics fallback (Claude, 2026-12-18)

When the game's graphics can't start, a dialog says so, names the graphics card and driver, and suggests a driver update.

- [ ] Windows: start the game with `RRBTD6_FORCE_GRAPHICS_FAILURE=context` set (PowerShell: `$env:RRBTD6_FORCE_GRAPHICS_FAILURE="context"; .\btd6-game.exe`): a "RustTD6: graphics driver needed" box opens; its "Graphics:" line names your card and driver version (compare with Device Manager > Display adapters); the update tip names your card's maker (nvidia.com, amd.com or intel.com).
- [ ] The same with `=shader`.
- [ ] macOS: the same two; the alert names the Mac's graphics (Chipset Model in System Information).
- [ ] Linux: the same two in a desktop session with zenity (GNOME) or kdialog (KDE) installed: a dialog appears (before, nothing showed outside a terminal); the "Graphics:" line names the vendor and driver.
- [ ] Without the variable the game starts as before.
- [ ] If you can: a real failure (a PC with only the basic display driver, a virtual machine without 3D, or Remote Desktop) shows the same dialog.

## Website (Claude, 2026-12-13)

Built and link-checked from files only; nobody has looked at these in a browser:

- [ ] Home page: "So, what is RustTD6?" is now plain text (no cards); it reads well on a desktop and a phone.
- [ ] Home page Progress: the "Still to match" list and "Show all details" show readable names, no raw set names.
- [ ] Docs: the Language (Rhai / Rust) and API (1 / 2) selectors in the sidebar switch the examples and tables, and
      the choice is kept from page to page. With JavaScript off every page shows everything.
- [ ] Docs: the 13 new pages (WebAssembly mods to Shaders) open from the sidebar, and the longer sidebar scrolls.
- [ ] Docs: Players & versus, "A whole mod: Versus Lanes": the sends table fits on a phone.

## RustTD6's own texts in every language (Claude, 2026-12-18)

Needs the game data. Set Language in Settings, then restart where the game asks.

- [ ] Welcome popup (`RRBTD6_WELCOME=1`, each page with `RRBTD6_WELCOME_PAGE=0..3`) shows translated titles, rows, choices, buttons and the name error in German, Japanese and Arabic.
- [ ] Co-op lobby: "Not connected", Powers, Monkey Knowledge, rules dropdown, "+ N Mods" and the room statuses (opening, connecting, reconnecting with its count, downloading with its %) are translated.
- [ ] Co-op mods popup ("The host is using these mods") is translated; mod names stay as written.
- [ ] Every Korean, Japanese, Simplified and Traditional Chinese text draws with no missing boxes: run `cargo test -p btd6-game exported_cjk_fonts_draw_their_tables_and_ours` with `local_extracted` present.
- [ ] Arabic reads right to left, and numbers in statuses (reconnect count, download %) read correctly.
- [ ] English and Monkey Cipher show the English texts; a language with a missing text falls back to English.
- [ ] Texts fit their boxes in German and Finnish (the longest languages).

## Setup and install (Claude, 2026-11-01)

Checked from files and tests, not yet in a real install from a release:

- [ ] Installer in BTD6: welcome dialog looks sharp, Comic Sans titles, "Create a desktop shortcut" works
      ticked and unticked.
- [ ] Progress window during setup: bar, stage, time left and tips change; it closes when the game starts.
- [ ] Full setup in one run on the final code finishes. Note the time, and how much memory was free.
- [ ] New player: Geraldo's shop items have models; the profile page opens from the main-menu avatar; map
      cards and rewards show; hero icons and event medals show.
- [ ] Placement Cancel and Lock & Drop buttons animate on a fresh install (RightPanel).
- [ ] After a BTD6 update, setup re-exports models, maps and audio.

## In-game fixes (Claude, 2026-11-01)

- [ ] Paragons animate instead of T-posing, at every degree: Glaive Dominus, Ascended Shadow, Navarch, Sniper
      Paragon, Magus Perfectus. Also Dan D Monke and Druid's tree. Their poses look natural.
- [ ] Bloons are the right size: plain ones about 5% smaller than before, Regrow ones no longer wide.
- [ ] Sandbox test bloons: Test Bloon is a normal-sized dashed outline; Test MOAB is the right size and faces
      along the track (check it isn't backwards).
- [ ] Sandbox: with the bloon menu open, clicking the map closes it and doesn't select a tower.
- [ ] Tower "i" button shows a description for all 3 paths at once, on any crosspath (try a 4-2-0).
- [ ] Holding the mouse on an owned upgrade icon shows its description; releasing hides it; no press animation.
- [ ] Sounds and music play as normal (now Ogg).
- [ ] Memory failsafe: send a huge number of ZOMGs in the sandbox: the bloons clear with a red message at the top, and
      Windows stays fine, with the display's refresh rate and scaling unchanged. Normal games are unaffected.
- [ ] Trophies replace Monkey Money: the menus' balance shows trophies with the trophy icon; the difficulty screen's rewards
      are trophies; winning a map shows +N on the victory screen and the balance goes up by N.
- [ ] Powers and Knowledge: prices show the trophy icon; buying takes the trophies and adds the Power or learns the Knowledge;
      without enough trophies nothing happens; purchases survive a restart.
- [ ] Scrollbars, input fields and dropdowns draw their real sprites instead of plain boxes, and masked lists
      still clip properly (Unity's built-in UISprite, Background, InputFieldBackground, UIMask).
- [ ] Victory screen: award callouts show their own icon, not the fallback.
- [ ] Geraldo's Genie Bottle: the genie floats above the bottle and its shots show their effect, both versions.
- [ ] Adora's three BFB warning lines play (base, Joan, Void skins).
- [ ] Map spawning: Chutes or Ravine change path by round; on Quiet Street or Sunset Gulch MOABs take their own
      path while bloons don't; Adora's Temple changes group each round. Nothing spawns off a path or stalls.
- [ ] Bloody Puddles, Chutes, Kart's n Darts, Rake, Streambed: no helicopter rotors floating at the map centre.
- [ ] Removeables: click Bazaar's palm trees: a red "Remove for $500" button shows; red text and no effect without the
      cash; with it, $500 goes, the trees vanish and towers can be placed there. A new game brings them back.
      Clicking elsewhere closes the button. Try Chutes' statues and Quiet Street's cars too (these just vanish for
      now: their animations don't play yet).
- [ ] Cargo: after round 40, or at the first MOAB before that, the second path turns on and MOABs use it; its two
      $500 removeables can then be bought.
- [ ] Placement on maps with areas that start off (One Two Tree, Spa Pits, Dark Path, Encrypted): spots that were wrongly
      blocked are free now, until an event creates the area.

Known, low priority: the scarf on Ace 0-3-1 / 1-3-0, Ezili's totem and the Inferno Ring base still don't animate.

## Tower placement: Drag & Drop / Lock & Drop (Claude)

- [ ] Drag & Drop (pause menu default): drag a tower out of the shop and let go on a free spot: it's placed. Pick one up with its hotkey and click the map: it's placed when the button is released, not pressed.
- [ ] Drag & Drop: let go on the track (red): the tower stays where it was dropped. Press on it (within ~10 units) and it follows the cursor again; press anywhere else and dragging nudges it at a third of the mouse's speed. Releasing tries again.
- [ ] While a tower is in hand, a red X slides in left of the shop (left of the bottom bar on 4:3); clicking it cancels. Letting go over the HUD cancels too.
- [ ] Lock & Drop: letting go never places; the tower stays put and a green tick slides in below the X. The tick places it (on a valid spot). Note what the real game does when the tick is clicked on a red (invalid) spot: the clone follows the code and drops the tower (the release lands off the world).
- [ ] Accessibility "Tower Placement Snapping" on: drag a tower from a free spot onto the track (red): a copy of it stays at the last free spot; let go and it jumps back there with a snap sound (not placed); click again to place. More than 40 units from that spot the copy goes. Off: no copy, no jump.
- [ ] Accessibility Effects Scale: at 0 no projectiles, pops or attack effects show; at 50% they are half size, full-screen effects and "Crit!" texts are hidden; towers, bloons and buffs keep their size.
- [ ] Accessibility Ambient Map Effects off: Logs' rain, dust, leaves and fog stop (water and other map animation stay); on again they start.
- [ ] Accessibility Range Circle: High Contrast (white valid, black invalid), Colour Blind (cyan / orange), both (stronger cyan / orange).

## Difficulties (Claude, session 5)

- [ ] Press D at the start (Shift+D back) to pick Easy / Medium / Hard / Impoppable / CHIMPS. Check the starting cash and lives (Easy 200 lives, Medium 150, Hard 100, Impoppable / CHIMPS 1), the first round (Hard starts at 3, Impoppable / CHIMPS at 6) and the last (40 / 60 / 80 / 100).
- [ ] Prices: Dart Monkey $170 Easy, $200 Medium, $215 Hard, $240 Impoppable. Bloons are faster on Medium than on Easy, and faster again on Hard.
- [ ] CHIMPS: no round-end cash, you can't sell, and Banana Farms can't be bought.

## Maps and Paragons (Claude, session 5)

- [ ] Press N at the start to step through every BTD6 map (about 80). Each shows its own scene and track. Bloons should follow the roads. On maps with several entrances they come from all of them in turn. Note maps where bloons go somewhere odd, or where placing is wrong. Monkey Meadow and Logs are the reference, and the rest are experimental.
- [ ] Paragon: get one tower of a kind to 5-x-x, another to x-5-x and another to x-x-5. Then the tier-5 upgrade button on one of them offers the Paragon (e.g. Apex Plasma Master for the Dart Monkey, $150,000 on Medium). Buying it removes the others and turns that tower into the Paragon with its own model.
- [ ] The Paragon's degree: with just the three tier 5s it's degree 1. More pops on the sacrificed towers, more money spent on lower towers and extra tier 5s raise it. A higher degree attacks faster and hits harder.

## Hero abilities (Claude, session 5)

- [ ] Churchill (level 10) MOAB Barrage: the strongest MOAB-class bloons (up to 10) take repeated hits for ~9 s.
- [ ] Churchill (3) Armor Piercing Shells: for ~9 s his shells pop Black bloons and do more to Ceramics and MOABs.
- [ ] Benjamin (3) Biohack: the 4 towers nearest him do +1 damage for 6 s. (10) Syphon Funding: for 10 s, new bloons come in one rank lower.
- [ ] Adora (3) Long Arm of Light: her range doubles and her bolts get bigger for 10 s.
- [ ] Etienne (3) Drone Swarm: 4 extra drones for 22 s. (10) UCAV: a big drone for 18 s.
- [ ] Brickell (10) Mega Mine: press it, click a spot near the track; a mine appears and blows up big when a bloon reaches it. (7) Blast Chain: she attacks much faster for 15 s.
- [ ] DanDMonke (12) Quick Thinking: leaks cost no lives for 6 s.
- [ ] Sauda (10) Sword Charge: something rushes back along the track from the exit and pops everything it meets. (3) Leaping Sword: a hit lands on the leading bloon after half a second.
- [ ] Easy, round 40: the MOAB goes down faster (it has 133 health instead of 200).
- [ ] A Paragon's look changes as its degree goes up (every 20 degrees, 5 looks).

## Logs map and water towers (Claude, session 5)

- [ ] Press N at the very start to switch to Logs (Shift+N back). The map, its track and its pond show; the choice is remembered.
- [ ] On Logs: Monkey Sub and Buccaneer only go in the water, land towers not; the Mermonkey goes on either and has a bigger range circle in the water.
- [ ] Buccaneer: the ship turns side-on to its target and fires out of that side; when bloons are also on the other side, that side fires at the same time. It should not machine-gun (it used to fire every 0.05 s).
- [ ] Merchantman / Favored Trades pay cash at round end. With Favored Trades near another tower, that tower's sell price goes up (Backspace / Sell shows it).
- [ ] Trade Empire: an extra "+$" over it at round end ($10 per other merchant ship, $20 per Favored Trades). Carrier Flagship makes towers in water attack faster.
- [ ] Sub with Advanced Intel (2-x-x) shoots bloons anywhere another tower can see.
- [ ] Sub with Submerge and Support (3-x-x): the targeting arrows include "Submerge". The sub sinks, stops shooting darts and pulses camo off bloons around it. Bloontonium Reactor (4-x-x) pulses also pop bloons; Energizer speeds up ability cooldowns.
- [ ] Mermonkey: tridents that fly far do more damage. Alluring Melody (x-x-3): every ~12 s, bloons near it (not MOABs) leave the track and circle the Mermonkey for 6 s, then go back where they were.
- [ ] Aircraft Carrier (4-x-x): up to 3 small planes launch and fly over the bloons shooting, turning round for another pass. They vanish when the ship is sold. Flagship (5-x-x) launches its own planes.
- [ ] Late-game crowds: lots of bloons popping at once (Ring of Fire, big blasts) should no longer hitch. The sim now runs about 2x faster and its worst frames are about 8x shorter.
- [ ] Monkey Pirates (x-4-x) ability: the strongest MOAB / BFB / DDT on screen vanishes at once and you get double its pop cash. Pirate Lord (x-5-x): up to 6 hooks, a ZOMG takes 3.
- [ ] Carrier Flagship (5-x-x): drop a Dart Monkey (or most towers) onto the ship's deck; it stands on the deck and shoots. Banana Farms, Aces and Helis can't go there. Selling the ship sells them too. Is the deck where the model's deck is? (If the spots are mirrored or behind the ship, tell me.)
- [ ] Sub First Strike (x-4-x) ability: a missile hits the strongest bloon ~0.6 s later and takes out up to a ZOMG. Pre-emptive Strike (x-5-x): every MOAB-class bloon gets hit by a strike as soon as it appears.
- [ ] Sub Commander (x-x-5): Subs near it (and itself) do double damage with more pierce.
- [ ] Not done yet (don't report): plane rolls and loops, the hook reel-in animation, First Strike / Pre-emptive Strike, Sub Commander, Mermonkey heat / totems / abilities, sink animation.

## All heroes (Claude, forked session)

- [ ] Press H at the very start (before placing anything) to switch hero; Shift+H goes back. The shop's hero slot, its price and portrait change, and your choice is remembered next time. All 18 heroes are there.
- [ ] U picks up the chosen hero. Each hero has its own model per level, portraits that change at the levels the game has art for, and its level descriptions.
- [ ] Every hero attacks except Benjamin (he makes cash instead).
- [ ] Etienne: his drone flies out and chases bloons (it chases the first bloon on the map; in the game it follows his targeting). More drones at higher levels.
- [ ] Psi: grabs a bloon, holds it still and crushes it over time.
- [ ] Silas: ice shots coat bloons in Rime (slower; his next hits on them do +1 damage). The Rime freeze/shatter isn't done.
- [ ] Adora: homing bolts.
- [ ] Not done yet (don't report): a proper hero select screen, hero abilities beyond what the generic ability system covers, hero-specific passive buffs to other towers, Admiral Brickell (water), Benjamin's cash/hacks, Geraldo's shop, Corvus's spellbook, Rosalia's workshop, hero voice lines.

## More abilities (Claude, forked session)

- [ ] Wizard Summon Phoenix (0-4-0): a phoenix appears and circles the middle of the map for 20 s, shooting fireballs everywhere. The circle's start point and direction are my guess.
- [ ] Wizard Lord Phoenix (0-5-0): the wizard turns into the phoenix form and stops its own attacks for 20 s, and a big lava phoenix circles the map.
- [ ] Alchemist Transforming Tonic / Total Transformation: the alchemist turns into the blue monster with more range for 20 s.
- [ ] Engineer Overclock (0-4-0) / Ultraboost (0-5-0): works between rounds too. Press the ability: "Select a Monkey" slides in at the top, green markers sit on every tower it can boost, the cancel button shows. Click a marked tower: a pulse, then the Overclock buff effect on it while it attacks faster (60 s; shorter on tier 4 and 5 towers). Clicking a tower it can't boost (a Sentry, a paragon...) says "Invalid Target" and keeps waiting; clicking empty ground does nothing. Right-click, Esc or the cancel button cancels. Ultraboost also leaves a small permanent speed-up that stacks up to 10 times.
- [ ] Desperado Take Aim: press it, then click a tower to give it more range for 15 s.
- [ ] Wizard portraits and the Guided Magic icon show (they were blank).
- [ ] Super Monkey Darkshift (Dark Knight / Dark Champion): press it, then click a free spot within a short distance; the monkey teleports there. Too far or blocked spots do nothing.
- [ ] Heli Pilot Redeploy: press it, then click any free spot; the helipad moves there.
- [ ] Legend of the Night: for 8 s leaking bloons cost no lives.
- [ ] Skywarden Thunder Charge: towers in its range shoot much faster projectiles for 9 s and can pop frozen bloons. The bouncing part isn't done.
- [ ] Desperado Marked To Pop: nothing for 2 s (marking), then a burst of strong shots for 1 s. The mark glow and the double damage/cash on marked bloons aren't done.
- [ ] Sniper Supply Drop: a plane drops a $1,100 crate that you collect by moving the cursor over it.

## Skywarden (Claude, forked session)

- [ ] Skywarden is in the shop between Druid and Banana Farm. It has its model, upgrade models, icons, portraits and proper upgrade names.
- [ ] It shoots one arrow volley at a time (its Spread stance), not two.
- [ ] Press G with a Skywarden selected to switch to Focus stance: bigger range, slightly slower, long arrows. G again switches back. (The game has an on-screen stance button; that isn't drawn yet.)
- [ ] It speeds up the longer it keeps hitting bloons (+5% per 10 pops, up to 20 times) and loses that after 2 s without hits.
- [ ] Middle path (Storm's Pulse and up): arcs land on the target and burst; the burst gets bigger the further the arc flew.
- [ ] Not done yet (don't report): Chilled, Galvanized, Windlash and Heat effects, lightning rods, Winter's Mercy, the range-sharing aura.

## Beast Handler and Monkey Fan Club (Claude, forked session)

- [ ] Beast Handler is the last tower in the shop. Its pet appears next to it inside its range, and the pet model changes with each upgrade (Microraptor, Velociraptor, T-Rex, Giganotosaurus; Gyrfalcon, Horned Owl, Golden Eagle, Giant Condor, Pouakai).
- [ ] Dinosaur pets pop bloons near them.
- [ ] Bird pets fly out to a bloon in range, grab it (the higher tiers grab several, Pouakai even MOABs), hold it still and keep hitting it, then grab more nearby or fly back. The dive point is picked automatically (in the game you choose it), and carried bloons stay where they were grabbed (both P-BIRD).
- [ ] The fish path (Piranha, Megalodon...) can't be bought on this map: it needs water.
- [ ] Selling the handler removes its pet. Upgrading swaps the pet for the new one.
- [ ] Pouakai's upgrade icon shows (it was blank).
- [ ] Not done yet (don't report): pet power levels from merging handlers, picking the bird's dive point, the dino stomp abilities.
- [ ] Super Monkey Fan Club (Dart 0-4-0): the ability turns the Dart Monkey and up to 9 nearby Dart Monkeys with no upgrade above tier 2 into caped Super Monkey fans for 15 s. They throw much faster, then turn back. Plasma Monkey Fan Club (0-5-0) makes up to 20 plasma fans. Which towers count as "nearby" is my guess (P-FANCLUB).

## Quincy, volume sliders, jukebox, portable copy (Claude, forked session)

- [ ] Quincy (U key, or the first shop slot, $540): only one hero per game. He starts at level 1, and after each round he gets XP (40 after round 1, 60 after round 2, ...). He levels up on his own at 180 / 460 / 1000 ... XP, plays the upgrade chime, and changes model at levels 3, 7, 10 and 20.
- [ ] Click Quincy: his menu shows the hero panel instead of three upgrade paths. It has a level badge, a blue XP bar, "Level N" with that level's description, the next level's description, and an "Unlock Next Level" button. That button costs $1 per missing XP, at least $11.
- [ ] Number keys still start at the Dart Monkey (1 = Dart, 2 = Boomerang, ...). Heroes are skipped; U picks the hero.
- [ ] Pause screen (Esc / gear): drag the Music, Sound Effects and Hero Voice sliders. The percent updates and the volume changes live, and the values are remembered next time you start the game.
- [ ] Jukebox on the pause screen shows the playing track's name. Next / previous skip tracks, loop repeats the current track, and shuffle picks a random next track.
- [ ] Portable copy: unzip `BTD6-rrbtd6.zip` (Desktop) on another Windows PC and run `btd6-game.exe`. It needs no install. It should look and play the same.
- [ ] Not done yet (don't report): Quincy's Rapid Shot / Storm of Arrows ability buttons beyond what the generic ability system gives, his portrait in the menu, hero voice lines, the other 16 heroes.

## Abilities

- [ ] Upgrade a tower to an ability tier (e.g. Spike Factory 0-4-0 Spike Storm, Boomerang 0-4-0 Turbo Charge, Ice 0-4-0 Snowstorm, Glue 0-4-0 Glue Strike, Super 0-4-0 Tech Terror, Bomb 0-4-0 Assassinate MOAB). A round button with the upgrade's icon appears at the bottom left of the map, dark with a countdown at first.
- [ ] The countdown only runs during rounds. When it's done the button lights up (yellow ring); clicking it during a round uses the ability and plays its sound. Clicking it shouldn't place or select anything underneath.
- [ ] Spike Storm covers the track with spikes; Turbo Charge makes the boomerangs fly much faster for 10 s; Snowstorm freezes everything once; Glue Strike glues everything.
- [ ] Two towers with the same ability share one button with a number for how many are ready.
- [ ] Banana Farm 0-4-0 IMF Loan: +$9,000 at once, a red "-$9,000" under the cash, and half of every later income (pops, round bonus, bananas) pays it off until it's gone.
- [ ] Village 0-4-0 Call to Arms: towers in the village's range attack ~1.5x faster for 15 s. Ice 0-5-0 Absolute Zero also speeds up every Ice Monkey for 10 s.
- [ ] Not done yet (don't report): Supply Drop, Darkshift and other special abilities (their buttons appear but do nothing beyond any attack they include), number-key hotkeys.

## Monkey Ace (key 9)

- [ ] The number keys moved again: 9 is the Monkey Ace, 0 the Heli Pilot (Mortar and Dartling are shop-only now).
- [ ] Placing an Ace puts down its runway; the plane takes off, joins a circle round the runway and keeps flying, shooting 8 darts in all directions every so often (whether or not bloons are near).
- [ ] The targeting arrows switch Circle / Figure Eight / Infinite. Figure Eight is upright and Infinite lies sideways; both pass over the runway. Changing the mode makes the plane fly over to the new path. Are the shapes and sizes close to the game's?
- [ ] Neva-Miss Targeting (x-x-3) and Flying Fortress add "Centered Path": a big circle round the map centre. The square Set Target button moves its centre.
- [ ] Upgrades show each tier's plane model (Fighter Plane, Bomber Ace, Sky Shredder, Tsar Bomba, Flying Fortress...) and runway. Fighter Plane / Sky Shredder fire missiles at the strongest bloon; Flying Fortress's guns shoot First / Close / Last.
- [ ] Do the projectiles look right? Some may show the wrong picture (the asset catalog suggested plane prefabs for a couple of them).
- [ ] Not done yet (don't report): bombs and pineapples only over the track, Ground Zero / Tsar Bomba abilities, take-off animation.

## Heli Pilot (key 0)

- [ ] Placing a Heli puts down a heli pad; the helicopter lifts off and flies after your cursor ("Follow Touch"). It speeds up, slows down near the cursor and turns to face where it's going, or towards bloons while shooting.
- [ ] The range circle follows the helicopter, not the pad. The darts come from the helicopter.
- [ ] Targeting arrows switch between "Follow Touch" and "Lock In Place" (plus "Pursuit" from tier 3 on either side path). In Lock In Place the square "Set Target" button appears; set a spot and the heli flies there and stays. Before you set one it holds where it was.
- [ ] Pursuit: the heli chases the bloon furthest along the track.
- [ ] Several Helis following the cursor spread out instead of stacking on one spot.
- [ ] Upgrades: each tier and crosspath shows its own helicopter model (e.g. 1-0-1, Downdraft, Apache Prime, Comanche Commander) and the pad changes at tier 4 and 5. Razor Rotors (3-x-x) pops bloons right under the heli.
- [ ] Is the helicopter's height and size about right next to the game? (Guessed: it hovers 40 units up.)
- [ ] Not done yet (don't report): Patrol Points mode, Downdraft blowing bloons back, MOAB Shove, the Comanche Defense mini-helis, Support Chinook and Special Poperations abilities, IFR's camo.

## Engineer Monkey (shop only, after the Village)

- [ ] Engineer places and shoots nails; upgrades show the right models, icons and portraits.
- [ ] Sentry Gun (1-x-x): during rounds the Engineer throws a small sentry onto the grass nearby (never onto the track) every 10 s (5 s from Faster Engineering). Each sentry shoots on its own, turns to aim, and disappears after 25 s. Its pops count towards the Engineer's pop count.
- [ ] Sentry Expert (4-x-x): the thrown sentries take turns being green (spiky balls), red (bombs), blue (cold) and purple (energy). Sentry Champion (5-x-x) throws the champion sentry.
- [ ] Sentries can't be clicked or sold, and you can place towers on top of them. Clicking near one shouldn't select it or the wrong tower; selecting a tower while sentries expire shouldn't jump to another tower.
- [ ] Cleansing Foam (x-3-x): foam patches land on the track spot nearest the Engineer. The square "Set Target" button and the red marker appear; set the spot and foam should land there. The targeting arrows still switch First / Last / Close / Strong.
- [ ] Bloon Trap (x-x-4): a trap lands on the track spot nearest the Engineer and swallows bloons (they vanish, MOABs pass). Only one trap at a time until it's full (500 RBE; XXXL 10,000). A full trap stays put; hover over it to collect the cash (2x the RBE caught, 3x for XXXL). Then a new one is thrown. Is the payout in the right ballpark?
- [ ] Not done yet (don't report): Sentry Champion explosion on expiry, the full-trap picture.

## Window size and performance (Claude, forked session)

- [ ] Resize the window to any shape. The whole map should always be visible. Narrow or tall windows get bars above and below, very wide ones get bars at the sides with a thin dark border at the map edge. Nothing on the map should be cut off.
- [ ] Late rounds or big crowds should stay smooth. A flood test with ~6k Ceramics ran at ~120 fps, and ~16k at ~40 fps. Note any stutter, especially when lots of bloons pop at once.
- [ ] Bloons should still look the same (draw order, tints for frozen and glued). Their drawing was batched for speed.

## Mortar Monkey (key 9) and Dartling Gunner (key 0)

- [ ] The number keys moved again: 9 is the Mortar, 0 the Dartling (Wizard and Super are shop-only now).
- [ ] Placing a Mortar asks for a target straight away: the red target marker follows the cursor, click the map to set it (right click / Esc keeps the default: the track spot nearest the Mortar).
- [ ] The Mortar's upgrade menu has a long green "Set Target" button instead of targeting arrows; the marker shows where it's aimed while it's selected. Is the marker the right size?
- [ ] Shells land around the target (a little random spread; tighter with Increased Accuracy) half a second after firing, and explode. Burny Stuff sets bloons on fire, Signal Flare removes camo, Shattering Shells strips Fortified. The Big One / The Biggest One make huge blasts.
- [ ] The Mortar fires whenever bloons are on the map, even if none is at the target.
- [ ] Dartling: the gun turns to follow your cursor (not instantly) and sprays darts that way while bloons are on the map. With the cursor over the HUD it keeps aiming at the last map spot.
- [ ] Dartling targeting: "Normal" (cursor) and "Locked". In Locked a small square button with a target icon appears; click it, then the map, to lock the aim point.
- [ ] Dartling upgrades: Laser Shock/Cannon, Plasma Accelerator and Ray of Doom fire a beam that crosses the map (no beam art yet; bloons on the line pop). Hydra Rocket Pods / Rocket Storm missiles explode on each hit. Buckshot sprays short-range pellets.
- [ ] Not done yet (don't report): Pop and Awe, Rocket Storm / M.A.D abilities, Artillery Command, beam / shell / explosion art beyond a glow.

## Sound, music, MOAB models, crosspath label

- [ ] Music plays in game (the game's own tracks, one after another). M mutes / unmutes it.
- [ ] Pops sound like the game: one pop sound at a time even when lots pop (the game's limit), louder crunch when a Ceramic breaks, metal "thunk" on MOAB hits, a big pop when a MOAB is destroyed.
- [ ] Placing a monkey / structure (Tack, Bomb, Spike Factory) / Ice / Banana Farm each has its own place sound; upgrades play the upgrade chime, selling the sell sound.
- [ ] Bomb explosions, Ice freezes, Glue splats, Druid lightning / Ball Lightning, Alchemist potions have their sounds. Many towers (Dart, Sniper base, Desperado pistol) have no attack sound in the game's data, so silence there is expected.
- [ ] HUD buttons click. Winning round 60 plays the victory jingle.
- [ ] Too loud / too quiet / sounds piling up? Note which.
- [ ] MOABs, BFBs, ZOMGs, DDTs and BADs are the game's 3D models (3D view, the default), facing along the track, and switch to the cracked damage models at 80/60/40/20% health. Fortified ones have the armour plating. Check the size and height look right next to the towers.
- [ ] Upgrade panel: at 2-3-0 the top path shows "Max Upgrades" (not "Path Closed"); only the unused third path says "Path Closed".

## Desperado (key 7)

- [ ] The number keys moved: 7 is now the Desperado, 8 Sniper, 9 Wizard, 0 Super. Ninja is shop-only.
- [ ] Pistol: two quick shots (~0.1 s apart) per attack, drawn as tracer lines. More shots per burst further up the top path (6 at 3-x-x).
- [ ] Rifle (x-3-x+): long-range shots only at bloons farther than 40 units, piercing everything on a line (a long tracer). The pistol still shoots close bloons at the same time.
- [ ] Shotgun (x-x-3+): a spread of pellets.
- [ ] Upgrade icons show in the upgrade panel and the upgrades screen (they're named by tier in the game files).
- [ ] Not done yet (don't report): Standoff / distance rate bonuses, crits, marks, Vigilante, Bounty Hunter, The Blazing Sun, Take Aim.

## Alchemist (shop only, no number key)

- [ ] Potions arc to bloons and leave a red acid splash; acid keeps popping layers for a few seconds.
- [ ] Acid Pool (x-x-2+): with no bloons in range it throws red puddles onto the track that pop bloons running through them (about 7 s each).
- [ ] Acidic Mixture Dip (2-x-x): during rounds it "dips" nearby attacking towers (a flash on the tower). Their next 30 shots do +1 to Ceramics, MOABs and Fortified Lead. Farms, Villages and other Alchemists are skipped.
- [ ] Berserker Brew (3-x-x): towers it brews get +1 damage, +2 pierce, +10% attack speed and range (the range circle grows) for 25 shots or 5 s. Stronger Stimulant (4-x-x): 40 shots or 12 s, +3 pierce, +15%. Permanent Brew (5-x-x): forever.
- [ ] Lead to Gold (x-x-3): popping a Lead bloon with the acid pays $50 ("+$50" floats up). Lead and DDTs take +9 from the splash.
- [ ] The upgrade panel's "Faster Throwing" icon shows now (it was blank).
- [ ] Not done yet (don't report): Rubber to Gold, Bloon Master Alchemist's shrinking, Unstable Concoction explosions, Transforming Tonic / Total Transformation, brew potions flying to towers, buff icons.

## Druid (shop only, no number key)

- [ ] Thorns: a spray of thorns in a small cone towards the target. Purple from Heart of Thunder (2-x-x), green from Heart of Oak (x-2-x), Poplust / Avatar of Wrath thorns at x-x-4 / x-x-5.
- [ ] Heart of Thunder (2-x-x): lightning jumps from bloon to bloon (up to 5 hits). There's no lightning art yet, so you'll only see bloons pop.
- [ ] Druid of the Storm (3-x-x): a tornado (a swirly stand-in sprite) that blows bloons back and removes glue / freeze from them.
- [ ] Ball Lightning (4-x-x): a slow ball that zaps a random nearby bloon every ~0.35 s.
- [ ] Superstorm (5-x-x): bigger tornado.
- [ ] Druid of the Jungle (x-3-x): every ~2.6 s a vine grabs any non-MOAB bloon anywhere on screen and destroys it, then leaves a root that pops bloons passing over it for 4.5 s. In the real game the bloon is held for 1.4 s first.
- [ ] Not done yet (don't report): Heart of Oak regrow removal, Heart of Vengeance / Avatar of Wrath speed-up from lost lives, Poplust buff, Jungle's Bounty cash, Spirit of the Forest track vines, all abilities, lightning art.

## Spike Factory, Banana Farm, Monkey Village (shop only, no number key)

- [ ] Spike Factory: during a round it throws spike piles onto the track in its range; a pile shrinks one spike per pop and vanishes at round end.
- [ ] Faster Production (x-1-x+) throws 4x as fast for the first few seconds of each round (x-0-3: 3 s, x-0-5: 10 s).
- [ ] Long Life Spikes (0-0-3) survive 1 round end, Perma-Spike (0-0-5) 3. Their lifespans only tick during rounds.
- [ ] White Hot Spikes (2-x-x) show the glowing pile and pop Lead; Spiked Balls (3-x-x) do +3 to Ceramics; Spiked Mines (4-x-x) explode and burn when used up or expired.
- [ ] Banana Farm: 4 bananas per round land 20-40 units from the farm. Move the mouse over one to collect $20 (a yellow "+$20" floats up). They vanish after 15 s.
- [ ] How close the cursor has to be is a guess (12.5 units for normal, ~19 for EZ Collect). Say if it's too fussy or too easy.
- [ ] Bananas come out very fast (the data says one every 0.05 s until the round's count is reached). In the real game they may trickle out over the round. Tell me which it is.
- [ ] Marketplace (0-0-3+) pays straight to your cash with no bananas. Banana Crates (4-x-x) are worth $300.
- [ ] Monkey Bank (x-3-x): the upgrade panel's title shows "Bank $x / 7000"; press C with the bank selected to collect. 15% interest each round. Selling also pays the bank out.
- [ ] Monkey Village: towers in its radius get +10% range (the range circle grows), Jungle Drums (2-x-x) +15% attack speed, Primary Training (3-x-x) +1 pierce and faster darts for Primary towers, Radar Scanner (x-2-x) camo detection, MIB (x-3-x) lets everything pop Lead, Black, White, Frozen and Purple.
- [ ] Monkey Business / Commerce (x-x-1/2): towers bought or upgraded (up to tier 3) in its radius are 10% / up to 25% cheaper; Monkey Town (x-x-3) +50% pop cash for towers in range.
- [ ] Shinobi Tactics (Ninja x-3-x) now speeds up Ninjas near it (8% each, stacking up to 20).
- [ ] Wizard bolts, fireballs and Dragon's Breath now show a sprite (the game draws them as particles; this is the first frame of their texture).
- [ ] Not done yet (don't report): Spike Factory's Close / Smart / Far / pick-a-spot target modes, Spike Storm / Carpet of Spikes, IMF Loan, Banana Central / Central Market buffs, Monkey-nomics, Grow Blocker, Call to Arms, Homeland Defense, Monkey City income, Monkeyopolis, Primary Mentoring's free upgrade.

## Wizard Monkey (key 9) and Super Monkey (key 0)

- [ ] Wizard: purple bolts; Guided Magic (1-x-x) bolts curve to bloons; Arcane Blast (2-x-x) has the bigger blast art.
- [ ] Fireball (x-1-x): every ~2 s a fireball that explodes in a small area.
- [ ] Wall of Fire (x-2-x): an orange disc appears on the track closest to the Wizard every ~6.5 s and burns bloons for 4.5 s.
- [ ] Dragon's Breath (x-3-x): a fast stream of short-range flames.
- [ ] Shimmer (x-x-3): camo bloons near the Wizard (big radius) lose camo every 2 s.
- [ ] Super Monkey: very fast darts; Laser / Plasma / Sun Avatar art per tier; Robo Monkey (x-3-x) shoots from two arms (two streams).
- [ ] Dark Knight (x-x-3): spinning blades.
- [ ] Not done yet (don't report): Phoenix, Necromancer, Sun Temple sacrifices, all abilities.

## Ninja Monkey (shop only now)

- [ ] Shurikens spin and hit camo bloons; the Ninja picks camo bloons first.
- [ ] Seeking Shuriken (x-x-1+): shurikens curve onto their target and pick a new one if it pops (the turn is instant, as the data says, so it may look snappy).
- [ ] Sharp Shurikens / Double Shot (2-x-x+): the fan of shurikens wobbles a little (random spread up to 5°).
- [ ] Distraction (x-2-x+): about 1 in 7 hits blows a bloon back along the track (less for Ceramics, never MOABs).
- [ ] Counter-Espionage (x-2-x+): camo bloons it damages lose camo for good, children too. They'll still look camo (only the logic changes).
- [ ] Caltrops (x-x-2+): every ~4 s a caltrop flies onto the track near the Ninja and pops bloons that run over it.
- [ ] Flash Bomb (x-x-3+): every 4th throw is a bomb that stuns a group for 1.3 s; stunned bloons take +4 from shurikens.
- [ ] Sticky Bomb (x-x-4): a bomb sticks to a MOAB and goes off after ~3 s for 450 plus a splash. Master Bomber (x-x-5) throws them map-wide for 3000 and stuns.
- [ ] Not done yet (don't report): Shinobi Tactics' buff to other Ninjas, Bloon Sabotage / Grand Saboteur abilities, Grandmaster's damage-percent bomb.

## Ice Monkey (key 5) and Glue Gunner (key 6)

- [ ] Ice Monkey: a light-blue ring flashes around it when it fires; bloons it hits pop one layer and the children turn blue and stop for about 1.5 s (Ceramics half as long).
- [ ] Frozen bloons can't be popped by darts, tacks or boomerangs, but bombs pop them.
- [ ] Ice Monkey ignores Lead, White, Zebra and MOABs (they don't freeze).
- [ ] Arctic Wind (0-3-0+): bloons inside the slightly-bigger-than-range circle move slower (not Lead, White, Zebra, MOABs or camo).
- [ ] Permafrost (2-x-x): bloons stay slowed after thawing.
- [ ] Glue Gunner: glued bloons turn yellowish and move at half speed; the children keep the glue for 2 more layers.
- [ ] It doesn't keep re-gluing the same bloon while unglued ones are in range; it never shoots MOABs until MOAB Glue (0-0-3).
- [ ] Corrosive Glue (2-x-x): glued bloons lose a layer every 2 s.
- [ ] The glue blob looks right (yellow, green from 3-x-x, pink on path 3).
- [ ] Side effects of the same system: Bloon Impact (Bomb 4-x-x) stuns bloons (not MOABs) for 1.4 s; MOAB Domination (Boomerang x-x-5) sets bloons on fire; MOAB Press briefly stops MOABs; Maim MOAB (Sniper 4-x-x) stops MOABs for 3 s, Cripple MOAB (5-x-x) for 7 s with +5 damage per hit.
- [ ] Not done yet (don't report): the game's real frozen/glued bloon overlays (tinted for now), Snowstorm / Absolute Zero / Glue Strike / Glue Storm abilities, Cryo Cannon / Icicles / Glue Splatter / Bloon Solver extras, Embrittlement's extra damage is in but untested.

## Look and selection

- [ ] Sniper Monkey shows its small range circle (20) when selected and while placing, even though it shoots across the whole map.
- [ ] The selected tower gets a white outline; others keep their dark outline.
- [ ] Boomerang, Sniper, Tack and Bomb now have their dark outline (it's baked into their meshes; the width is my guess).
- [ ] Every tower has a soft round shadow under it, also while placing.

## Boomerang Monkey (key 2)

- [ ] Boomerangs curve the same way as in the real game. The path is the game's own, but which side it loops to is my guess (P-PATH). If it's mirrored, say so and I'll flip it.
- [ ] The loop size looks right next to the range circle (the path isn't stretched to the target).
- [ ] Long Range Rangs (0-0-1, 0-0-2) loops wider. Kylie Boomerang (0-0-3+) flies straight out.
- [ ] Kylie Boomerang hits the same bloon more than once (it forgets hits every 0.3 s).
- [ ] Glaive Ricochet (3-0-0+): glaives bounce from bloon to bloon.
- [ ] MOAB Press (0-0-4): a second throw only at MOABs, BFBs, ZOMGs and DDTs, never BADs, and it pushes them back a bit.
- [ ] Glaive Lord (5-x-x): three glaives orbit the monkey and pop what they touch. The orbit speed is a guess.
- [ ] Every upgrade has its own monkey model, projectile art, icon and portrait.
- [ ] Not done yet (don't report): MOAB Domination's burn, Turbo Charge / Perma Charge abilities, the flip-side button.

## Drag to place

- [x] Drag a tower sideways out of the shop onto the map. Confirmed working.
- [ ] Releasing on a blocked spot (track, tree, another tower) keeps the tower in hand, so a click places it.
- [ ] Dragging back over the shop and releasing cancels.
- [ ] Dragging up and down in the shop still scrolls instead of picking up a tower.
- [ ] Clicking a tower in the shop, then clicking the map, still works.

## Keys

- [ ] 1-9 and 0 pick Dart, Boomerang, Bomb, Tack, Ice, Glue, Desperado, Sniper, Wizard and Super (shop order; the Desperado sits before the Sniper in the shop, so Sniper moved to 8 and Ninja is shop-only).

## Mod entity API and performance follow-up (2026-10-29)

- Entity ID/layer patching, damage overflow interception, fire overrides, purchase vetoes,
  and invalid-decision fallback pass the local integration checks.
- Historical performance failure (resolved by the segment/key work below): late_game_load(4,6000,1800) measured 5.382 ms average /
  20.480 ms worst through Game::step and 5.529 / 23.683 ms calling step_native directly.
  The extracted game.json SHA256 was identical for both runs. Both exceed the existing
  2.6 ms average / 10 ms worst guard. Bypassing the step event wrapper did not resolve it;
  this is not an A/B measurement of every per-hit/emission branch. Keep the guard unchanged.
- These historical timings are not an official-game comparison. See the matched
  reference/optimized measurements in benchmarks/README.md for the fix.

## Runtime subscription controls (2026-10-29)

- Passed 21 mod-related Rust checks (including local asset integration) and 6 SDK checks.
- Muted hooks preserve owner state and UI; UI callbacks re-enable them. Other owners'
  subscriptions remain active. Invalid names reject the whole command batch.
- This verifies the native fast-path masks, not an FPS improvement measurement.
  The native late-game finding above is resolved by the subsequent measured fix.

## Simulation and shop fixes (2026-10-29)

- Passed: 164 default renderer tests (28 deliberately ignored), 21 mod checks including
  local integration, and the 1,800-frame reference/optimized state comparison.
- Passed unchanged performance guard after the final Sandbox fix: 1.306 ms average,
  8.143 ms worst against 2.6 / 10 ms limits. Paired measurements are in benchmarks/README.md.
- Shop taps: the same ordinary tower twice within 0.3 seconds opens that tower's existing
  upgrades screen, including when unaffordable. Scrolls, pull drags and other tiles cancel
  the pair. This does not attempt to show a tower upgrade tree for heroes.
- Sandbox: base and temporary ability attacks stop at zero health; simulation continues
  and attacks resume after health is restored. The existing regression test now passes.

## Sandbox controls follow-up (2026-10-29)

- Four Sandbox checks pass: zero-health stop/resume, both tower counters reset,
  generated round selection/scaling reversal, and Sandbox-only content hooks.
- Round selection no longer clamps generated freeplay to the fixed exported list.
  Round 200 starts; returning to round 1 restores ordinary Ceramic health/children.
  Custom round sets without generated groups keep their existing bound.
- Freeplay budget arithmetic uses f64 before multiplication, preserving ordinary
  round budgets and preventing intermediate i32 overflow for large entered rounds.
- Sandbox/freeplay round labels omit the fixed-mode end round.

- Existing freeplay-generator regression passed; optimized build passed. Sandbox
  screenshot confirms the single round number and open bloon panel; no script errors.
  BTD6.exe was replaced and its SHA256 matches the tested build.

## Mod terminal and co-op entry (2026-10-29)

- Seven mod-browser checks and two co-op-menu checks pass; optimized build passed.
- Mod rows have immediate switches separate from row selection. Selecting a row shows
  its properties/settings; guest room selection remains read-only.
- Verified native screenshots: mod-terminal-final.png (Practice Start settings visible)
  and coop-terminal-final.png (real locally hosted lobby), in local_extracted/ui-cleanup-check.
- Hosted lobby shows Mods at bottom-right, clear of the bottom-left hero picker and Ready.
- Benjamin artwork/native fonts and green terminal panels reuse existing assets; no
  per-frame filesystem scans or additional texture decoding were added.

## Simplified Mods UI (2026-10-29)

- Nine mod-browser checks pass, including independent switches, conflict reporting,
  host/guest permissions, settings persistence, bounded local icon paths, and tinted
  native button clips retaining their original scale motion.
- Normal enabled-state captions/ON/OFF labels and the persistent footer are removed.
  The error notification remains available for invalid/conflicting selections.
- Custom icon fixture verifies list/details artwork, with an intentionally corrupt
  PNG falling back to the normal mod icon without a crash. Assets stay in the ignored
  ui-cleanup-check case directory. No user mod/settings files were changed by this check.
- Documentation for the optional local icon.png convention is in mods/README.md and
  website/public/mods/reference.md. Icon decoding remains lazy; the faint header signal
  uses existing native sprites, with no per-frame asset work or fullscreen effects.
- Final optimized build passed. mods-polished-final.png verifies the matching green
  utility buttons after native animation, enlarged panes, descriptions/settings, custom
  icons and corrupt-image fallback. BTD6.exe replaced; installed/build SHA256 matched.

## Native Mods menu and direct numeric entry (2026-10-29)

- Nine targeted mod-browser checks pass using an unoptimized renderer test crate
  with optimized dependencies (temporary command-line profile override to reduce
  compiler memory pressure). No permanent build-profile change was made.
- Direct setting entry checks cover typed values, persistence without enabling a
  mod, rejection of step-misaligned values, empty input, cancellation, and recovery.
- Existing selection/switch, invalid/missing mod, settings reset and guest checks pass.
- Click processing retains field/row hit rectangles while committing and rebuilding,
  so a click that saves one field can also focus the next field or select a mod.
- Final validation: 10 mod-browser tests and 2 co-op-menu tests pass. The extra
  regression verifies a click commits one numeric field and focuses the next, or
  commits the field and toggles a mod, without requiring a second click.
- Optimized build passed with a temporary single-codegen-unit override for the
  renderer to fit alongside concurrent asset extraction. Native UI screenshot
  mods-native-final.png reviewed; BTD6.exe replaced and build/install hashes matched.
- Phone-viewable screenshot: https://files.catbox.moe/3j2jxt.png

## Consistent Mods visual reference (2026-10-29)

- Ten mod-browser behavior tests pass after the styling changes.
- Standard optimized game build passed; mods-consistent-final.png reviewed at 1600x900.
- Extras/Advanced reference: round BlueBtnCircleSmall toggle geometry/endpoints,
  rectangular panel cards instead of pill list rows, rounded blue insets throughout,
  and compact inline title/icon. Numeric entry and its existing regression checks remain.
- BTD6.exe replaced and its SHA256 matched the reviewed build. The screenshot case
  now uses default mod icons; previous custom/corrupt fixture icons were removed only
  from that ignored case, leaving the user's real mods untouched.

## Mods header spacing and list descriptions (2026-10-29)

- Ten mod-browser checks pass. Standard optimized game build passed.
- Reviewed mods-header-final.png at 1600x900: title/icon and utility buttons share an
  inset header baseline; descriptions sit below mod titles and fit without touching
  the switches. Full descriptions remain in the right pane; long previews truncate.
- Installed BTD6.exe and verified its SHA256 against the reviewed build. Summary text
  is generated only during list rebuilds, preserving the existing rendering pipeline.

## Mod settings fields and compact reset (2026-10-29)

- Ten behavior tests pass, including resetting during an invalid uncommitted edit.
- Standard optimized build passed. mods-fields-final.png reviewed at 1600x900:
  compact reset beside version, complete rounded input borders with darker fill,
  matching native square steppers aligned with the fields, no large bottom button.
- BTD6.exe replaced and its hash matched the reviewed build. Focus uses a gold frame;
  input fields retain typing/Enter/Escape/paste behavior without button press scaling.

## Mods selection, search and status filters (2026-10-29)

- Thirteen mod-browser checks pass: previous behaviors plus case-insensitive multiword
  search across names/IDs/descriptions, clear/no-results, combined status/query filters,
  preserving hidden enabled mods during toggles, long-query display bounds, and keyboard
  focus moving from search into numeric settings without dropping the query.
- List and details scroll reset when changed results select a different visible mod.
  Text search refreshes cached cards without rescanning the mod directory per keystroke.
- Standard optimized build passed. Reviewed mods-search-final.png: native gold card
  selection, search bar and icon-labelled All/Enabled/Disabled filters fit above the list.
- BTD6.exe replaced; its SHA256 matched the reviewed optimized executable.


## Achievement browsing and Mods outline (2026-10-29)

- Selected mod cards retain their blue interior with an inset gold outline.
- Achievement viewport now clips cards; offscreen fixed-size cards skip descendant
  layout, texture loading and drawing, and clear stale descendant hit rectangles.
- Audited the installed GameData achievement references against the exported catalogue:
  162 source entries, 162 exported, no missing or extra IDs. Verified the final row
  (Marshmallow Maxing / Power Creep) via RRBTD6_ACHIEVEMENT_BOTTOM=1 in an autotest.
- Reviewed optimized top, bottom and Mods screenshots under
  local_extracted/ui-cleanup-check/. All 13 mod-browser, 2 grid and 2 catalogue
  checks passed. Production optimized build passed.


## Menu opening work and co-op header (2026-10-29)

- Co-op room Mods moved inside BgPanel at its top right, beside the Standard header.
  The button retains its mod count and host/guest flow; frontend clicks use the new
  shared path constant. Offline visual fixture: RRBTD6_COOP_MODS_PREVIEW=1 with
  RRBTD6_AUTOTEST (does not create or simulate a network room).
- Menu snapshots now average 8x8 framebuffer pixels on the GPU before readback,
  retaining the existing CPU blur, vignette and tint. Physical framebuffer sizes
  include Windows DPI. RRBTD6_CPU_MENU_SNAPSHOT=1 retains the reference path.
- Actual-context RRBTD6_MENU_SNAPSHOT_CHECK passed at default, 1301x733, 960x960,
  and 1800x800 windows: maximum CPU/GPU output channel difference 1/255.
- Opening sprites decode on the existing bounded four-job loader; uploads remain
  on the render thread and finish before entrance animation. Reference switch:
  RRBTD6_SERIAL_UI_WARM=1. First-group texture count remains bounded.
- Nineteen targeted tests passed: 2 co-op controls, 13 Mods, 2 catalogue, 2 grid.
  Reviewed Mods, Heroes, Maps, Profile and co-op header screenshot smoke captures.
- RRBTD6_FRONT_OPEN_AFTER=100:achievements (with screenshot autotest) exercises
  normal Home -> Achievements separately from loading directly into the page.

The GPU snapshot pipeline is exercised during loading before the first menu click,
including when startup is skipped. This avoids paying driver shader compilation
during the first Achievements/Maps/Profile transition.

Final optimized build passed; optimized pixel guard, co-op header and pause
smoke captures passed. Root BTD6.exe replaced and SHA256 matched the tested build:
D4666D5BD3EEC27865ECEA06C66AA320961CC08F9BAFBC66C261ADC1F777FF0F.
Home -> Achievements opening measured 50.453 ms reference vs 38.249 / 36.000 ms
optimized; see benchmarks/README.md for setup and remaining-hitch limits.


## Achievement card pooling (2026-10-29)

Only viewport cards plus two buffered rows are instantiated; the normal 2160-unit
viewport retains 10 card trees rather than 162. Full metadata/search remain loaded.
Grid logical ranges preserve native layout and full scroll extent. Existing cards
are recycled on scroll/search; nearby sprites prefetch using bounded workers and
cooperative render-thread uploads. Progress binds by catalogue ID, and the header
counts the full catalogue even during search. Verified top, final row, one/no
results and reset; 3 achievement checks and 2 existing grid checks passed. Final
optimized build passed and BTD6.exe was replaced (SHA256
1B06F1A8175216559374D61A71311D08CED8009A12C21F58960DBBF54B4BD09E).
This reduces instantiated card trees by 94%; no additional FPS improvement is
claimed from the single final capture (concurrent asset work affects timings).

### Steam fresh setup test (2026-10-29)
- Launch Steam BTD6 with the updated RRBTD6Installer.dll. Choose a new empty parent folder when prompted; setup creates rrbtd6 beneath it. Keep BTD6 open and follow the MelonLoader terminal bar, percentage and ETA. Time the full preparation; do not reuse prepared assets for the first-run measurement.
- Preview payload is Mods/RustTD6SetupPreview (launcher, client, tools ZIP and SHA256 manifest). Removing that optional preview folder restores the ordinary GitHub-download path; do not remove it before this test.
- Verified: optimized game build, main-menu screenshot with Trophy Store in the Achievements slot, installer C# build (0 errors), progress/helper tests 8/8, extraction-plan tests 15/15, launcher recovery tests 14 passed/1 ignored. Full clean extraction and native prompt interaction remain to be tested in Steam.
- Achievements is removed entirely, superseding earlier virtualized-menu test instructions.

### Parallel installer timing (2026-10-29)
- Steam preview now includes memory-aware parallel model batches. Repeat setup from Steam BTD6 to pick up the new tools payload. Use a new empty folder for a comparable clean first-run time. Inspect the terminal's worker count/model progress when it reaches tower preparation.
- Early ETA (e.g. 54 minutes at 1.4%) extrapolates a small sample of startup stages and is not a measured full-install time. Do not claim the under-30-minute target until a complete clean run is timed.

### Updated Steam setup test (2026-10-29, parallel maps)
- Relaunch Steam BTD6 to use the shorter setup dialog and updated tools. Map preparation now runs in parallel as well as model preparation. Allow setup to finish and record full elapsed time; component timings do not establish the full-install target.

### Setup cache test (2026-10-29)
- Next Steam setup attempt includes bounded prefab/PNG/decoded-clip reuse. Runtime performance and memory are unaffected. Already-running extraction processes keep their existing tools. Full installation time still requires a complete clean run.

### Artwork setup batching (2026-10-29)
- Next Steam setup attempt batches upgrade and later tower/hero icon/portrait exports. Sample improved 70.0 s to 10.4 s with 64 identical files. Measure the complete fresh setup to establish actual total duration; existing running installations retain their original tooling.

### Invariant animation data (2026-10-29)
- Next Steam setup uses precomputed static matrices and vertex helper arrays during animation baking. Twelve-model sample is another 10% faster with 91 identical output files; exact reference-math checks cover rotating and animated cases. Existing running extraction tools are untouched.

### Indexed clip sampling (2026-10-29)
- The next Steam setup attempt includes faster streamed-key lookup, precomputed clip binding offsets and scalar dense-sampling bounds. Twelve-model sample improved another 15%, with 91 identical files; full clean installation duration remains unmeasured.

- [ ] Monkey Village 0-0-5 (Monkey-Opolis): with no Banana Farm in the Village's range the upgrade shows "Requires Banana Farm" and can't be bought. With farms in range it costs $5,000 per farm (before discounts). Buying it removes those farms (no refund) and its crates pay more the more the farms were worth.
- [ ] Monkey Village buff icons: two Villages near a tower show each buff icon once, with no "x2".

## Ultimate Crosspathing (Windows data audit)

Run `cargo test -p btd6-game extracted_crosspath_states -- --ignored` with local game
data. The test checks generated models, purchases 15 upgrades, activates Spike Storm,
compares explosive mine coverage with the track supplier and activates ScrapT5Cash.
Rendered checks used the game's autotest mode and isolated settings. Gallery cases
exercise the selected state directly. They do not test purchases or the upgrade menu.

For the offline comparison, use a local checkout of doombubbles/ultimate-crosspathing
at ff0f451 and Python with zstandard installed. Load a match with only Ultimate
Crosspathing at its defaults. Pass that match's file from
`local_extracted/cache/mod-tiers` to
`python tools/rec/compare_uc.py <upstream-checkout> <pack.zst>`.
Use the matching local extract with decoded objects. Other content mods or Monkey
Knowledge can change the numbers. The script reads the upstream binary tables and
accounts for applicable runtime fixes. It exits nonzero on differences.

- [x] The offline audit matched 4,374 bodies, portraits, tower ranges and attack
  layouts, 2,463 ability names and cooldowns, and 10,320 weapon intervals, animation
  states, eject offsets and projectile displays. The comparison includes 93 air
  Bloonscrapper states and 432 carrier rotations. The audit does not compare every nested effect or ability.
- [x] Purchased 5-5-5 and inspected the Super Monkey's two arms and ability buttons,
  Dartling beam and guns, and Mermonkey tentacles. With 350,000 cash the autotest
  stops before the Paragon purchase for Spike Factory, Buccaneer and Engineer.
  Confirmed Perma-Spike, Carrier Flagship with planes and Sentry Champion.
  On round 55, manual Spike Storm succeeded at frame 135 after the opening volley.

- [x] Bought Spike Factory 5-5-5 and activated Spike Storm during round 55. Mines covered
  the visible track and all eligible tenths of the simulation path. The first and last
  tenths are outside the supplier's points on this map.
- [x] With Max Tiers 7, Dart stopped at 5-2-0. With mods off it also stopped at 5-2-0.
  With defaults Beast Handler stopped at 0-5-5 and all five Powers Pro reached 3-3-3.
- [x] Rendered Dart 4-3-3 and 5-5-5, Bomb, Dartling, Wizard, Druid, Engineer, Ice,
  Alchemist, Super Monkey and Glue at 5-5-5, and Tack 5-0-5 without a crash.
- [x] On Spice Islands, rendered Buccaneer 3-3-0, 4-4-0, 5-5-2 and Sub 2-5-5.
  Both takedowns activated and carrier planes spawned.
- [x] Two rendered clients loaded the room manifest and matched at frame 180 after
  placing, upgrading, fighting and selling. The fixture upgrades Dart to 1-0-0.
- [ ] Repeat a 5-5-5 purchase on both clients and verify the guest approval screen.
- [ ] Use the Mods UI to reset Max Tiers to 15. Verify new states' looks follow their
  left parent chain and check costs and upgrade icons at each purchase.
- [ ] Compare Storm explosions against ordinary Super Mines. Check hot spikes at
  3-4-0 and the 1-5-0 storm. Both lower states rendered and Spike Storm activated.
- [ ] Count beams and check width on Dartling 4-0-5 and 5-0-4. Check Temple 4-2-5
  facing and ability targeting on 5-5-5 Super Monkey, Alchemist and Engineer.
- [ ] Verify carrier broadside angles, plane camo and Sub shared vision against camo
  targets outside its own range. Check Mermonkey 5-0-4 and 0-5-4 trance picker.
- [ ] Check bank payouts precisely at capacity on 5-3-2 and 3-5-2, and direct cash
  without pickups on Farm 5-5-5, 5-3-0 and 5-0-3.
- [ ] Count Supply Drop crates and Bomb Blitz triggers. Check Ice radius at range + 5.
- [ ] Measure 5-5-5 and 5-0-3 Glue slow durations on MOABs and verify Boss and BAD
  immunities. Check Mauler damage on cluster explosions at 5-3-5 and 3-3-5.
- [x] Compared 3-3-0 cannon intervals with 2-3-0 divided by five and checked slots
  4 and 5 across all attacks on carriers.
- [ ] Trace seeking Boomerang 5-0-3 in flight after removing FollowPath.
- [ ] Check 4-0-5 shredding, 0-3-3 and 5-5-5 held bloons, 2-5-2 scrap collection
  and the preloaded projectile's impact. Repeat 5-5-5 in a new game with Scrap Mode 1. The 5-5-5 cash ability paid 1,500 in simulation.
- [ ] Time Beacon follow-up and third strikes at 2 and 3 seconds and Boost durations
  at 15, 20 and 30 seconds. Check Tech Bot radius links and drone behavior.
- [ ] Mod API 2 merge (`claude/wasm-mods`), none of it run with game data yet: run
  `tools\mod_api_tests.ps1` (full run), and the recording comparisons, since `game.rs` changed.
- [ ] Mod API 2 in-game: build the examples (`tools\mod_examples\build_all.ps1`), enable a Wasm example
  (wasm-shield or ricochet) and play a few rounds; toggle it off and start a new game.
- [ ] Ultimate Crosspathing with the Mod API 2 merge: `upgrade_rules` still decide tower upgrades (heroes
  and towers without rules use the normal crosspath check), alone and together with a Wasm mod.
- [ ] Co-op with a Wasm mod on both sides stays in sync; a versus example starts and scores per player.
- [ ] Versus Lanes finished (`claude/versus-lanes-polish`): run `cargo test --bin btd6-game -- versus_lanes`
  with game data (the real-data match tests' driver changed). In a private co-op room on Twin Lanes: the
  how-to popup shows once per player; the left panel's text fits (lives, income, next wave and countdown,
  twelve send buttons in three columns and the wide lives button, locked ones dimmed until their wave;
  the last line shows "Incoming", the no-leak bonus and bought lives; "You win!" / "You lose" at the end); "Top lane" is the upper one on screen; the
  redrawn ground (chevrons, gates, bushes) looks right in 2D and 3D; the match ends for both players.
  Play a few matches for balance (prices, incomes and waves are untested guesses).
- [ ] Mods browser and HUD after the merge (`mod_browser.rs`, `hud.rs`, `frontend.rs`, `menus.rs`).
- [ ] Mod API 2 polish: a Wasm or Rhai script that fails shows a toast naming it (break a hook on
  purpose); a pointer-lock mod (first-person) releases the mouse on Escape and stays released.
- [ ] A modded ability whose `on_ability` upgrades another tower (a carrier to tier 5) no longer
  crashes or acts on the wrong tower; hero level-ups with an `on_tower_upgraded` script still fire once per level.
- [ ] Wasm panic message: make an example index past an array in a hook, rebuild it, and check the
  toast reads "panicked: ... (src/lib.rs:N)". Copy a Wasm example's folder under another name
  (same id) and check its script still runs.

### Extra tower tiers from a file-authored mod

Use the `add_tier` example in `mods/README.md` and add tier 7 to the same path.
Open the tower's Upgrades screen and confirm all seven cards fit the existing
rows. Check proportions, selection and hover descriptions, then switch to a
five-tier tower and confirm its original card sizing returns. Buy both extra tiers on a 5-2-0 tower, then
confirm the Paragon remains available when prerequisites are met. The ignored
`mod_tiers_extend_crosspaths_and_keep_paragon_purchase_available` test covers
the purchase and applies the real local extract.

- Mac install (Claude, 2026-12-14; none of it run on a Mac): the first install stays in one window from "Install RustTD6" to "RustTD6 is ready"; on "Get BTD6's Windows files", Copy command and Open Steam console both put `download_depot 960090 960091` on the clipboard; after the download, Try again finds it under `~/Library/Application Support/Steam/Steam.AppBundle/Steam/Contents/MacOS/steamapps/content` and setup deletes it when done. On the site, the Mac install popup's Copy button copies the command.
- Mac setup window (Claude, 2026-12-14; not run on a Mac): on a Retina screen the setup window stays 520 wide and fits its text when it changes height (it used to double in size with blank white around the text; if the bottom is cut off or has a gap, the 28-point title bar allowance in `launcher/src/ui.rs` `resize` is off); the Dock shows RustTD6's icon while setup runs from the installed launcher.
- Mac game window (Claude, 2026-12-14; not run on a Mac): Advanced > Window Size gives a window of the chosen size on a Retina screen, not twice it, with no strip cut off or left over at the bottom (the 28-point title bar allowance in `apply_window_size`, `renderer/src/main.rs`).
## Website: Mods gallery (Claude, 2026-12-16)
Built and link-checked in the cloud; the page was not opened in a browser:
- [ ] `/mod-gallery/` looks like the other pages (header, footer, blue page): a grid of tiles, one per mod in the
      rusttd6-mods catalogue (today only RustTD6 Utility), each a wide 16:9 thumbnail with the mod's icon in its
      corner, its name and one short line.
- [ ] Clicking a tile opens a white sheet over the page: the big picture on top (Utility's three scroll sideways), then
      the mod's details. Close, and a click outside the sheet, close it without the page jumping. Back in the browser
      closes it too. It fits a phone screen and scrolls if long.
- [ ] Download gets the catalogue's zip, and "Files on GitHub" opens the mod's folder in rusttd6-mods.
- [ ] A mod added to rusttd6-mods' index.json shows on the site after the next deploy or the daily run; one without a
      gallery shows a drawn card with its name.
- [ ] Home page: "See the mods" sits under "Read the Mod API docs" in Make it yours, and the footer has a Mods link.
- [ ] After this merges, the website workflow's "Mods gallery from the catalogue" step passes, and its daily run deploys.

## Tower fusion: the engine side (2026-12-25)
Simulated on made-up towers only (15 kinds, 15 upgrades each); never run on the game's data; its look was drawn once on Linux with stand-in shapes.
The mode itself is the `fusion` example mod, with its own list:
- [ ] A match with no mods looks and plays as before (nothing of this runs without a mod's `fusion` edit).
- [ ] `RRBTD6_FUSION_REPORT=fusion.md cargo test -p btd6-game fusion_report` on the PC with the game's data (PowerShell:
      `$env:RRBTD6_FUSION_REPORT="fusion.md"`): read which upgrades are handled, partly and not.

## Tower Fusion: the mod (2026-12-25)
Played only in simulated matches on made-up towers: button, picks, preview, wait, harder rounds, two co-op peers.
Its look was drawn once on Linux with stand-in shapes, never with the game's art. `python tools\modsdk.py build tools\mod_examples\fusion\mod.py --out mods\fusion\mod.json`,
then Reload Mods, switch on Tower Fusion and start a new match:
- [ ] The Fuse button sits over the ability bar at the bottom left and covers nothing, also with abilities showing.
- [ ] Fuse (or the key left of 1), click a Tack Shooter, hover an Ice Monkey: a ring on each, the panel says what it gains.
- [ ] Click it: both lift, spin together, flash and slam down as one tower with the other's things floating around it.
- [ ] The fused tower's shots look and hit like both. Upgrade it, sell it, save and load the match.
- [ ] Merge five or more towers into one: it grows and glows more, and the frame rate holds.
- [ ] Each of its shots has the colour of one absorbed tower, and the glow goes through them all.
- [ ] Absorb a tier 5 of a few towers you know: does the fused attack feel like that upgrade? (`fusions.json`, `upgrades`.)
- [ ] A Druid that absorbs an Ace 0-0-2 or higher flies the Ace's loop; 0-0-4 rides Spectre.
- [ ] Right click, Escape and the button again each put the picking away (press Fuse once more: it starts afresh).
- [ ] Round 31 and later send extra bloons only when something was fused; say if they are too many or too few.
- [ ] Co-op: each player has their own button and wait, and can't fuse the other's towers.

## Limits Off, an example mod (2026-12-25)
Tested on made-up data only (the edits reach the fields; brews add up and stay; beast power grows past full); never on
the game's data. Copy `mods/examples/limits-off` to `mods/limits-off`, Reload Mods, switch it on, start a new match:
- [ ] The mod loads, and its five switches show on its page (1 on, 0 off).
- [ ] Ultraboost on one tower goes past x10. Several Alchemists make a tower stronger with every brew, and none runs out.
- [ ] A Beast Handler takes a merge past full power, and its beast keeps getting stronger.
- [ ] A Necromancer's graveyard goes past its usual maximum and sends more undead.
- [ ] Two Monkey Villages with the same upgrade buff a tower twice.
- [ ] The frame rate holds with about 20 of each.

## RustTD6 Utility baked in (2026-12-18)
Unit tests and RRBTD6_AUTOTEST screenshots only; not clicked through in the game:
- [ ] Knowledge screen: every item learned, points 0, no Assign button; the tick switches one off (struck through) and on.
- [ ] Powers screen: the buy button says Free; buying adds one, Monkey Money unchanged; using one in a game takes it.
- [ ] Defeat > Continue costs nothing (Free) every time.
- [ ] An old settings.json with "rusttd6-utility" in mods and mod_switches loads; both are gone after the start, and the
      mods folder's rusttd6-utility is removed; no infinite cash or lives in any game.
- [ ] Welcome popup (RRBTD6_WELCOME=1): three cards, three pips; Let's Go! on What's different.

## Roaming matches: the engine side (Claude, 2026-12-25)
Tested on made-up towers and bloons, and looked at on Linux with stand-in art; never with the game's data. The mode that uses it
is the `monkey-squad` example mod, with its own list:
- [ ] A match with no mods looks and plays as before: collisions, planes and helicopters at the map's edges, bananas to the cursor,
      camera, the dark bars beside the map.
- [ ] Versus Lanes and First Person still play as before (the shared mod drawing and keys were touched).
- [ ] Controller, no mods: left stick and D-pad as before.

## Monkey Squad, the survivors example mod (Claude, 2026-12-25)
A bot played it on made-up towers and bloons, and it was looked at on Linux with stand-in art; never with the game's data.
Build and install: `tools/mod_examples/monkey-squad/README.md`. Map Monkey Squad, mode Squad:
- [ ] Every tower on the first screen has its picture and name; the cards show the right upgrade, picture and text, nothing cut off.
- [ ] Walking looks right for a Dart Monkey (hop, squash, dust), Bomb Shooter (low hop), Ace and Heli (fly), Village and Farm
      (shuffle), Sub and Buccaneer (cart). Which look bad from some angle?
- [ ] The camera follows without stutter; no flicker on the ground, no dark bars, the coast stops you.
- [ ] Towers shoot while they walk, buffs (Village, Alchemist) reach teammates, abilities go off by themselves, a Farm's bananas
      come to the leader, a Mortar, Dartling and Heli hit what's near.
- [ ] Bloons pop, freeze, get glued and blown back as on a track; a MOAB faces where it goes, rams, bounces and leaves a crate.
- [ ] A tier 5, a Sun Temple and a Paragon from the cards; the rest of the squad is still there afterwards.
- [ ] Too easy or too hard? At which minute does it end? (`src/kinds.rs` WAVES, `need` in `src/lib.rs`.)
- [ ] The boss, the Victory screen, Defeat and Restart. Frame rate with 200 bloons.
- [ ] Controller: left stick walks, the cards with stick or D-pad and A.
- [ ] Another map with the mod on plays as always.
