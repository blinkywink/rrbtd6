# Intentional deviations from the original game

Everything not listed here should match the original BTD6 exactly. These are the only
places the clone is meant to differ, by the owner's request.

## 1. No purchases: support-Ninja-Kiwi popup

- Opening the in-game store (any store/shop purchase screen) shows the store as it looks in
  the original, but blurred and with nothing clickable behind it.
- Over it, a small popup reads exactly:

  > Please support ninja kiwi through their official client. They also have an official
  > webstore where you can purchase items.

- Buttons:
  - **take me to the webstore** — opens https://btd6store.ninjakiwi.com/ in the browser.
  - **return home** — closes the store and returns to the main menu.
- Anywhere else that lets you buy something with real money (e.g. buying Powers, Monkey
  Money packs, Trophy Store real-money items, Insta Monkey packs) shows the same popup when
  the purchase button is clicked, instead of buying.
- The "+" (buy Monkey Money) button beside the Monkey Money counter is removed: the counter
  shows alone (front end, defeat screen).
- The Upgrades screen's "+" (buy Monkey XP) button is hidden, as the game hides it when the
  store has no product. Monkey XP is only a record of each tower's use: everything is unlocked.

## 2. FPS counter in the window title bar

- The "show FPS" setting shows the frame rate in the window's title bar (e.g.
  `RustTD6 58.2.873 - 144 FPS`: the window title is `RustTD6` and the client version), not drawn inside the game.
- **Show Performance Stats** (Advanced > Interface, off by default, 2026-12-08): in game, a translucent
  panel under the lives and cash (BTD6 has no such overlay) with the frame rate now / 5 s average /
  high, the 1% and 0.1% lows, frame time min / avg / max, the main thread's and the simulation's
  ms per frame, the process's CPU use (share of all cores) and memory (working set; peak resident
  size on macOS), bloon / projectile / tower counts, and a 3 s frame-time graph (slowest frame per
  25 ms, sim share in blue, lines at 60 and 30 FPS). Numbers refresh 4 times a second; hidden
  under full-screen menus.

- **Scroll Maps with Mouse Wheel** (Advanced > Interface, off by default, 2026-12-16, owner's request): on
  the map select screen the wheel turns the pages, one page per 2 notches. BTD6 ignores the wheel
  there; with the setting off, so do we.
- **Advanced Options icon** (2026-12-16, owner's request): the Settings screen's Advanced Options
  button (and the pause menu's, the same sprite) shows RustTD6's logo (white gear, balloon cut out)
  instead of the accessibility figure, baked in the game's button-icon style
  (assets/brand/advanced-icon.png, tools/assets/make_advanced_icon.py).
- **Mute in Background** and **Pause When Unfocused** (Advanced > Display, both off by default, 2026-12-16,
  owner's request): the first silences the game while its window is unfocused or minimized (the saved
  volumes are not touched); the second opens the pause menu when the window loses focus or is
  minimized in a single-player match (never in co-op, never under a test or recording harness).
- **Show Hotkeys On Shop** (Advanced > Interface, off by default, 2026-12-09, owner's request): in game, each
  tower's shop button shows its bound key (Settings > Hotkeys; the hero uses the Heroes key) in its
  top-right corner, in the cost text's style. BTD6 58.2 has no such setting (SettingsScreen,
  HotkeysScreen, Extra Settings, AccessibilitySettings and TowerPurchaseButton checked); unbound
  towers show nothing.

## 3. Advanced settings

- Advanced settings is two panes (2026-12-16, owner's request), the panel as wide as Hotkeys': a
  list of sections on the left (selected one green; the choice is kept while the game runs), the
  selected section's options on the right, one full-width row each. Sections: **Accessibility** (the game's
  own options), **Display**, **Graphics**, **Visuals**, **Interface**, **Main Menu**, **Mods**,
  **Controller**.
- The menu UI should be a bit nicer than a plain list (section headers, consistent spacing).
- The screen's title reads **Advanced Options** (the original says "Accessibility and Advanced Options").
- Every row, the original's included, is laid out alike (2026-12-01): the title left-aligned at
  the description text's x on a line at the row's top, the description under it, and the control
  (switch, slider with its value, dropdown) right-aligned at the same x on every row. The
  original centres its titles, puts a slider's title above it with an icon at its left, and dims
  an off toggle's title to brown; here every title is white and the switch alone shows the
  state. Tower Range Circle's title is left-aligned too, its four options centred as before.
- No **Full Resolution Textures** setting (removed 2026-12-01 at the user's request): 4K map
  textures are always halved on screens up to 2048 pixels wide, where they look the same. An
  old settings.json "full_textures" key is ignored.
- No **Memory Optimization** row (removed 2026-12-01 at the user's request; BTD6's
  ReleaseMemory toggle forces a garbage collection at the end of each round). Nothing is stored
  for it; an old settings.json "memory_opt" key is ignored.
- **Hide Boss Button** (off by default) hides the boss event button on the right of the main
  menu. The Legends, Shop and Odyssey buttons no longer exist (see 10), so they have
  no toggles; the Trophy Store sits in the former Achievements slot.
- **Hide Double Cash / Fast Track Button** switches the respective client preference
  off before hiding its control; unhiding does not switch it back on.
- The Bloons TV and its hit volume are removed from the home island at the user's request.
- Imported official saves show their native markers and a confirmation before a new local game.
  They cannot be resumed or overwritten yet; the imported snapshot is retained. RustTD6's own map
  saves (one per map, written as each round is won, docs/dev/research/saved-games.md) can be
  continued; they hold only the part of BTD6's MapSaveDataModel RustTD6 models so far (bloons and
  projectiles on screen, mutators and most behaviour data are not kept). A save made with another
  build, game data or Monkey Knowledge shows a short note instead of loading; one made with another
  mod setup asks (our CommonPopup: the save's mods, downloaded from the mod catalogue if needed,
  or the current ones, with a warning that this can break the game). Choosing the save's mods
  switches the enabled mods (they stay switched after the match).
- **Skip Startup Screen** (off by default): no splash, loading screen or opening animation; once
  the data has loaded the game goes straight to the title screen, finished, with its Start button.
- **Window Size** (Display, 2026-11-30): Default (the window as it is) or a 16:9 preset (1280 x 720,
  1600 x 900, 1920 x 1080, 2560 x 1440, 3840 x 2160) up to the monitor's resolution, plus the
  monitor's own size, picked from a dropdown (the co-op lobby's TMP dropdown; its list grows to
  show every size, opening upward when it would leave the rows' view). Applied when a size is
  picked and at start, to a windowed window. The game picks its resolution from the platform's own
  screen settings instead.
- **Limit FPS In Background** (on by default, 2026-11-30): at most 30 FPS while another window is
  in front; off, an unfocused window keeps the FPS Limit (a minimized one is always capped).
- No **Game Hints** toggle on the pause screen (2026-11-30): RustTD6 has no game hints (the
  round hints and first-time tips), so the switch is hidden; nothing is stored for it.
- Planned settings (added once the screens they skip exist):
  - **Always Use Cloud Save** — skip the "use your local save or your cloud save?" question
    after pressing Play on the startup screen, and always load the newest cloud save.
  - **Mods Button** — implemented as Show Mods Button in UI settings (see 7).

## 4. No Legends DLC modes

- The two Legends DLC modes (Rogue Legends, Frontier Legends) are not included, and none of
  their assets are extracted.
- The main menu has no Legends button (see 10), and nothing else in the client opens the
  Legends page.

## 5. Account login (planned)

- Logging in to and out of a Ninja Kiwi account from the game's own UI, and the startup
  screen, as in the original. Not built yet.

## 6. Co-op codes and servers (planned)

- Co-op games hosted by this client use peer-to-peer (iroh) connections, with 8-character room
  codes (letters and digits without 0 / O and 1 / I lookalikes) from RustTD6's room code service,
  or the long invite when the service can't be reached (coop/src/codes.rs).
- Entering a code first looks for an iroh game hosted by this client, then the official BTD6
  co-op servers, so it can play with both official and RustTD6 clients.
- Not built yet: connecting to the official co-op servers needs Ninja Kiwi's network protocol.

## 7. Mods

- Show Mods Button in Advanced > Mods is on by default (2026-11-30; the FPS limit starts at 60). The manager installs/selects/toggles
  file-authored mods and optional settings.
- Mods can also be made in RustTD6 with 58.0's own Mod Editor screens (docs/dev/MOD_EDITOR.md),
  opened from 58.0's Creator Hub (below; no 2,500 Monkey Money unlock) or **Edit Mod** on a mod
  made there. It saves BTD6's own package format into `<install>/mods_btd6_created`, which
  the BTD6 mod import reads, so a mod lists, switches on and goes to co-op as any other. Phase 1
  differs from the game's editor: towers, bloons, Powers and Monkey Knowledge only (round sets show
  read-only on the Rounds rail; no quests or Advanced editor); Powers and Knowledge use the tower view's layout (portrait
  and parameters) rather than their own views; bloons use 58.0's bloon view (ComponentBloonView:
  name, variant label, icon, variant chips) without its cash-per-pop, camo / regrow / fortified
  and immunity fields, children and visual states, and the browser lists each variant as its own
  tile (docs/dev/research/mod-maker-ui.md); Weapons and Abilities have selectable lists
  but no sub-tower or support tabs; the value editor has
  Set / Add / Mul and Cascade All / Direct / Isolate but no linked-changes inspector, cascade
  filter, clamps or priority; Effects offer the ready-made seeds of each weapon's projectile,
  weapon and emission (no display, knowledge-link, added weapon / attack seeds); no Icon Studio
  (the Mods icon stands in), sharing, publishing, Play / Sandbox test buttons, version history,
  duplicate, import / export. Names show from the game's localization where it has them. The side
  panel's Mod List also shows what the import made of the mod (each changed value before and
  after, or why it can't apply yet).
- API 1 supports cloned towers/bloons/modes, weapon/projectile/stat/round data edits,
  changes to all existing modes, and load-time text/visibility edits on frontend nodes.
- Authors can use tools/modsdk.py (Python SDK) or emit the manifest from another language.
  Mods can also carry Rhai or WebAssembly scripts (renderer/src/mod_runtime.rs, mod_wasm.rs) with
  counted, deterministic limits (section 15); no injected native DLLs run in the game. See mods/README.md and /mods/
  on the website. Existing Practice Start is only an optional Sandbox example.
- Reload applies to new/restarted games without restarting the client. Already running
  entities retain their definitions. Unsupported arbitrary behavior hooks, new scripted
  widgets/profile counters and custom art imports are future work.
- Private iroh rooms have a room-specific host-selected mod list. Data manifests transfer
  P2P (with each mod's art files and its Mods page icon and gallery PNGs, within the local
  Mods page limits), are hash/size checked, stay in the room snapshot rather than installed folders, and
  are compiled on every client. Guests inspect but cannot change the list. Changes reset
  readiness. Room-provided custom modes appear in the host's mode dropdown.
- Client executable/base game identity must match. The load barrier also verifies shared
  initial state. Official-server interoperability remains unimplemented.
- Local content mods bypass official events; co-op uses room mods rather than individual
  local selections. The original Sandbox cash/lives hook remains Sandbox-only.
- The Mods page (58.0's Mod Manager button on map, difficulty and mode select, beside Change Hero;
  and the home screen's Mods button opens RustTD6's own screen, below) opens on **58.0's own Mod Manager popup**, built from its
  prefab (ModManagerUI / SubscribedModItem, exported by setup): the title, "Mods at the top of the
  list will be applied first", All Mods, a row per BTD6-format mod (imported from BTD6's saves, a
  community download or RustTD6's Mod Editor) with its icon, name, Enable toggle, move up / down
  and, for a mod made in RustTD6's editor, Edit; OK and the dimmed background close it (Back
  returns to the screen it came from). Differences: All Mods switches every mod that can be on
  on or off (the game keeps each mod's choice under a master switch); the list order is saved in
  `<install>/mods/.mod_order.json` and the game data applies enabled mods in that order (mods
  not in it after, by id), while two mods setting the same value still can't be on together;
  rows have no like heart, cosmetic slot or expandable parts list (no NK account or per-part
  switches); a mod RustTD6 can't apply shows the game's notice pip and a
  greyed toggle (its reasons in plain words come with the pip's popup; pressing a row does nothing: the
  game's page behind a row is a Content Browser page); while the import runs a status strip with
  a spinner, the seconds so far, the importer's last progress line and the mods waiting tops the
  list, and if the import failed it says why and to press Reload Mods. Messages show on the
  sub-header strip. 58.0's all-mods switch in the extra settings (next to Double Cash / Fast
  Track) is kept: it shows with Show Mods Button (CanSeeMods), unticking it (saved as
  `advanced.all_mods_off`) stops every mod applying while each mod's own enabled state is kept
  (`modding::enabled` is empty; the Mod Manager keeps showing the selection via `modding::selected`)). The Mod Manager popup's All Mods toggle is the same flag (as in 58.0: SetService binds it to AllModsOn). Matches that bring their own mods (challenges, Custom, co-op rooms) still apply them.
- **Mod versions** (docs/dev/research/mod-versions.md): as in 58.2, a newer version is never
  installed by itself; the Mod Manager button's pip, the row's Update and the Content Browser
  card's update pip show it, and the player takes it (the old version is not kept). Differences:
  RustTD6 has no signed NK account query, so a newer version of a downloaded NK mod is found only
  as the game also finds one, from its Content Browser card or page (remembered across launches);
  RustTD6 catalogue mods (ours, not in the game) are checked against the catalogue's index.json at
  start and when the Mod Manager opens (at most once a minute), and their row's Update installs the
  new zip directly (size and SHA-256 checked) instead of opening a page. The Content Browser card
  no longer shows the version (the game's doesn't; its page does, "v4, 58.0").
- **Custom profile picture and banner** (2026-12-16, owner's request; BTD6 has only its own cosmetics):
  the profile's avatar and banner pickers have one extra **Custom** slot, first (top left); empty, it is
  an outline of the slot with a plus (tools/assets/make_custom_slot.py). Clicking an empty one opens the system file dialog (PNG or JPEG, on Linux also WebP; GetOpenFileNameW on Windows, NSOpenPanel on macOS; on Linux the desktop portal's FileChooser over D-Bus, then zenity, then kdialog when there is no portal); the picture is centre-cropped and
  resized to the game's own size (avatar 360x360, banner 1536x192) and saved as a PNG of at most
  64 KiB (custom_avatar.png / custom_banner.png in the data folder, and in picture_cache/ by hash;
  too big a PNG gets fewer colours, then fewer pixels, until it fits). It is selected and
  confirmed like any avatar; click the selected slot again to replace it (a new picture replaces the old one).
  In co-op the room entry lists the pictures' hashes (optional `avatar_pic` / `banner_pic`, left
  out when none, so older clients read the entry as before); the others fetch them by hash
  (Wire::AssetRequest / AssetChunk: a guest's from the host, the host's copy of a guest's from that
  guest), over 64 KiB or not matching the hash is refused, and keep them in picture_cache/ (64 at
  most). They show where the game shows that player's banner (lobby, victory screen) and avatar
  (their profile). **Show Other Players' Custom Pictures** (Advanced > Interface, on by default):
  off shows the default avatar and banner for others; yours always shows. Code: custom_picture.rs,
  coop/src/pictures.rs.
- **Auto-update Mods** (Advanced, on by default, 2026-12-16, owner's decision; the game has no such
  setting): 5 seconds after the game opens, and when the Mod Manager opens (at most once a
  minute), a background job updates catalogue mods to index.json's version (size and SHA-256
  checked) and each imported Content Browser mod to its newest version: candidates are the mods
  index's newest entries with the same name, each fetched with the card / page call (the package
  from NK's CDN), one request at a time at least 1 s apart; the newest with the same manifest id and
  a higher version is taken as the page's Update takes it (old package deleted, re-imported, on /
  off and order kept). It never runs during a match or in a co-op room (it stops between files if
  one starts; the import waits until it ends). Mods made by hand are never touched. No notice (the
  game has no matching toast); the page's version shows the new one. Off: pips and Update only.
  58.0's Perks button there is Social Season Perks, removed with Social Seasons (section 10).
- **Owner decision 2026-12-09, three places for mods:** (1) the **Mod Manager** popup (map / difficulty / mode select)
  is the one place to enable mods and lists both kinds in one list, BTD6 mods first, then RustTD6's own, with a plain
  "BTD6 mods" / "RustTD6 mods" line above each group when both exist (our addition; up / down moves only within a group;
  All Mods covers both); (2) the **Content Browser** (Social > Browse + Play) is only for Ninja Kiwi's community content,
  with an Odysseys tab that says "RustTD6 does not support Odysseys yet."; (3) the home screen's **Mods** button opens RustTD6's
  own Mods screen, only for RustTD6 mods (its Manager and Browse tabs are not shown there; pressing a row in the popup does
  nothing).
  RustTD6's own Mods screen shows no tabs: its list (mods in RustTD6's own format: content, UI
  and visual mods with their settings, All Mods, and the online
  catalogue's mods with Install / Update under them) starts right under the search box, plus Open
  Mods Folder, Create Mod and Reload Mods. (The Mod Manager / Browse Mods / RustTD6 Mods tabs of
  earlier versions still exist in the code but are hidden there.) The Enabled / Disabled
  filters of earlier versions are gone (search remains).
- **Content Browser Maps tab (2026-12-09):** lists NK community maps (from the community maps index, else NK's public newest / trending / mostLiked lists: names and codes only, no like or play counts). A card downloads the map and opens the difficulty and mode choice on it, as MapPanel.OpenPlayScene does. Each visible card's plays, win rate, upvotes, creator and preview come from NK's public map API per card (bounded parallel downloads and a disk cache). The cards are the game's map card (ContentBrowserMapPanel; the challenge card when setup hasn't extracted it). Maps play on RustTD6's own picture of the map (renderer/src/custom_map_render.rs: base terrain, areas, paths and stamps; corner sprites and props not drawn yet).
- **Browse Mods** (now Social's Custom Content > Play, see 14) opens 58.0's own **Content Browser** (ContentBrowserUI and its mod card
  ContentBrowserModPanel, exported by setup) on its Mods tab: Content Browser / Library tabs
  (Library: installed and favourited mods), the "Code / Search..." field (a 7-letter code or Mod
  share link opens its preview, other text searches the rows loaded so far), the sort dropdown (a press steps through Most
  upvoted / Most played / Newest: the published lists' orders, not NK's flavors), Refresh,
  Create (the Creator Hub, below), pages of 8 cards with the Icon Studio icon, name, maker and
  upvote count and the installed tick, and Page X of Y. The list loads in chunks of 96 as the
  player pages (the searching spinner while a page's chunk comes). The **Maps** tab is the Maps
  tab above and **Challenges** the Challenges tab below (both dimmed and inert only when setup
  hasn't extracted the challenge card); **Odysseys** shows an empty list that says "RustTD6 does not
  support Odysseys yet." Left out (no NK
  account): advanced search, the mod type filter, voting, mod avatars and banners,
  accolades, Nexus, curation and Continue. Pressing a card opens the game's own mod page over the
  browser (ModPackageView, as ModPanel.OnOpenClicked shows a published mod): the name, Icon
  Studio thumbnail, description, Mod Info with the version, upvotes and the share code (Copy puts
  it on the clipboard), Content and Add (Update for a downloaded mod's newer version, Select for another version of it; Remove once added; Back closes it). Differences: Content
  shows one item per kind the package changes with its count (Towers: 16, Bloons: 21, Round sets:
  1) rather than each changed entity; the maker's name shows only when the published list has it;
  the avatar, likes, favourite, stats, report,
  version history, Preview and Play (the game's editor session and NK account) are left out.
- The Content Browser's **Challenges** tab (2026-12-08; renderer/src/community_index.rs) lists
  BTD6's community challenges with the game's own challenge card (ContentBrowserChallengePanel:
  the map's art, name, upvotes, Play) from the maintainer-published per-sort lists (Newest / Most
  played / Most upvoted, 5,000 each), loaded 96 at a time as the player pages. The card's maker
  line shows the creator name and avatar when available from the public profile. The
  public data also supplies the win rate and like count. Favourites save locally.
  Voting, accolades and the completed tick require account data. "Code / Search..." takes a
  challenge's code or join.btd6.com/Challenge link (opens it) or searches the rows loaded.
  Pressing a card shows the game's ChallengeRulesScreen over the browser (towers with counts and
  paths, starting rules, rules, modifiers) filled from Ninja Kiwi's public Open Data
  (data.ninjakiwi.com/btd6/challenges/challenge/<code>: no account), with a line for its mode,
  map, plays, upvotes, win rate and code, and Play; Back closes it. Play (on the card or the
  rules) starts the challenge solo with its rules applied as the co-op Custom match applies the
  Challenge Editor's (game/challenge.rs); "any hero" is the hero picked. Library lists the
  challenges opened before. A challenge is fetched only when opened or played, one request at a
  time, never two within 5 s, and kept in `<install>/community_challenges/<code>.json` (not
  fetched again within 20 minutes; used offline). Differences: a difficulty and mode game.json
  has no model for (e.g. Medium Deflation) and a map RustTD6 lacks are refused with the reason;
  the powers' own counts, Instas, double cash and the seed have no rule here (disablePowers
  does); a challenge earns no map medal or Monkey Money; no daily challenges, no creating or
  uploading challenges.
- The Mod Manager's notice pip opens the game's play-blocked popup as the game does
  (ModItemView.ShowPlayBlockReason: PopupScreen.ShowOkPopup with no title, the reason and OK), with
  the game's own text: "This mod needs a newer version of the game." when the import says it
  needs a newer BTD6, else "This mod has errors and cannot play." (RustTD6 blocks a mod it can't
  reproduce exactly too, where the game would play it; the mod's page says why in plain words).
- The Content Browser's Create (and Create Mod on RustTD6's screen) opens 58.0's own **Creator
  Hub** (CreatorHubUI, exported by setup), as ContentBrowser.OnClickCreate does on the Mods tab:
  the rail of creation kinds with Mods selected ("N drafts", "Last edited ..."), the Continue
  card for the last saved mod ("CONTINUE - LAST EDITED ...", its name and asset count, Edit Mod)
  and the draft grid (New, the drafts with when each was saved, More), with CreatorHubText's
  own wording and age steps. The drafts are the mods made in RustTD6's Mod Editor (their files'
  save times), an asset is an entity the mod changes; Edit Mod, a draft or New opens RustTD6's
  Mod Editor and closing it comes back to the hub; Back closes it. Differences: Challenges /
  Odyssey / Maps show dimmed with no drafts; choosing one shows a line saying RustTD6 doesn't save
  challenges / support Odysseys / the Map Maker yet; More pages on through the drafts
  instead of opening the full library list; thumbnails are the game's loading image (no Icon
  Studio yet); Play Mod, sharing state, deleting a draft, accolades, Nexus and the info popup
  are left out.
- The community list (below) is also on RustTD6's screen's Browse Mods section, reached from a
  Content Browser card; it has a code field and Add (a 7-letter code, or a
  join.btd6.com/Mod/<code> link, read as BTD6 reads it). Add downloads that one mod from Ninja
  Kiwi's public content server (the same anonymous CDN request BTD6 makes; no NK account, session
  or login), keeps it in `<install>/mods_btd6_community/<code>.json` (RustTD6's own folder, not
  BTD6's saves) and imports it like a Mod Editor mod (greyed with the reason when it can't be
  reproduced exactly); it then lists in the Mod Manager. Remove (its page) deletes the download and its imported mod. There is no
  like / report / live search: BTD6's list comes from NK's signed account API, which RustTD6
  doesn't use (the list's search and sorts work on the published copy below). A code is fetched at most once per 20 minutes (cached with its ETag), one request at
  a time, only on Add. The card shows the package's name, version, game version and description;
  the maker's name (BTD6 looks it up through the NK account service) isn't shown. The browsable
  list is a maintainer-published copy of the search listing (per-sort chunks: names, counts,
  dates; loaded as the player pages), not NK's live search; each visible row's package (description, version, what it changes, the Icon
  Studio icon) is fetched from the same CDN as rows scroll into view (at most 2 at a time, not again
  within 20 minutes). Icons are composed on the CPU from the player's own extracted art
  (renderer/src/mod_icon.rs, a port of ModIconRenderer); text styles use the dumped TMP materials,
  and StickerArt's large-sprite downscale and the exact fade radius are not modelled
  (docs/dev/COMMUNITY_MODS.md).
- A mod (api 2) can set the world camera, a mouse look and a pointer lock (mods/README.md,
  "Camera"; 2026-12-10). While one is active the pause menu shows a plain **Reset camera** button
  in its top-left corner (not in BTD6's PauseScreen): it shows the stock camera until the mod sets
  the camera again. While a mod holds the pointer lock the hand cursor isn't drawn and the
  pointer is the map view's centre.

## 8. RustTD6 branding

- The window title is **RustTD6** and the client version. RustTD6 has its own icon (a white gear
  with a balloon cut out of it, on a rounded blue square; master assets/icon/rusttd6.png, every size made by
  tools/assets/make_icon.py): the game and launcher executables, the game window and taskbar, the
  Desktop / Start menu shortcuts and the installed-apps entry, RustTD6.app on macOS, the iOS app,
  the Linux app-menu entry, and the website's logo and favicon. Nothing of BTD6's own icon is read.
- The title screen shows our RustTD6 wordmark on a rounded blue panel where the BTD6 logo was.
- The settings screen's bottom line (BTD6: "© Ninja Kiwi Version …") shows only "Version" and the
  client version (the installed BTD6's major.minor and RustTD6's release number, e.g. 58.2.873),
  without the copyright text.

## 9. User requirements: mod platform, co-op and updates (2026-10-28)

These are requested behavior, not a claim that everything below is implemented.

- Sandbox: click cash or hearts/lives to enter testing values. Zero lives must never open
  defeat; towers stop attacking and editing lives back above zero allows testing to resume.
- Mods are a whole-client feature, not Sandbox-only: new modes, changes to one/all existing
  modes, tower and projectile changes, custom towers/projectiles/bloons, UI/menu changes and
  statistics extensions. Authoring should be simpler than BTD6 DLL injection.
- Apply/reload supported mods without restarting the client. Compile definitions into existing
  runtime structures, with no injected DLLs or mandatory per-frame scripting overhead.
  Do not pretend data definitions implement arbitrary new simulation behavior.
- Add a website mod documentation page explaining installation, manifest/API, examples,
  reload lifecycle, game integration, supported hooks and limitations.
- Private iroh co-op: the host chooses the room's mods before the room opens (see 14).
  Clients missing a selected version receive its data over P2P.
  Validate bounded content and hashes, isolate it from local installed mods, never auto-run
  native code, and require identical client/assets/mod/settings identities before starting.
  Changing room mods invalidates readiness. Official-server rooms must not use this path.
- Continue fleshing out playable co-op and the in-BTD6 setup/extractor DLL workflow.
- On launch, check GitHub for a newer client build and install compatible updates.
  If an update requires newly extracted assets, offer to keep playing the installed version
  or rerun the setup DLL inside BTD6 to extract the required data. Preserve the older working
  build/assets until the new extraction and update are complete; support offline fallback.
- Co-op is only between identical client versions. Make incompatible builds/assets clear
  in the room UI rather than allowing a desynchronized game.

- Authoring clarification: mods are authored as code/data files against a documented API.
  Do not build a cluttered in-game mod/tower editor. The in-game UI only manages installed
  mods, optional author-defined settings, and host-selected co-op mods.

## 10. Removed online/social modes (2026-10-28)

The owner wants the core BTD6 experience without these online/social modes. They are removed
entirely: no buttons, screens, settings, network fetches or game code.

- **Races**: the Home and Events race buttons, the race detail/rules screens, race practice
  (concurrent sent rounds, race timer HUD, Send Round button, practice results file) and the
  Send Next Round hotkey.
- **Boss Rush** and **Contested Territory**: their Home and Events buttons. Their original
  in-game elements (Boss Rush lives/tickets, CT tile ID) stay hidden.
- **Social Seasons**: the season overview and goals screens, Monkey Teams (team browser, My
  Team, Team Island) and Social Season Perks (Perks screen and Perks buttons). The co-op hub
  (Play Social screen) keeps Quick Match / Create Match / Join Match only.
- **Friends**: the friends page, Friends buttons, friends' map records on map select and
  difficulty select, and the friend code / friend request settings.
- Their Advanced settings toggles (Hide Race / Boss Rush / Contested Territory / Social Season
  Button, Hide Perks Button, Hide Friends' Map Records) are gone.
- The live-events fetcher no longer downloads the race, Contested Territory or Boss Rush feeds
  and event data; the account import no longer keeps race or friend settings.
- **Odyssey** and **daily challenges**: their Home buttons, the Events screen (and the events
  monkey on the island that opened it), the daily challenge pages, rules and challenge limits,
  and their live feeds. Boss events stay reachable from the boss button on the main menu.
- **Home screen**: the Legends and Shop buttons, and on the island the daily chest,
  Patch (quests), the tower gift box and the events and co-op event monkeys, along with the Daily Reward,
  Quests pages they opened. Their Advanced toggles (Hide Legends / Shop / Odyssey
  Button) are gone; Hide Boss Button and Show Mods Button remain.
- **Mailbox**: kept (Advanced > Main Menu's Hide Mailbox Button, off by default, hides it), but empty for now (RustTD6's patch notes will go there for 1.0, as the game
  shows its own). It shows "Mailbox Empty", with no new-mail glow or pip on its Home button and no
  code redeeming or delete toggle.
- **Twitch**: the pause menu's Twitch button. Hotkeys and Advanced move up a slot in its
  button column, and the side panel loses that slot (a button and its spacing) from its bottom.
- **Kept**: boss events (Home/Events boss buttons and rules), boss bloons, custom boss matches,
  and co-op (including co-op boss matches).

## 11. Local co-op and mod playground (2026-10-28)

This direction supersedes earlier login, cloud-sync and progression-unlock plans.
- No sign-in, linking codes, cloud account import or upload in the client.
- No mandatory tutorial, tower gift unlocks, tower/upgrade/hero/map progression gates.
  All gameplay content is available immediately; mode restrictions and in-match upgrade costs still apply.
- Focus: co-op, authored mods, Sandbox and late-game experiments. Normal map runs remain available.
- A local profile stores name, rank, stats and separate solo/co-op map medals. Rank is the
  game's (2026-11-30): each round's account XP, the RankInfo thresholds and veteran ranks, one
  Level Up screen per round end (the game pauses) or home screen visit, and each rank's reward
  (a knowledge point or Monkey Money, with its screen). Rank rewards that unlock a tower set or a
  hero have no screen: everything is already owned. Profiles from before keep their XP and get
  the ranks it reaches at once, with those ranks' knowledge points less the items learned (no
  Level Up screens or Monkey Money for them).
- Settings/Profile supports renaming and confirmed reset of local progression. Reset keeps
  the name, settings, installed mods and extracted assets.
- The profile panel (2026-11-30) is built from the game's SetNamePopup pieces (blue panel, title
  banner, input field, long buttons) and confirms on the CommonPopup. Its Backup copies
  local-profile.json, tower-xp.json and settings.json into a dated folder under Documents\RustTD6
  Backups and shows where; Restore lists those backups newest first and, after a confirm, backs up
  the current state and loads the chosen one (settings apply after a restart). Local only.
- The legacy setup DLL may seed a fresh local profile with the loaded game's display name only.
  It must not copy credentials, sessions or official account progression. RustTD6Setup.exe
  doesn't run inside BTD6, so it can't read that name: BTD6 keeps no plain or decryptable local
  copy of it (Profile.Save decrypts but holds no display name).
- Standard unmodified map wins award medals; challenge/custom/modded sessions do not.
  Black CHIMPS requires verified no-retry tracking and is not awarded by this prototype.

## 13. General-purpose mod platform direction (2026-10-28)

- Mods should eventually author custom maps, interactive menus/UI and whole gameplay
  rules, not just Sandbox settings or numerical tweaks. (An in-game editor came later: RustTD6's
  Mod Editor, section 7.)
- Replace the native three-path storage/UI assumption with extensible upgrade graphs
  before advertising fourth paths. Support per-upgrade prices, names, descriptions,
  icons, stats, attacks/behaviors, projectile changes and model/animation changes.
- Custom maps need registration plus path routing, placement areas, visuals, interactions
  and mode compatibility. Custom UI needs new widgets/screens plus functional actions.
- New behavior hooks must preserve fast native execution and deterministic co-op.
- Co-op rooms send mods' data, event scripts and model art (assets/, by hash, fetched in
  chunks on Download); custom maps are future work.
- Current implementation: upgrade_patch edits cost/tier stats/primary weapon/projectile
  and per-tier model/muzzle across later and crosspath states, and a hero's levels (all of
  them, xp per level); `ability` adds / changes / removes abilities by name; `crosspath` sets a
  tower's crosspath rule (its new combinations copy their nearest state's effects and model).
  Three paths, five tiers and the hero's existing levels (no new ones past its last) remain the
  current limit. Arbitrary custom UI and custom maps are still pending.

## 14. Simplified co-op entry (2026-10-29)

- Hide the retired Social Seasons progress badge and Social notification pip on Home.
- Social contains Create Game and Join Game, using the native co-op
  cards and opening/button animations. Remove Quick Match, team/event, creator and accolade
  sections from this entry screen. Create opens map setup; Join opens room-code entry.
- A room starts with no mods. The host's Mods button in the lobby (the boss button's place)
  opens the Custom Rules editor, whose Mods row at the bottom picks them (see the co-op Custom
  Rules entries below), and they can change until the match starts; they apply to every player
  (there are no client-only mods).
- A player in a room that uses mods gets a popup listing them: Download keeps a copy of each
  one they don't have in their mods folder (left disabled) and joins; Leave leaves. Mods on
  the reviewed list built into the client (mods/trusted.json: each exact version's manifest
  and art files) download without the question.

### Social screen as the game's (2026-12-09)

The Social screen is 58.2's PlaySocialScreen: title bar, **Play with friends** (Create
Game, Join Game; Quick Match removed 2026-12-17, it has no RustTD6 counterpart; plus a Rejoin Co-op card while the last match can be rejoined, ours) and
**Custom Content** (Browse + Play, Create + Modify), each in the game's own panel, sprites and cards.
Owner decisions (2026-12-09), intended differences: the **Team Events** section (header, Join a team /
Find a Team, No Team Events running), the **No Co-op Events running** line and the **Featured**
slideshow are removed, and the two panels left are placed by us: side by side, centred, the same
height, scaled up together by 1.15 to fill the screen (uniform, nothing stretched), instead of the
game's layout groups around the removed sections. Working: Create Game, Join Game, Rejoin, Browse +
Play (the Content Browser: the game's mod and challenge cards, community entries inside it) and
Create + Modify (the Creator Hub). **Present but inert** (no matchmaking service here): Quick Match,
and the accolade notifications button at the top. **Hidden as the game hides them here**: My Team
jewel button, Nexus button, Couch Co-op, the offline and Amazon Kids panels, the accolade panel,
the Create lock.

## 15. Extensible mod runtime (2026-10-29)

- Add optional embedded Rhai callbacks and persistent per-match state, native UI trees,
  native modal popups and validated game commands. Python remains a build tool only.
- Allow new/existing towers to choose shop position/category/visibility and manipulate
  native attack/weapon/ability arrays at load time. (In-game authoring came later: the Mod Editor,
  section 7.)
- Unmodified matches allocate no script engine. Event subscriptions and bounded execution
  keep ordinary simulation native. In co-op scripts run in the lockstep simulation on every
  player (no wall clock); widget buttons are co-op inputs, never unsynchronized callbacks.
- Fourth paths, arbitrary renderer/physics behaviors and per-entity script access remain
  future work. Do not advertise unlimited capability until those interfaces exist.

## 16. Enter confirms sandbox Set Cash / Set Health (2026-10-29)

- In the sandbox Set Cash / Set Health popup, pressing Enter (or keypad Enter) does the same
  as OK. The original's popup only confirms through the OK button.

## 16. Entity and interception API (2026-10-29)

- Provide paged entity queries, stable ID/layer-aware edits and queued native bloon damage.
- before_damage/fire/place/sell/upgrade may replace supported values or cancel an action;
  interception returns decisions rather than arbitrary collision-time commands.
- Preserve native hot paths without subscribers, exclude recursive child damage from a
  second interception, and bypass vetoes during forced dependent-sale cleanup.
- (Planned then; scripts now also run in co-op's lockstep simulation, section 15.) Add shared
  per-tick operation limits and remove failed subscriptions from hot paths.

Mod runtime subscriptions: ordinary callbacks may return owner-scoped `listen` commands; interception decisions may `unsubscribe` their current hook after applying the final decision. State and UI survive manual unsubscribe; failure still removes owner UI.

### Mod terminal and co-op entry (2026-10-29)

The custom mod browser uses a clean Benjamin-inspired terminal palette, native BTD6
artwork and fonts. Each installed-mod row has an instant enable switch; selecting
its row separately opens details/settings. Host/guest permissions are unchanged.
The co-op entry sits at the lower right, opposite the shared lower-left hero selector,
with the same mod icon as the home screen. No per-frame file scanning or image decode.

### Mods screen refinement (2026-10-29)

- Header is Mods with the existing clipboard/pencil icon. Switch position/color is the
  sole normal enabled-state indicator; there are no ON/OFF captions or repeated statuses.
- Green utility/settings buttons match the dark panels. The regular footer is removed;
  validation errors retain a dedicated notification. Both content panes have more room.
- Optional local icon.png artwork beside mod.json is bounded to 512px and 1 MiB, confined
  to the mod folder, decoded lazily and cached, with native fallback for invalid images.
  Reload Mods refreshes artwork. Icons stay local; co-op sends only assets/ model files.
- (2026-12-01) Mod pages show the manifest's `author`, `icon` (any PNG in the folder), an
  `accent` colour for the title and headings, and a `gallery` of up to 8 screenshots at the
  top, clicked through with arrows and dots. Authors can label, describe and group their
  settings (`label`, `description`, `section`).
- (2026-12-01; the Online tab is gone since, the catalogue's mods now sit in RustTD6's own Mods
  list) The Mods screen's Online tab is the RustTD6 mod catalogue
  (github.com/blinkywink/rusttd6-mods): icons, authors, installed / update / not installed,
  galleries; Install / Update downloads a mod's zip checked against the catalogue's size and
  SHA-256, unpacks only its folder and validates it before swapping it in. Not in BTD6.
- A faint header signal moves along a thin rail using two existing native panel sprites;
  no full-screen shader pass, particle system, or per-frame asset I/O is introduced.
- (2026-11-30) Roomier layout: the panel is sized to the window (as large as fits below the
  back button, about 4100 x 2260 canvas units at 16:9 instead of the Jukebox's 3660 x 1904),
  with Open Mods Folder, the title and Reload Mods in one header row, a wider list (search box
  over four equal filter buttons; rows with the name over a two-line summary) and a wider
  details pane whose texts are sized to their content. Gallery arrows
  and dots are BTD6's carousel controls (the featured-events banner's NextArrowSmallYellow
  arrows and PagePip pips).

### Mods menu follows the original game (2026-10-29, supersedes terminal styling)

Use the game's native blue panels, inset fields, blue utility buttons, gold selected
rows and native toggle artwork. Keep the Mods title and clipboard icon, custom mod
icons, simple descriptions, and separate row selection/switches. Remove terminal
colors and effects. Co-op's Mods entry uses the same native blue button artwork.

Numeric mod settings accept direct keyboard entry: click the value, type, Enter to
save or click another control; Esc cancels. Ctrl+A and paste are supported. Existing
minus/plus buttons remain for quick adjustments. Author bounds and step alignment are
validated before persisting; invalid input keeps the previous value and shows an error.

### Mods visual consistency follow-up (2026-10-29)

The reference is the original Extras/Advanced settings UI, rather than a mix of
unrelated BTD6 sprites. Mod list items use rectangular blue panel cards, not oversized
pill-shaped action buttons. Selection uses a narrow highlight with brighter card tint.
Toggles use the original 250x85 track and 150x150 BlueBtnCircleSmall knob, with the
same +/-80 positions and green-on/brown-off track colors as advanced_toggle().
Numeric fields and pane backgrounds share the rounded blue inset panel family.
The title has an inline mod icon and no oversized separate backplate. Existing direct
entry, validation, custom artwork, scrolling and host/guest permissions are retained.

### Mods header and list summaries (2026-10-29)

Keep the title/icon and utility buttons aligned inside the main panel, with clearance
above the Installed/Details headings. Mod cards show a smaller, two-line preview of
manifest description beneath the title; long previews end at a word boundary with an
ellipsis, and the details pane retains the full description. Empty descriptions do not
leave a blank subtitle row. Preview strings are prepared on rebuild, not every frame.

### Mod settings control polish (2026-10-29)

Reset to Defaults is a compact secondary button beside the version in the selected
mod header. It discards an uncommitted invalid edit before restoring the defaults.
Numeric fields use a complete, thin blue frame and darker rounded fill, with a gold
focus frame. They are text fields rather than press-scaling buttons. Native square
blue +/- buttons replace compressed long-button sprites and align with field height.

### Mods selection, search and status filters (2026-10-29; the status filters are gone since, see section 7)

Use the native gold panel card for the currently inspected mod instead of a narrow
selection stripe. This selection is separate from the mod's enabled switch. Add a
search field with clear button above the mod list and icon-labelled All / Enabled /
Disabled filter buttons. Search matches names, IDs and descriptions without changing
activation or rescanning mod files on each keystroke. Search and status filters combine;
changing results resets list scroll and chooses a visible mod for the details pane.
Guest room browsing remains read-only, with the same local search/filter controls.


### Achievement list rendering / Mods selection (2026-10-29)

The achievement catalogue retains all 162 entries from the installed game. Its
viewport explicitly clips, and fixed-size cards opt into skipping offscreen
subtrees while preserving full scroll extent. This changes rendering work only;
achievement progress/reward behavior is unchanged. Mods selection uses a gold
outline over a blue card rather than a solid yellow card.


### Co-op room Mods placement and menu snapshots (2026-10-29)

Room Mods belongs to the main match-settings card header, alongside its title,
instead of floating near the lower corner. Room authority and mod selection are
unchanged. Menu backdrop averaging runs on the GPU before reading 1/64 as many
pixels back; blur, vignette and tint remain as before. Actual-context comparisons
matched the CPU reference within 1/255 per channel across four window shapes.
Visible opening sprites use bounded parallel decoding before the entrance begins.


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

### Setup test build: achievements removed (2026-10-29)
- Supersedes the earlier achievement pooling work: Achievements is removed from menus and future exports. Trophy Store occupies its original Achievements slot. Shared Trophy Store artwork remains.
- Existing generated achievement cleanup removed 125 unused files (about 4.1 MB); player saves are untouched.
- Setup reuses Unity bundle state for bounded groups of 16 model jobs. A two-model comparison took 4.42 s batched versus 7.58 s serial (42% less time), with all 18 output files identical. This is not a whole-install timing.
- Terminal progress follows completed work, shows a percentage/bar and adjusting estimated remaining time, and retains successful checkpoints on failure. The setup prompt directs users to the MelonLoader terminal and no longer claims a fixed 25 GB requirement.
- Installed a hash-verified preview DLL and local preview payload in Steam BTD6 Mods for a fresh-folder setup test. The preview bypasses the older GitHub payload. Full first-install time and the under-30-minute target still need the user test.

### Parallel setup workers (2026-10-29)
- Model batches now run concurrently: up to four subprocesses, limited by logical CPU count and currently available physical RAM. The policy reserves 6 GiB and budgets 4 GiB per worker; unknown/low memory falls back to one. RRBTD6_SETUP_WORKERS can lower the limit. NumPy nested thread pools are limited to avoid oversubscription.
- Bundle caches use OS-owned locks so workers cannot overwrite an incomplete shared decompression cache. Locks are released when a process exits, including termination. Conflicting model output destinations are rejected; progress aggregates actual completed models and remains monotonic. Export indexes remain unpublished after failure.
- Measured 12 fresh Dart models in four groups of three: parallel 10.44 s vs serial 17.61 s (40.7% less time), all 106 output files byte-identical. This compares model preparation only, not a whole-install duration. Proof: local_extracted/setup-parallel-proof-20261029-203344/result.json.
- Steam local preview tools ZIP updated and hash-verified. Existing installer DLL uses the new payload on the next setup attempt. An already-running extraction keeps its existing tools; no active install was modified.
- Tests: setup/progress/concurrency/cache locks 12 passed, extraction plan 15 passed, bootstrap 4 passed, packaging 2 passed. Includes real multiprocess lock contention and release after termination.

### Parallel maps and simpler setup prompt (2026-10-29)
- Setup prompt now says welcome, select a folder, allow time to extract/prepare assets, do not close BTD6, and follow the MelonLoader terminal. Removed the extra description, storage paragraph and test paragraph from that prompt.
- Map preparation now uses memory/CPU-limited parallel workers, preserving data-before-geometry order within each map and propagating failures. Nested NumPy thread pools are limited across exporters. Shared shader JSON is published via unique temporary files and atomic replacement so concurrent exports cannot leave a partially written shader.
- Four-map proof (Logs, Resort, Tinkerton, Tutorial): 6.59 s parallel vs 13.23 s serial (50.2% less elapsed time), all 34 output files identical. This is a map-stage sample, not a total-install benchmark. Proof: local_extracted/setup-map-proof-20261029-203857/result.json.
- Installer DLL rebuilt (zero errors) and replaced in Steam Mods after backing up the previous copy. Preview tools ZIP rebuilt with a private packaging index to avoid changing the other agent's staging area; installed DLL/payload hashes verified. No game process was running during replacement.
- Validation: setup tests 12 passed, extraction plan 17 passed (including parallel map ordering and failure), bootstrap 4 passed, packaging 2 passed. Full clean installation duration remains unmeasured.

### Reuse decoded setup assets (2026-10-29)
- Profiled four models: 6.54 s in type-tree decoding out of 12.69 s instrumented time. Animated export now indexes prefab paths/objects once per loaded environment. Scene actor resolution remains unchanged.
- Reuse exact PNG bytes with a 64 MiB LRU per process, still writing separate model files. Reuse decoded clips with a 32-entry LRU and private copies for per-model role/weight annotations. No change to pose samples, skinning math, quality or frame counts. These caches are setup-only.
- Twelve Dart models: 12.38 s versus 17.51 s (29.3% less time), all 105 files identical. Mixed Dart/Alchemist/Druid/Dartling: 16.76 s versus 20.47 s (18.1% less time), all 91 files identical. These are model-export samples, not whole-install timings.
- Proofs: local_extracted/setup-lookup-proof-20261029-212038/result.json and local_extracted/setup-mixed-proof-20261029-212107/result.json. Previous exporter sources were captured before edits.
- Tests: setup/cache 15 passed; extraction plan 17 passed; bootstrap 4 passed; packaging 2 passed. Steam preview tools updated, including required export_cache.py. Did not modify any active user extraction.

### Batch tower artwork preparation (2026-10-29)
- export_textures.py supports ordered JSON jobs in one interpreter, retaining at most two loaded bundle/container pairs. Existing single-output CLI remains supported. Upgrade-art stage now uses one job manifest; the later tower/hero asset pass also batches its artwork. Base/tier/paragon/projectile selection is unchanged.
- Preserve output order for shared icon filenames, numeric upgrade prefixes, ASCII-folded upgrade filenames and canonical tower portrait suffixes. Existing legacy-output cleanup remains; missing fresh output directories are supported. Temporary manifests are removed on failure.
- Eight jobs across Dart, Desperado, Druid and Engineer (64 files): 10.39 s batched versus 69.97 s separate processes (85.1% less elapsed time), every output file hash identical. Proof: local_extracted/setup-art-proof-20261029-214034/result.json. This is an artwork-stage sample, not a whole-install timing.
- Tests: setup/cache/artwork 17 passed, extraction-plan 18 passed, bootstrap 4 passed, packaging 2 passed. Include bounded bundle reuse/eviction, shared-name overwrite order, numeric/Unicode/portrait naming, fresh extended-export directories and failed-manifest cleanup.
- Updated and hash-verified Steam preview tools.zip. No DLL or gameplay changes needed; next setup attempt uses this payload. Full install time remains to be measured.

### Precompute invariant animation-export data (2026-10-29)
- Precompute unchanged local transform matrices once per model and homogeneous position/normal arrays once per renderer. Reuse them while baking frames; animated transform attributes, Euler/quaternion precedence, procedural rotations, world transform order and skinning arithmetic are unchanged.
- Mixed 12-model proof: 14.92 s versus 16.58 s with the immediately previous exporter (10.0% less elapsed time), all 91 output files identical. Both use the same current prefab/clip/PNG cache helpers. Proof: local_extracted/setup-pose-proof-20261029-214738/result.json.
- Added independent byte-exact math comparisons against the pre-optimization reference for static/partially animated transforms, quaternion/Euler poses, procedural rotating bones, mirrored scales, and static/weighted mesh vertex outputs. Both tests pass; added to release CI after NumPy installation.
- Other checks: setup/artwork 17 passed, extraction-plan 18 passed, bootstrap 4 passed, packaging 2 passed. Updated and hash-verified Steam preview tools. Runtime renderer/simulation are untouched. Full-install timing remains unmeasured.

### Indexed animation sampling during extraction (2026-10-29)
- Clip.values now uses binary lookup for monotonic streamed key timestamps instead of rescanning/evaluating every earlier key per sample. Duplicate timestamps retain last-key selection. Nonmonotonic or NaN-key data use the original scan; NaN sample handling remains consistent.
- Precompute binding offsets once per decoded clip. Replace NumPy scalar clamp calls in dense sampling with equivalent scalar bounds; vector interpolation and polynomial evaluation order remain unchanged. Shared clip sampling also benefits particle animation export.
- Mixed 12-model proof: 12.61 s new vs 14.86 s immediately previous sampler (15.1% less elapsed time), all 91 output files identical. Proof: local_extracted/setup-sampling-proof-20261029-215432/result.json. These are component timings, not a full-install speed claim.
- Asset-free reference tests compare sampled value and pose bytes across empty/single/long/duplicate/unsorted/NaN keys, dense and constant data, bounds/infinite times, and duplicate/non-transform bindings. Two tests pass; included in release CI. Existing checks also pass: setup 17, extraction-plan 18, bootstrap 4, packaging 2, matrix/vertex precompute 2.
- Updated and hash-verified Steam preview tools. No simulation or runtime renderer changes. Existing active extraction processes retain their own tooling.

### Measured worker memory budget (2026-10-29)
- A representative 32-model generated-bundle batch (Dart, Super, Wizard, Dartling, including upper tiers) peaked at 1115 MiB working set / 1137 MiB commit. Proof: local_extracted/setup-memory-proof-20261029-220026/result.json.
- Generated-only jobs may now use up to eight workers with 2 GiB budget each, still reserving 6 GiB available memory and respecting CPU limits. Original/unknown/mixed bundles and maps retain the conservative 4 GiB / four-worker cap. Lower user-specified limits remain honored.
- On this machine the measured policy selected four instead of two workers: 64 models took 17.65 s vs 31.79 s (44.5% less elapsed time), all 497 files identical. Proof: local_extracted/setup-workers-proof-20261029-220253/result.json. Not a whole-install timing.
- Steam preview updated and verified. Setup tests 17, extraction-plan tests 18 and packaging tests 2 passed. Full fresh extraction measurement started separately with no existing prepared assets (Python dependencies already installed).

## Our own startup branding (2026-10-31)

- The Ninja Kiwi splash (its logo and the NZ On Air "Game Sector" logo) is replaced by our own
  screen: the white RustTD6 wordmark (assets/brand/rusttd6-wordmark-640.png) on the website's
  blue (#2f80f5), and under it "Unofficial client." and "BTD6 and all
  of its assets are owned by Ninja Kiwi. Ninja Kiwi does not endorse this project." It fades in,
  shows for 3 seconds and fades out.
- The title screen draws the same wordmark on a rounded panel of the same blue where the BTD6 logo
  was (it moves and fades as the logo did); the Arcade+ / Kids+ marks are not drawn.
- The window, taskbar and EXE icon (BTD6.exe and the launcher) is ours: a white gear with a
  balloon cut out of it on a rounded blue square (section 8, tools/assets/make_icon.py).

## Jukebox: your own music (2026-10-31)

- The jukebox screen has a **My Music** button (the Add All button's look, on the Songs title
  line). It opens the `Custom Music` folder beside the data folder, making it if needed.
- MP3, WAV, FLAC and Ogg files put there join the Songs list (named after the file, after the
  game's tracks, always available) and can be added to the playlist like any track. The list
  picks up new or removed files every 2 seconds while the screen is open.

## Profile stats: Overall Stats only (2026-10-31)

- The stats dropdown's Main Game, Rogue and Frontier categories are gone (their modes aren't in
  this game). Overall Stats is the only list, so the dropdown shows no arrow and doesn't open.

## Home island: no Race / Contested Territory / Odyssey props (2026-10-31)

- The home island's seasonal props for removed modes are gone and not extracted: the Race flag and
  tyres, the Contested Territory banner, and the Odyssey fire pit, sword and helmet (also the boss
  event and Party Time props). The Halloween, Christmas, Easter and Fireworks props show with
  Settings > Map Decorations (below).

## First-run welcome popup (2026-10-31, pages 2026-11-30)

- The first time the game is opened (also once for players from before the pages), the home
  screen shows a popup (the game's CommonPopup, widened to 2700) with a carousel of three cards:
  BTD6's carousel arrows either side (the featured-events banner's) and its page pips under the
  card (clickable; Left / Right keys too), a Next / Let's Go! button below. **Welcome to RustTD6!** asks the name in a text field (LinkAccountUI's input box) prefilled with the profile name, 1 to 24
  characters, needed to go on; **What is RustTD6?** (faster and more customizable; the tutorial
  monkey), and **What's different** (2026-12-18: every tower, upgrade, hero and all Monkey
  Knowledge is unlocked, Knowledge items switched off on the Knowledge screen; everything that
  costs Monkey Money is free; in-game purchases and competitive modes removed, bosses stay; the
  BTD6 save is never touched). **Let's Go!** on it saves the name to the profile. It can't be
  closed early: Escape does nothing, only Let's Go! on the last card finishes it. (The earlier
  fourth card, **Choose how you play** with the RustTD6 Utility switches, is gone with that mod.)
  settings.json `welcome_v2_seen` remembers it was finished.

## Owned upgrade description: hold, then release (2026-11-01)

- In the upgrade menu, holding the mouse on an upgrade the tower already has shows its name and
  description in that path's info popup after 0.2 s; releasing the mouse hides it. Those icons have
  no press animation. (The game shows it after hovering 0.2 s and hides it when the pointer leaves.)

## Co-op rejoining (2026-11-28)

- As the game, a co-op player whose connection drops or whose game closes can rejoin the running
  match; the home screen asks "Connection lost. Rejoin your co-op game?". Unlike the game, answering
  No doesn't lose it: the Co-op screen shows a Rejoin Co-op card while that match can be rejoined.
- The reconnecting, rejoining and "has rejoined the game" messages show in the in-game helper message
  rather than the game's popups.
- When the player who created the match leaves or crashes, the match goes on as in the game, but
  with a few seconds' pause while another player takes over hosting it (the game's matches run on
  NK's servers instead).
- Room codes are 8 characters (the game's are 6) from our own room code service.
  The lobby's button copies a rusttd6.com/join link that opens the game into the room (its embed: "Join my game on RustTD6!"). Opened
  while playing, the game pauses and asks whether to join (a co-op match left that way can be
  rejoined later).
- A co-op lobby player's info opens their profile screen, as in the game. It shows the public
  profile they share with the room (name, artwork, rank, medals, top towers and heroes, Named
  Monkeys and the stats they chose to share). The profile has no Follow, Add Friend or Team
  buttons, because RustTD6 has no NK accounts.

## Named Monkeys (2026-11-28)

- Everyone has Named Monkeys (every Trophy Store item is owned). As in the game: the first monkey
  of each base tower type placed (while its owner has no other of that type) is the named one; its
  upgrade panel shows its name (in place of the tower's) with a pencil, which opens the Edit Monkey
  Name popup (20 characters); names are only changed in game. Its name and stats show on the
  profile, on the right. Heroes keep their own name. In co-op each player's named monkeys show their
  owner's names.
- No profanity filter (the game rejects some names with "Please choose a more appropriate Monkey
  name"); Enter also confirms the popup.
- The Mod Editor's rename popup (the frame's pencil, the game's SetNamePopup) also confirms on
  Enter, and has no profanity filter (the game checks PlayerContentManager.CanWriteCustomNames).
- The stats recorded so far are times placed, bloons popped (co-op pops in co-op), cash
  generated, times upgraded, games won and highest round; the per-bloon-type pops, abilities
  used, times sacrificed and boss damage stay 0 until the towers count them.

## Monkey Money, and everything owned (2026-11-28)

- Winning a map gives the game's **Monkey Money** for it: 75 Easy, 125 Medium, 200 Hard, 300
  Impoppable / CHIMPS, times the map tier + 1 (beginner to expert), a fifth on replays. The victory
  screen shows it in its rewards and the difficulty screen shows each difficulty's. There are no
  trophies; trophies from before became Monkey Money (7.5 each) once.
- The balance at the top of the menus is Monkey Money, which builds up; the profile's "Lifetime
  Monkey Money" stat (in Lifetime Trophies' row) is everything ever won. The main menu shows it too,
  as the game's MainMenuUI does.
- Every player starts with 5,000 Monkey Money (a profile made before this gets it once). It isn't
  counted in Lifetime Monkey Money.
- (2026-12-18, replaces the bundled RustTD6 Utility mod and its switches, which are removed with
  infinite cash, infinite lives and unlimited Knowledge points; an older settings file's Utility
  keys and enabled entry, and an older save's, are dropped as they load; mods' own cheats through
  the mod API are unchanged.) **Monkey Knowledge:** every player has all of it, always. The
  Knowledge screen shows every item learned, with no Assign button or price, and the points counter
  shows 0. Each item can be switched off one at a time (the Knowledge panel's tick; it shows struck
  through and isn't played with) and back on; that tick is the only control. Knowledge applies in
  single-player games (not CHIMPS), as in the game; the co-op lobby's Knowledge row is unchanged.
- **Monkey Money is never spent.** It is earned as above (the balance and Lifetime Monkey Money
  grow), but everything priced in it is free: the Powers screen shows the game's "Free" text where
  the price was (the game's Free, as its Defeat screen shows a free Continue), and buying a Power
  costs nothing and adds one to the inventory (Powers are not infinite: using one takes it, as in
  the game); every Continue is free. Bought Powers are used from the in-game Powers menu. Towers and
  upgrades are all unlocked.
- The co-op lobby's settings panel has four evenly spaced rows (Difficulty, Game Mode, Powers,
  Knowledge) instead of the game's two; the panel is taller, with the lobby code and Rewards in a
  strip under the rows and the player slots moved down to match.
- A co-op host picks the room's Powers (lobby, under Game Mode): All Powers, No Powers, or
  Farmer & Tech Bot only (Banana Farmer, Banana Farmer Pro, Tech Bot, Tech Bot Prime). CHIMPS has
  no Powers row: none, as in the game. A co-op match is apart from the profiles: the Powers it
  allows are infinite and none is taken from anyone's own.
- A co-op match is Standard (the difficulty and mode) unless the host sets Custom Rules. The
  lobby's Mods button (the boss button's place) opens the game's own Challenge Editor for the host
  (every other player sees it view only); it has no game type list (the banner under the map's
  name isn't a dropdown, as in the game with one game type). Rules left at the editor's defaults
  are Standard; anything else makes the match Custom: start cash, lives, max lives, start and end
  round, least cash / least tiers, the seven sliders, the modifiers, the towers available with
  their counts and path limits, max towers (the map, difficulty and mode stay the lobby's). They
  apply as the game applies a challenge (game/challenge.rs). The banner says what the match is:
  Standard or Custom Rules, with "+ N Mods" when it has mods. The editor (titled Custom Rules) has
  no map select, name, Random or Undo; its rules are centred in the map select's place, Play is
  Done (beside Reset, which also removes the mods), empty fields read Default, the lobby's
  difficulty and mode are shown without dropdown arrows, the Monkeys Available strip shows the
  towers allowed, it scrolls with the mouse wheel, and the lobby's Back / Change Hero buttons are
  hidden while it is open. The editor's Restrict button (or shift-clicking an included tower)
  opens the path limits, with the available towers (no heroes) listed on the left and each tier's
  circle labelled Tier 1 to 5 (the upgrades' own icons and names aren't shown).
- The editor's own Add Mods row (58.0's, above the modifiers; before 58.0 the modifiers' row
  again under them, "Mods Included: ...") picks the match's mods, in place of picking them on the
  Mods page. Its strip shows each mod added as the game's mod cell (the mod's icon over its name,
  the cell's remove button; not the game's creation thumbnail and author bar). Add / Edit open the
  modifiers screen again with the host's mods (the Mods page's list: RustTD6 mods and BTD6 Mod
  Editor imports, each with its icon; the imports RustTD6 can't convert yet greyed out, saying
  why) in its Excluded / Included grids, a click moving one across, Remove All emptying Included,
  and the info panel naming the mod under the pointer with its description. Mods start off; a
  guest sees only the room's. On Done the mods are checked as a room takes them (a mod that can't
  be shared says why and the room keeps its mods) and every player gets them as before. A mod's
  own game mode is Standard's: Custom Rules hide them (setting rules goes back to the plain mode).
  Room mods apply on top of the Custom rules. When a mod added to the match makes round sets
  (a BTD6 Mod Editor import like HGV), a "Rounds: ..." button appears beside the special
  condition and cycles the mode's own rounds and each such set; the real editor has no round
  set screen we've read, so this button is ours.
- A co-op host picks the room's Monkey Knowledge (lobby, under Powers): All Knowledge (every item,
  for every player) or No Knowledge, in any mode; picking CHIMPS sets No Knowledge. (The game
  plays each player's own learned items.)
- Insta Monkeys are earned and collected as in the game's map games (every 100th round completed,
  one random Insta Monkey by the map's difficulty, with its Insta-Monkey! screen; single player
  and co-op, into the local profile) and browsed in the Powers page's Insta Monkeys tab with the
  game's completion borders, but they can never be placed or used: there is no in-game Insta
  menu and no buy button. The gift's random draw is not the game's UnityEngine.Random sequence.
  In co-op the screen waits for the home screen (a co-op match can't pause).
- No Monkey Money, Powers or Trophy Store item is bought with real money: their buttons never open
  the support popup (only the real-money shop's packs did).
- Every Trophy Store item is owned, all always shown: nothing is hidden, nothing says Limited Time,
  there are no prices or trophy count, and quest / Nexus items are owned too. Items start off and
  can be enabled and favourited; enabling one turns off the others of its kind, as the game does. So far MOAB-class bloon skins (the bloons drawn), the
  all-bloons pop effects (each pop's effect and, for the items that have them, its sounds), bloon decals (hats, beards... drawn on the bloons
  like the glue and ice overlays) the Monkey Village flags (beside each Village, placed by its
  tiers as the game places them) and the placement / upgrade effects (all monkeys' Bats, Ghosts...,
  each hero's own for its default look) and the towers' projectile skins (Snowballs, Pumpkins,
  Candy Canes... the projectiles drawn, and their explosions) and pets (each walks around its
  tower as the game's Wander does, with their place and idle sounds) and Power skins (the placed traps,
  mine and crate, the Road Spikes piles, the Power towers' looks and portraits, the Powers' icons and effects) the towers' item sounds (Snowflakes' placing and upgrade sounds...) and co-op emotes (the 42 shown on
  the screen: the co-op panel's emote button lists the enabled ones, a click shows it at your spot for
  everyone; the full-screen ones (Disco Ball, Rainbow, Confetti...) play their effect over the map's middle for their duration. Yeehaw shares Happy Holidays' id in the game's data, where it plays Happy Holidays, so here it isn't listed separately) and heroes' Place & Upgrade items (their effects and sounds, the hero appearing only once the effect's reveal delay has passed, and their own placement and upgrade animations: Pat's Super Jump, Striker's Paradrop, Quincy's Spec Ops, Ezili's Glyph) change the game; the Pinata BAD's pop and the other items don't change anything in game yet. Items for a skin our heroes can't
  wear (Cyber Quincy, Biker Bones...) never apply. Where two enabled skins cover
  the same bloon (an all-MOABs skin and a BAD skin), the game uses the one enabled last; here the
  one whose item id sorts last wins.
- Monkey Teams isn't in this game: the victory screen never shows its card.
- Golden bloons aren't in this game: none spawn, and the victory screen never shows the golden bloon.

## Co-op lobby player info (2026-10-31)

- Each player in the co-op lobby shows their hero, rank and banner (sent between clients; the
  protocol version is now 31, coop/src/lib.rs). Their info button opens the game's profile screen
  with the public profile they send (name, artwork, rank, medals, top towers and heroes, Named
  Monkeys and only the stats they chose to share; renderer/src/account_preview.rs).
- Trophy Store avatars and banners are owned like every Trophy Store item, so the picker never
  shows a price.

## Memory failsafe (2026-11-01)

- In the sandbox, the bloons are cleared with a message when the game holds too much memory, when it's large
  and the PC is nearly out, or after 3 frames in a row of over a second. Sending 10,000 ZOMGs froze Windows and left
  the display at 60 Hz with broken scaling until a restart.
- In every mode, the process has a hard memory limit of half the PC's total commit (6 to 16 GB). Past it the
  game crashes, instead of taking the PC down.

## Crosspath modding and Ultimate Crosspathing (2026-12-11)

- Mods can change the upgrade rule (`upgrade_rules`: how many paths, how many past a tier, an
  upgrade cap, with separate limits for Powers Pro towers and named towers) and generate the
  upgrade states the game lacks (`generate_tiers`), and can offer their own number settings for
  their content to use. With no mod enabled the 5-2-0 rule and the game data are unchanged.
- `mods/ultimate-crosspathing` is RustTD6's version of doombubbles' Ultimate Crosspathing for
  BTD6: up to 5-5-5 with a Max Tiers setting (7 to 15, default 15), Powers Pro towers capped at 9
  upgrades and the Beast Handler kept to two paths. It ships in the repo but isn't installed by
  default. A generated state inherits its left parent's model, and upgrade prices
  and paragons are as in the base game. The BTD6 mod's path-priority table and merge rules are
  copied as data; the original builds new states by deep-merging the game's own models, which
  this follows on RustTD6's tower data.
- 2026-12-12: the merger implements the BTD6 mod's main DeepMerging rules (same-part matching,
  more-shots emissions, shallow projectile merges, bloon property AND, flags either parent turns
  on, attack ranges), and its post-merge fixes ship as mod data (`fixes`): Spike Storm throws the
  tower's own projectile (a 5-5-5 Spike Factory's Super Mines), Supply Drop and Bomb Blitz fire
  once, Crow's Nest camo, Advanced Intel shared range, Banana Salvage auto-collect, Sun Temple
  facing, Plasma Accelerator beam size and one line attack, and the Ice Monkey's slow zone at
  range + 5.
- 2026-12-12 (later): fixes now run once every state is made, as the BTD6 mod runs them when its
  towers load, and new states look like the vanilla state their left parents come from (the
  mod's merge copies the left parent). More of the mod's fixes ship as data: seeking projectiles
  lose a merged path, MOAB Glue's MOAB filters and glue lengths, Marketplace and Monkey Bank cash
  paid at once, MOAB Mauler cluster damage, Destroyer cannon rates, Aircraft Carrier facing,
  Mermonkey's trance picker, Bloonscrapper top path shredding and its scrap mode (held bloons when
  another path is 3+, the mod's default), Super Monkey Beacon lengths and strike delays, Monkey
  Boost Pro cooldown and lengths, and Tech Bot Prime's NEUR0.MAP and Drone Ambush. Banana Salvage
  auto-collect now sits on the bottom path's tier 2.
- Windows data audit against [upstream ff0f451](https://github.com/doombubbles/ultimate-crosspathing/tree/ff0f451).
  A qualified state name used to stop the merge at its root. Parent states now merge even
  when their names differ. Nested list items still use their own identities. The priority
  table agrees with Towers.cs. Generation includes the separate Powers Pro tables.
  On this extract the mod generates 4,104 regular states and 270 power states.
- Ring of Fire keeps a linked projectile's emission and converts extra shots to damage.
  Mod Helper counts weapon slots across all attacks. Destroyer divides intervals
  4 and 5 (zero-based) by five after merging. These are cannons on 3-3-0 but can
  be other weapons on carriers. The upstream rule still targets those positions.
  Carrier weapons use display facing with the extracted aim offsets. The plane spawner and its
  three-plane filter already agree on BuccaneerPlane at both carrier tiers.
- MOAB Glue clears the extracted tag exclusions and synchronizes slow and attached effect
  durations. The export drops modifier names, so unnamed modifiers are identified by tag,
  reset flag and effect ID. The 5-0-3 Boomerang has straight travel and retargeting without
  a follow path. Storm Tremors and Reverberation are top upgrades 2 and 3 (zero-based
  PowerProUpgradeModel tiers 1 and 2).
- Bloonscrapper alternate attacks use the bottom path's weapon, replay the other vanilla
  crosspaths, then apply later matching weapon and filter changes. A missing alternate
  uses the next available firing template. Holding mode preloads scrap projectiles and
  gives the cash ability a zero-recovery loan like Monkey-Nomics. The extracted cash
  multiplier is 1. Generated auto banks collect on reaching capacity during production
  and deposits. Existing vanilla states retain their ordinary collection timing.
- The offline comparison in `tools/rec/compare_uc.py` reads the upstream loader field
  order and binary tables. The mod now distinguishes attacks with different displays,
  preserves the left projectile prefab and remaps attachments after attack list changes.
  Weapon intervals compound on equal changes. Range calculations round to single
  precision, and the minimum attack range is applied after all descendants are built.
  Beacon 2-1-2, 2-1-3, 3-1-2 and 3-1-3 use the upstream table's 120-second cooldown
  as an explicit data correction.
- **Remaining differences and limits.** RustTD6 flattens effects and flags, losing some
  Unity behavior names, types and ordering (including Create...On models). Matching
  display references does not verify animation timing, attachment transforms, target
  providers, display text or exact carrier angles. The upstream cannon fix itself
  leaves carrier attack angles as a TODO. There is no Elite Sniper target supplier
  to remove. Scrap Mode now selects holding (0) or collection (1). See
  `docs/dev/TO_TEST.md` for the scope of the model comparison and in-game checks.

## Size sliders (2026-12-16)

- Settings > Extras holds the game's own size switches as BTD6 shows them (Big Bloons x2, Small
  Bloons x0.5, Big Monkeys x2, Small Monkeys x0.5, Small Bosses x0.4), all unlocked.
- Ours: Advanced Options > Visuals has three sliders (0.25x to 3.00x, default 1x), one for each
  scale the game keeps apart: **Bloon Size** (`GameModel.globalBloonScale`: every bloon but
  bosses, MOAB-class included), **Boss Size** (`globalBossBloonScale`: `isBoss` or Miniboss-tagged
  bloons) and **Monkey Size** (`globalTowerScale`: towers and heroes, also the one being placed).
  Switching an Extras toggle puts its slider at the game's value for the toggles that are on.
- Display only: nothing in the simulation reads them. They are saved per player (settings.json
  "advanced") and never sent in co-op; in BTD6 each player's own profile sets them too.
  Docs: docs/dev/research/size-modes.md.

## Language (2026-12-16)

- Our own texts (Advanced options, mod version lines) are machine translations, English where a
  language has none. Docs: docs/dev/research/languages.md.

## Custom Match, single player (2026-12-17)

- Not in BTD6: the map select screen has a Custom Match button (bottom right, a brown-rimmed map
  icon; Advanced > Main Menu > Custom Match Button hides it, on by default). It opens the co-op
  Custom rules editor (rules, sliders, towers, modifiers, mods; Map and Custom Map buttons choose
  the map) for a solo match in Medium Standard, then plays it as a community challenge plays
  (no map medals or Monkey Money). In the editor the mods row sits first, above the rules'
  sliders, as one compact strip.
- Its mods are its own: the match plays with those mods or none, never the player's.
- One save slot for it (`saved-games/_custom_match.json`), apart from the per-map saves, written as
  each round ends: the rules, the map or custom map and the mods with the usual match data.
  Continue Custom on the map select screen brings the whole setup back with no mod choice. Starting
  a new Custom Match while one is saved asks "Overwrite save?". Docs: docs/dev/research/saved-games.md.
- Custom rules editor (co-op and solo) keeps the game's challenge editor layout: its map panel (picture, name, plus button; click opens the map picker) with our Custom Map button under it, our mods strip right under the rules, then the game's monkeys, sliders and modifiers. Presets and Save sit top left (ours): Presets opens a list (apply on click; the applied one is green with Save; Rename and Delete per row; Save current as new), saved in `custom_presets.json` in the profile folder, shared by solo and co-op (only the host edits). A preset's mods that aren't installed are offered for download from the mod catalogue; ones the catalogue lacks grey the row.
- Per-match mod settings (ours): a mod with RustTD6 settings gets a gear (the game's SettingsBtn) on its tile in the Custom rules editor's mods strip, opening its Mod Manager settings for that match only (Challenge::mod_settings, saved with the match and in presets; Use My Settings drops them). The player's own Mod Manager settings never change; in co-op only the host edits them. In a co-op Custom room, a player whose hero the rules leave out shows the no-hero icon (OdysseyNoHeroIcon) in the lobby and can't place that hero; their hero isn't switched.

## Map Decorations setting (2026-12-18)

- Settings > Visuals > Map Decorations: Auto (calendar, the default), Off, Halloween, Christmas,
  Easter, Fireworks / New Year, 4th of July or Bastille Day. BTD6 shows these only while NinjaKiwi
  runs that event (MapLoader.CheckAndLoadHolidaySkins with the server's active skin); here the
  player picks one, or Auto picks one by the computer's local date (advanced.rs calendar_event):
  Halloween 19 Oct - 2 Nov, Christmas 15 Dec - 5 Jan, Easter from 13 days before Easter Sunday to
  the day after, 4th of July 1 - 7 July, Bastille Day 8 - 15 July. The windows follow past events,
  not NinjaKiwi's schedule: Halloween 2025 ran 19 Oct - 2 Nov and Easter 2025 7 - 21 April
  (https://www.bloonswiki.com/Collection_Event_(BTD6)), the 2026 holiday event 23 Dec - 12 Jan
  (https://bloon.games/btd6-events/btd6-collection-event/), the Fireworks one "early-mid July".
  BTD6 has no New Year skin; the Fireworks, FourthOfJuly and BastilleDay skins look the same on
  maps and the home island except the event monkey. The first version's saved None becomes Auto.
- The chosen event's objects show the way the game's EnableEventObjects / DisableEventObjects /
  SwapEventObject / SwapEventTexture scripts set them on every map and on the home island
  (the night sky and backdrop for Fireworks, Halloween and Christmas island textures, event
  windmill, trees, fountain and pop-ups, snowfall and firework bursts). Not shown: the map event
  objects' particles (Monkey Meadow's confetti), a clicked windmill's speed-up (SpeedUpSlowDownRotation,
  base and event windmills alike) and the removed objects' event versions
  (daily chest, event monkeys, gift box), and Easter's nest that sits under the daily chest. The Christmas Boomerang (in the snowy pine left of the hut) stays out of sight until the tree is clicked (the game's scene shows its boomerang sticking out at rest; the owner's choice). Display only and per player: nothing goes over the
  network or into the simulation, so co-op players may each pick a different one.

## Controllers (2026-12-22)

- Our own controls, not BTD6's console layout; the button sheet and the reasons are in
  [dev/CONTROLLER.md](dev/CONTROLLER.md). Nothing is added to the screen. Pads in SDL's mapping list on Windows, macOS and
  Linux (gilrs), several at once, plugged in or out at any time; flight sticks and wheels are left alone. `RRBTD6_NO_GAMEPAD=1` turns it off.
- The controller moves the same cursor as the mouse and presses the same button, keys and hotkeys, so matches, co-op and saves
  can't tell the difference. Both can be used at once.
- Everywhere: left stick cursor (LT slows it), A press, B back (never quits or pauses), right stick scroll, Menu pause. In
  menus the left stick and the D-pad go from button to button: the cursor glides there, rests under the middle and the list scrolls
  along (LT held, or A held on something, moves it freely). A presses the button it's on or heading for. LB / RB
  turn pages, Y held is Shift (path limits in the challenge editor), and on the main menu B presses an open popup's own close button, since Escape there quits. Text fields ask Steam for its on-screen
  keyboard on a Steam Deck or in Big Picture; there's none of our own.
- In a match: RB / LB take the next / previous tower that can be bought in hand (the first press the last one again); the right
  stick jumps to the next tower that way and selects it; D-pad up / right / down put the cursor on the top / middle / bottom upgrade and left
  on targeting, where A buys or changes it and the cursor stays (B or the left stick: back to the map); RT puts the cursor on the next ready ability, where D-pad left / right go along the bar, and A uses it; X starts the round or changes speed; Y held for
  half a second sells; View opens Powers (sandbox: the bloon menu).
- With a controller, A on a shop tile takes the tower (a mouse drags it), A within 4 units of a spot that fits uses that spot,
  and in Lock & Drop one A both locks and confirms. What's taken or picked on the HUD (a tower, a Power, something to aim) brings the
  cursor back to where it was on the map. When the controller makes the cursor jump, the drawn hand follows in about 0.1 s. With something in hand the D-pad moves it one map unit a press; with nothing in hand and no tower selected it goes through the shop's tiles, which are marked and named as a click marks them. A chooses nothing for half a second when
  victory or defeat comes up. While something is aimed the right stick moves only the cursor from tower to tower. With a tower in hand it moves
  the cursor to the nearest spot beside the next tower where this one fits; A places.
- Settings > Advanced has a **Controller** section, made of that screen's own rows: Cursor Speed (a quarter to four times the
  normal speed), Swap Sticks, a dead zone for each stick (0 to 50%), Nintendo Buttons (A and B, X and Y change places), No Holding (one press sells,
  A holds a slider until it's pressed again), Button Layout (the sheet as Default, Left Hand, Right Hand) and a row for
  each button's job, Hero included, which starts without one. Click a row, then press the button: a taken button swaps, the
  same button again takes it off. A and B stay press and back (with Left Hand LB and LT are too), and menus don't change. Saved in settings.json "controller".
- Unplugging the last controller during a single-player match pauses it, unless the mouse or keyboard was used last. Nothing held
  at that moment is clicked.
- The cursor is a little slower over small buttons, and A within about a hundredth of the window's height of one presses it. While a
  controller is used the display doesn't go to sleep.
