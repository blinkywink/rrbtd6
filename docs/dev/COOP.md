# Co-op: status and verified rules

Private co-op is deterministic lockstep: the host orders every player's inputs into frames
(`coop/src/match_flow.rs` `Action`), every client applies them with `renderer/src/coop_game.rs`
`Replica::apply_action` (tower actions only on the player's own towers) and acknowledges a state
digest. Money goes through per-player wallets (`game/coop_cash.rs`): during an action
`coop_actor(slot)` makes `game.cash` that player's balance. Protocol version: `coop/src/lib.rs`
`VERSION` (34: a desynced guest is resynced, below; 24: lobby profiles carry Monkey Knowledge, 20: 13 Beast Handler pets, 14 emotes, 15 Named Monkey names, 16 reconnecting, 17 host takeover, 18 a host that lost everyone joins whoever took over, 19 lobby medals, 20 public profiles, host slot and Remove).

Clients on different platforms agree because the simulation's maths never calls the platform
libm for floats: `game.rs` `DetMath` (`dsin`, `dcos`, `datan2`, `dhypot`, `dasin`, `dpowf`) gives
Windows' C runtime bits everywhere (sinf / cosf / powf are copies of ucrtbase's, `game/crt_powf.rs`;
atan2 / asin / hypot go through f64 and round, where the libms agree). Iteration order never
depends on a `HashMap` (its order is random per map). Float `max` / `min` are `dmax` / `dmin`
(`game/det_minmax.rs`: Windows' rule for an equal zero's sign, which aarch64 gives the other way)
and a run-time `powi` is `dpowi` (Windows lowers it to powf). A new sim maths call uses `DetMath` /
`DetMinMax`.

## Synchronised

Place, upgrade, sell, target, point, abilities, start round, speed, auto start, freeplay, cash
pickup, donations / cash requests, the tower selection menu's settings (camo priority, submerge,
reverse, hand, second target, default point, stance, bank collect, Collect All), map obstacles,
heroes, Paragons, Sun Temple upgrades, Geraldo's items, Powers, mod widget buttons, Beast
Handler pets, Trophy Store emotes and Named Monkey names.

## Verified rules

- **Heroes.** `Simulation.StockStandardTowerInventory(inventory, playerHero)` (@0x180b500d0):
  each player's own tower inventory holds only their lobby hero, one of it. Two players may pick
  the same hero. Clone: `Replica::heroes` (from the lobby profiles), `Action::Place` checks it;
  `Game::place_at`'s one-hero-per-game rule is off in co-op. Each player's shop shows their own hero.
- **Paragons.**
  - `TowerManager.CanUpgradeTowerParagon(tower, inputId, ...)` (@0x180c26fb0): only the tower's
    owner can buy it, with their own cash (`Simulation.GetCash(inputId)`).
  - `Tower.CanUpgradeToParagon` (@0x180c0b7c0): the "a tier 5 on every path" requirement takes
    the highest tier per path over every tower with the same `towerModel.baseId`, whoever owns
    it, so teammates' tier 5s count; an existing Paragon of that base makes it false.
  - `ParagonTower.StartSacrifice` (@0x180d54a50): every tower of the base ID is sacrificed,
    whoever owns it.
  - `TowerManager.IsParagonLocked` (@0x180c2c8e0) is a challenge restriction on the owner's
    inventory: nothing to do (no challenges).
  - Clone: the confirmation popup sends `Action::Paragon{tower, extra}`.
- **Sun Temple.** `MonkeyTemple.StartSacrifice` (@0x180d43510): the towers in range come from
  `TowerManager.GetTowersInRange` with no owner check; each is destroyed for its own owner
  (`Simulation.DestroyTower(tower, tower.owner)`). The temple popup then sends `Action::Upgrade`.
- **Hero XP.** `Simulation.DistributeXpToHeroes` (@0x180b45920): without
  `GameModel.equalHeroXpDistribution` (no mode sets it) each Hero gets the round's XP divided by
  the number of Heroes in the game, so co-op heroes level slower with more heroes out.
- **Monkey Knowledge.** ON in co-op, every player's combined, for everyone (VERIFIED-DISASM,
  2026-11-29; the old note here said off). `PlayerInfoExtensions.CreatePlayerInfo` (@0x181473750)
  sends each player's `ProfileModel.acquiredKnowledge` as `PlayerInfo.requestedMods` (an empty list
  when `knowledgeDisabled`; the per-item `disabledKnowledge` isn't consulted there).
  `UI.<LoadGameEnumerator>d__7.MoveNext` (@0x18052c760): with `isCoop` it adds every player's
  `requestedMods` to the match's `activeMods` (each once), skipping the single-player path that adds
  the local profile's `ActiveKnowledge`; `InGame.ActiveKnowledge` is then `NoKnowledge` (that is
  only what the save / replay record). `GameModel.CreateModded(activeMods, ...)` builds the one
  GameModel every player's towers use, so one player's knowledge applies to all towers. E.g.
  Master Double Cross (`TierFiveCountModModel`, DartMonkey path 3 tier 5 maxCountAdditive) owned by
  anyone lets every player have two Crossbow Masters (the tier-5 limit is per player:
  `TowerManager.IsTowerPathTierLocked` asks the buyer's `TowerInventory`). Clone: each lobby
  profile carries the player's knowledge (`PlayerProfile::knowledge`, protocol 24); the match takes
  `match_knowledge` (every player's, once, sorted) and the loader waits for game_mk built from that
  set (main.rs `knowledge_json_wait`, build_mk.py) so every client starts from the same models; a
  client that can't build it starts on the base models and the initial-state check stops the match.
  No knowledge at all (co-op's merge included) when the selected mode is "Clicks" (CHIMPS), the
  game type is FeaturedMap (15), or a daily challenge turns it off (DailyChallengeModel.PreApplyDC's
  out flag): those three checks come before the co-op branch (VERIFIED-DISASM, the mode literal
  resolved by tools/il2cpp/literal.py 0x184f5eea8).
  How each kind acts in co-op (the shared GameModel holds everyone's; per-player state is keyed
  as the game keys it):
  - Tower / bloon / power model mutators (most items): on everyone's towers alike (one model).
  - Free towers (FreeTowerModModel: Bonus Monkey...) and first-buy discounts
    (SimTowerDiscountModModel): each player's own, with their own charges.
    `Simulation.StockStandardTowerInventory` (@0x180b500d0) stocks every player's inventory
    (AddFreeTowers, AddTowerDiscount). Clone: `coop_free` / `coop_discounts`, seeded for each
    player by `coop_init_cash`.
  - Tier-5 limits (Master Double Cross's TierFiveCountModModel: towerTierRestrictions, per
    inventory via SetTowerTierRestrictions): 1 + maxCountAdditive per player.
  - Empowered Heroes (HeroXpInjection.OnTowerCreated @0x180e71a90: it keeps the owners it raised a
    hero for): each player's first hero. Clone: `hero_injected` bitmask by the placing player.
  - ComeOnEverybody (CheckBuffs @0x180e6bee0 / GetDiscount @0x180e6c2d0 compare Tower.owner):
    the buff and the discount look at the owner's / buyer's own Primary towers only.
  - Match-wide: starting cash (every wallet starts from it), Mana Shield (the shared lives),
    PreGamePrep (its spikes once), CrossTheStreams (any two Dartlings: no owner check),
    HeroXPBonus (every hero placed counts), Healthy Bananas (farm lives into the shared lives).
  - ParagonOfPower isn't applied (P-POPOFF; it compares owners, to do with it).
  - Profile-side (Monkey Money earned, the Monkey Money knowledge): each player's own profile.
- **Cosmetics.** `CosmeticHelper.ApplyCoopPlayerCosmeticsToTowerModel` (@0x18105eff0): the local
  player's towers use their own Trophy Store items; another player's towers get that player's
  items applied. Here: each player's profile carries their enabled tower items
  (`PlayerProfile.trophies`, props and pets only, protocol 22) and each tower draws its owner's
  props and pets (`trophy_cosmetics::player_tower_cosmetics`). Tower effect swaps
  (TowerAssetChange) stay the local player's: they're baked into the game data.
- **Per-player limits and discounts.**
  - `LimitProjectile.IsCounted` (@0x180c7cbd0): with `globalForPlayer` (only Engineer x-x-5's
    XXXL Trap) every trap of the player counts, from any of their towers: one XXXL Trap per player
    (in single player too). Without it, only the tower's own.
  - `DiscountZoneModel.dontAffectOthersInCoop` (only Rosalia's discount on The Anti-Bloon):
    only the zone tower's owner gets it.
- **Owner's inventory and cash.** Monkey City's free Dart Monkeys go to its owner's
  TowerInventory (`MonkeyCity.OnRoundPassed`: `GetTowerInventory(owner)`; `Game::coop_free`,
  swapped in as that player acts). Round-end bounties (`CashPerTowerInRange.Activate`) pay the
  owner (`AddCash(.., owner)`). Corvus's mana and spells are per player in the game
  (`GetCorvusManager(owner)`); here there's one manager, which only matters with two Corvus.
- **A teammate's tower selected.** The tower menu shows its owner's player icon
  (TSMThemeDefault.TowerInfoChanged: `TSMCoopPlayerID/PlayerIcon{n}`), its upgrades show locked
  (TowerManager.CanUpgradeTower: owner only) and its buttons do nothing (Hud::coop_selected_owner).
  UNVERIFIED: whether the game greys the Sell button too.
- **Owner-only picks** (Tower.get_owner compared):
  - Done: Monkeyopolis takes and prices only its owner's farms (`Monkeyopolis.Process`,
    `MonkeyopolisUpgradeCost.GetUpgradeCost`); a Beast Handler's beast merges only into its owner's
    handlers (`BeastHandlerLeash.IsTowerValidForMerge`). `Game::same_player`.
  - For when they're made (not in RustTD6 yet): Adora's Blood Sacrifice only the owner's towers
    (`BloodSacrifice.IsBanned`); the Support Chinook's Redeploy and the Tech Bot's link likewise
    (`Redeploy.IsBanned`, `TechBotLink.IsBanned`, `DoorGunner.IsBanned`); Striker Jones's
    Artillery Command and Silas's level 13+ support only buff the owner's towers
    (`FilterInOwnedByModel`, the only 22 uses).
  - Not owner-only: Overclock (any tower), Banana Central (`BananaCentralBuff.TestTower`), Sun
    Temple and Paragon sacrifices.
- **Geraldo.** `GeraldoPurchaseManager.GetGeraldoTower(inputId)` and
  `Simulation.GetGeraldoShopInventory(index)`: each player has their own Geraldo and stock.
  Clone: `game/geraldo.rs` (`geraldo_of`, `geraldo_stock` per slot; the HUD shows the local
  player's via `coop_view`). `GeraldoItem.CheckLocation` (@0x180fa4030): "blocked while placed"
  counts only the buyer's own towers. Tower items may go on anyone's tower (no owner check in
  `JarOfPicklesBehavior.IsTowerValid` @0x180fa4da0, `GeraldoChangeTowerBehavior.IsPositionValid`
  @0x180fa30c0, `BottleHotSauceBehavior.CheckLocation` @0x180f92d00); their level is the buyer's
  Geraldo's (`Game::item_buyers`).
  Item towers don't use co-op areas: `PetRabbitBehavior.CheckLocation` (@0x180fa5330) uses
  `Map.CanPlace`, which takes no player, plus "within the buyer's Geraldo's range" (also in
  single player).
- **Powers.** `Action::Power{id, at}`; the power's behaviours come from game/powers.json on every
  client; the user's own profile pays once the match used it (`Replica::powers_used`). As in single
  player it acts at the start of the next step (`Game::queue_power`, P-POWERQUEUE), as the player who
  used it: a Cash Drop crate pays them (`Game::power_owner`) and a Power tower is theirs (the wallet's
  owners, picked up by `Replica::step`).
- **Modes and divisions.** Every Standard-match mode works. The divisions' areas are the same
  for every map (`tools/assets/export_coop_areas.py` -> game/coop_areas.json, from
  `Game.coopLayouts`; `game/coop_areas.rs`):
  - `Map.SetNumberPlayers` (@0x180f5f510): two-player layout for 1-2 players, four-player for 3-4.
  - `Simulation.DistributePlacementAreaInventory` (@0x180b45400): area i is player i+1's when
    they are in the match, else open to anyone; Free For All opens every area.
  - `Map.CheckCoopPlacement` (@0x180f52930): a tower must stand in one of the player's areas
    (towers with `ignoreCoopAreas`: only AmbushBot, SheRa, Skeletor and some sub towers).
- **A player leaving.** The match goes on: the host sends `Action::Leave` in their sequence and
  stops waiting for their acknowledgements (`Flow::drop_player`). `Simulation.RemovePlayer`
  (@0x180b4c1e0): their cash is split evenly over the players left, their debt goes.
  `RedistributeTowers` (@0x180b4a5a0): their towers, most `worth` first (OrderByDescending),
  are dealt snake-fashion to the remaining players in input order; sub towers and projectiles
  follow; `destroyTowerOnRedistribution` towers (only RareQuincyActionFigure) are destroyed.
  `RedistributePlayerInventory`: whoever gets their Geraldo combines his stock
  (`GeraldoShopInventory.CombineStock`, capped at each item's max). `RedistributePlacementAreaInventory`:
  their areas open to everyone. The host leaving ends the room; nobody can rejoin a running
  match (no state transfer).

## Mods in co-op

The host picks the room's mods in the lobby (its Mods button: `mod_browser` pick mode, then
`coop_session.select_mods`, until the match starts; a room starts with none); joiners get `coop_mods_popup` (Download keeps a disabled copy in a
folder marked `ROOM`, Leave leaves; a joiner can't ready up until every file is there). A set
whose every mod is on mods/trusted.json (ModPackage::trust_key: manifest and art hashes) is
downloaded without asking.

- Data and event scripts travel in the manifest. Scripts run in the lockstep simulation (rhai
  built with `no_time`); widget buttons are `Action::ModEvent`.
- Model art: the host lists each mod's `assets/<asset>/<file>` by hash (`ModPackage.assets`,
  128 files / 32 MiB per room); joiners fetch it in 40 KiB chunks (`Wire::AssetRequest` /
  `AssetChunk`, paced under the host's 64-messages-a-second limit) and check the hash. A mod
  with art must be in a folder named after its ID.

## Desyncs: detection and resync

Every client acknowledges every frame with its state digest (`Replica::digest`: `Game::coop_digest`
plus the replica's own state). The host compares each guest's against its own
(`match_flow.rs` `check_digests`) and records the first frame that differed (`Desync{slot,frame}`).
Then, while the guest has resyncs left (`MAX_RESYNCS`, 2 a match), the host resyncs it rather than
taking it out: its acknowledgements in flight are forgotten, it counts as away (frames don't wait
for it; the others see it away), and it gets `Wire::Resync{frame}`. The guest's connection hands
the game every frame so far (`Event::Resync{frame,history}`); the game rebuilds as the match
began (`Replica::resync`, from `Replica::start`), replays them as a backlog (the rejoin catch-up)
and acknowledges each; the first frame still awaited that it acknowledges brings it back, its
digest checked again. A desync that comes back after the resyncs are used up takes the guest out
with the frame named ("went out of sync with the match at frame N"). There is no in-memory state
snapshot sent from the host: the simulation has no full-state serializer (a save leaves out
cooldowns and more, see the determinism guard), so the rebuild replays the match's own frames.
Tests: `match_flow` (detection, budget, forgotten acknowledgements), `transport` (real loopback
connections: a guest resynced and playing on, one taken out after its resyncs, a desync while
another guest's connection drops and comes back), `coop_game`
`a_desynced_client_rebuilds_from_the_match_frames_and_agrees_again` (two clients on stand-in data,
no game data).

## Dropping out and rejoining

As the game (NetworkedUnityToSimulation.OnOtherPlayerLeft / OnOtherPlayerRejoined): a guest whose
connection drops, or whose game closes, is AWOL, not removed. The match goes on without waiting for
them (`Flow::set_away`: their acknowledgements aren't awaited) and their towers and cash stay theirs.
Only leaving on purpose (`Bye`) removes them (RemovePeerPermanently: their towers and cash go to the
others).

- Rejoining: each guest gets a secret 128-bit rejoin key in `Welcome` (compared in constant time);
  `Rejoin` carries it with the first frame it lacks and its recent acknowledgements. The host keeps
  every frame of the match and sends `Resume` (the last input it has from them), then, for a player
  back after closing the game, the match start (`Prepare`, `Running`), then the frames in batches of
  `REJOIN_BATCH`; live frames reach them once they have all of them. Their first acknowledgement of a
  frame still awaited (or of the latest) brings them back (FinishRejoining). A rejoin key also
  replaces a connection the host hasn't seen drop yet.
- A dropped connection rejoins by itself (ConnectionSettings.reconnect: 20 attempts, a second apart):
  CoopReconnectMessage meanwhile, and inputs sent meanwhile arrive.
- After closing the game: the rejoin ticket (invite, slot, key) is saved in the data folder
  (`coop-rejoin.json`) once the match runs, and forgotten when it ends, the player leaves on purpose,
  or the host says the slot is gone (YouWereRemoved). Home and Social check the saved seat with
  the host and possible successors in the background. Only an affirmative reply enables the
  once-per-run Home prompt and separate button below the Social cards. An unanswered check hides
  both and keeps the ticket for a retry. The displayed offer expires after 16 seconds without
  confirmation. A host from before CheckRejoin cannot confirm a seat. The match replays from
  its start as fast as a frame's time allows ("Rejoining..."), then goes on live.
- The others see "<name> disconnected" and "<name> has rejoined the game" (PlayerRejoinedGame) in the
  helper message.
- Tested over the relays: `tools/tests/test_coop_transport.py <coop-probe> --match --drop` (the
  connection drops at frame 30) and `--match --crash` (the guest's process ends at frame 30 and a new
  one rejoins from the ticket; also with 4 players): 120 frames, matching checksums.

## Host takeover

In the game the match runs on NK's servers, so the player who created it can leave or crash and the
others play on (CoopHostDisconnected). Here the host orders the frames, so another player takes over:

- The room lists every player's address (their endpoint id) and a hash (blake3) of their rejoin
  key; the host has a key too. Tickets carry every address (`Ticket::hosts`), saved again when the
  match changes hosts.
- A running match's host is gone when it says goodbye (`Bye` to everyone: it left on purpose and is
  removed) or after 3 seconds unreachable (a crashed host's connection isn't seen to close for a
  while, so 5 seconds without a word from it counts as a drop; it answers pings even when paused).
- The lowest slot still in the match and not away takes over (`take_over`): `Flow::resume` rebuilds
  the match order from the frames it has, its own unsent inputs go in, and it hosts with the same
  invite token from its own address (`Event::Host`: the game advances the frames from then on). The
  others go there with their rejoin keys, checked against the room's hashes.
- A frame the old host sent that the new one never got: a rejoining player sends its last
  `IN_FLIGHT` frames (`Rejoin::ahead`) and the new host adopts the ones it lacks (`Flow::adopt`), only
  in the first 10 seconds while it holds the frames for the others to come back (so nobody can add
  frames to a match under way). A player whose frames differ is told the match went on without them.
- The old host, after a crash, rejoins from its ticket like anyone: its own address is gone, so it
  tries the others' in slot order.
- Tested over the relays: `--match --host-crash` (the host's process ends at frame 30; slot 1 takes
  over, the old host rejoins from its ticket and replays the match; 2, 3 and 4 players): 120 frames,
  matching checksums.
- A host whose network goes while its game stays open never splits the match in two:
  - Players silent for 5 seconds are away (players ping every second; a dropped connection isn't
    seen to close for a while).
  - The host's own game gets a frame only once another player has it (an acknowledgement, or a
    rejoin past it). So it never plays a frame the others may never see: it has nothing to undo.
    Alone, frames are its own at once. Hosting so costs the host's game a round trip of delay.
  - A host left with no player connected (it lost them all, or just took over) holds the frames
    for 10 seconds (`ALONE_HOLD`). Meanwhile it tries the players' addresses every 2 seconds
    (`Rejoin` with `host: true`). If one of them hosts the match, it joins them as a guest: its
    game carries on, and its inputs not in a frame go again (`Event::Host(false)`).
  - Two hosts that both lost everyone: the lower slot's match goes on (the other gets `YIELD`, and
    joins it).
  - A host that played on alone past the hold and then finds another host whose match went on
    differently stops with "The match went on without you". The Co-op screen's Rejoin Co-op then
    replays that match.
- Tested over the relays:
  - `--match --host-outage` (the host's network goes for 6 seconds at frame 30, its game open), with
    2, 3 and 4 players: everyone ends with the same 120 frames and nothing replayed.
  - With 2 players, the takeover host joins the old one back; with more, the old host joins the
    takeover host.

## Room codes and links

- **Codes.** The host's game lists its invite with the room code service (`web/rooms`, a
  Cloudflare Worker at its own workers.dev address, `SERVICE` in `codes.rs`) and gets an 8-character code, `K7QP-M3XD`, shown in
  the lobby. Its button copies the room's link. Typed codes (any case, dashes or spaces) are looked
  up there (`Client::join_code`). The code goes when the match starts or the room closes, and
  expires after 6 hours. Without the service, rooms show the long invite as before. Security:
  `web/rooms/README.md`.
- **Links.** `https://rusttd6.com/join?<code>` (`website/public/join.html`: shows nothing but opens
  the game; it embeds as "Join my game on RustTD6!") opens `rrbtd6://join/<code>`, which opens the game
  into the room from any menu (after a match under way).
  - On Windows the game registers that link type for the player (HKCU) when it starts, once per
    game location.
  - A link opened while the game runs goes to it over a local socket (`links.rs`: 127.0.0.1, a
    random key in `instance.json` in the data folder) instead of starting a second copy.
  - The launcher passes a link on to the game.
  - Opened while playing, the game pauses and asks "Join Co-op" (Join / Not Now). Join leaves for
    the room. A co-op match is closed without leaving it, so it can be rejoined later from the
    Co-op screen (`Client::suspend`). A game on your own ends, as games in progress aren't saved.
  - macOS: the app (its Info.plist, release.yml) claims rrbtd6 links. A link arrives as an Apple
    Event ("GURL"), which the launcher takes first thing (`launcher/src/macos_link.rs`: it waits
    for that or the plain start event, about 0.1 s) and passes on to the game like on Windows.
    Tested on the Mac with a test app: the link arrives, a normal start doesn't wait, and the
    setup window still opens after.
- Tested: `node web/rooms/test/test_worker.mjs` (the Worker's rules, on a local stand-in), and
  `--match --codes` over the relays against that stand-in (`RRBTD6_ROOM_SERVICE`).

## Placement areas overlay

While a tower is placed, the division's areas show on the ground (InGameUi.unity's
`CoopAreaProject` / `CoopAreaProjectYours` meshes and `CoopAreaLineRenderers`): the player's own
(and unclaimed) areas in `CoopYourArea` green (49, 255, 101, 153/255), the others' with the range
material (`RangeTexture`), white `CoopWhiteLine` edges 2.468 wide, all fading in over 0.25 s
(`MPB_LerpFloatOnEnable` on `_Alpha`). `main.rs` draws them with `render3d::ground_polygon`.

## Security (reviewed 2026-11-29)

- Transport: iroh (QUIC + TLS) end to end; each peer is its endpoint's public key, taken from the
  invite, so relays only forward ciphertext. Messages are length-capped (64 KiB) and rate-limited
  (64 a second per connection); the sender's slot comes from its connection, never the message.
- A guest's acknowledgement that doesn't fit (before the match, an unknown frame, twice) is refused,
  not the end of the room. A guest whose frame digest differs from the host's is taken out of the
  match (`Flow::take_diverged`), so one player's bad or lying acknowledgement doesn't stop everyone.
- Rejoining needs the slot's rejoin key AND its own endpoint (the connection's id, proven by TLS):
  the ticket keeps the endpoint's secret key on the device (`Ticket::secret`) so a restarted game
  is the same endpoint, and a key another player saw (it goes to whoever hosts) can't take the slot.
  Protocol 23.
- Connections still handshaking are capped at 4 on their own (5 s per step), so stalled strangers
  can't block joins or rejoins; rejoin catch-up batches are sized under the message cap; a rejoining
  player checks the room it's sent like any room.
- Room mods: art paths are three plain segments under assets/ with no Windows device names or
  trailing dots; a player can only trigger mod script events a widget of that mod binds to a button.
- Known limits (design): the host orders every frame, so a malicious host can forge other players'
  inputs (signing inputs per player would close it); for 10 s after a takeover a rejoiner's frames
  the new host lacks are adopted by sequence order only.

## Determinism guard (no game data)

`renderer/src/determinism_tests.rs` runs the simulation from a hand-written fixture
(`renderer/fixtures/determinism/game.json`, written by `make_fixture.py` beside it: six tower kinds
on different parts of the sim, every Power the clone simulates, a tower Power) through a scripted
match, and compares every frame's `coop_digest` plus named fields. Checks: the same match twice;
a save taken at a round end at a random frame (`RRBTD6_DET_SEED`) loads back to the same save;
two loads of that save play on identically. A failure names the first frame and field. A loaded
game is not expected to equal the uninterrupted one (a map save leaves out weapon cooldowns, the
projectile counter and statistics, as MapSaveLoader does); the ignored test
`a_loaded_game_against_an_uninterrupted_one` prints where they part. Runs in the PR workflow
(`.github/game-tests/determinism.txt`).

## Not yet

- Resyncing a player whose simulation diverged (the game's `allowResync`): it needs the host's
  whole state sent over, and there's no full-state serializer yet.
- Custom maps in rooms.
- The area overlay's exact colours for other players' areas: the game builds those meshes' UVs into
  the range lookup texture in the simulation (not found); here they're its invalid red.

## Lobby screens: matching the game (in progress, 2026-11-28)

From the game's code (CoopLobbyScreen, CoopPlayerPanel, PlaySocialScreen):

- Done:
  - Create Match opens the room at once on the last map (OnCreateGameBtnDown -> Lobby.Create;
    InitUI takes InGameData's selected map).
  - Ready only with two or more players, and once (PlayerCountChanged, OnReadyClicked). The match
    starts by itself once all are ready ("Game starting soon ...", CountdownToGame). No "(Ready)"
    tags or Start button.
  - Code box: "Copy Code"; its tick for a second after copying (CopyLobbyCodeAsync); the eye toggle
    hides the code (LobbyCodeHidden; saved as `coop_code_hidden`).
  - Player panels: LvlHolder rank badge, the best co-op medal and its count
    (PlayerInfo.medalIndex/medalCount from MapInfoManager.GetBestDifficultyReached(coop);
    CoopDifficuiltyMedalPanel's sprites MedalCoopBronze .. MedalCoopImpoppableHematite).
  - A player's info opens their profile (PlayerInfoClickedAsync -> PlayerStatsUI): each player
    shares a public profile (`Command::PublicProfile`, at most 24 KB, relayed by the host to
    everyone and to later joiners; tested by the room relay test). Their profile shows the Others
    group and their public stats only. Back returns to the lobby.
  - Rewards: the Monkey Money a co-op win pays (SetMap / SetGameMode -> LootPanel.Bind
    (GetVictoryLoot)). The game type dropdown is shown, not interactable, with only Standard
    (UpdateButtonStates). The map pane shows this player's co-op medals for the map, on a gold or
    black background once all are earned (MapInfoPane.ShowMedals).
  - Join Match: a code under five characters shows "Please enter a valid code" (OnGo); otherwise
    "Looking for Game" with Cancel stays up until the room opens (ShowSearchingUi), and a room
    that can't be joined says why in a popup.
  - In the match (CoopInGamePlayerPanel): the host marker on whoever hosts now (ShowHost,
    `Event::HostSlot`); a mute button per player hiding their emotes (MuteButtonClicked); a
    disconnected player shows "Disconnected" with Remove (PlayerDisconnected). Remove asks "Are you
    sure you want to remove {name}?" (RemoveClicked) and sends `Action::Remove`. The host takes it
    only for a disconnected player, and that player's Leave goes in the same frame: they're out,
    their towers and cash go to the others (RunRemovePlayer). Protocol 20.
- End screens:
  - Victory (CoopVictoryUI, coop_end.rs): each player's stats panel with their callout
    (callouts::coop_pick, as CalloutManager: research/coop_callouts_spec.md), Next to the freeplay
    page (player panels, ribbons, confirm panels, rewards), Home / Review Map / Freeplay. Freeplay
    can be pressed after ServerEvents.Coop.freeplayTimer (5 s). The match enters freeplay once
    every player still in it has pressed it (coop_game.rs), and the screen closes then.
  - Per-player session stats: Game::coop_stats (bloon kinds credited to `hit_tower`'s owner, sold
    towers' pops and damage) plus the replica's (actions' placements, spending, abilities, Powers,
    cash given and received), each player's eco (their towers' collected cash) and damage to
    bosses. Insta Monkeys: none here.
  - Defeat (CoopDefeatUI, coop_defeat.rs): title Defeat (Game Over in freeplay), "Round {n}", the
    bloons that leaked, the same stats panels (coop_end::stats_panel), Home / Retry / Review Map /
    Continue. Retry and Continue unlock after ServerEvents.Coop.timerSettings.defeatScreenWait (5 s)
    with their Timer images filling. It opens on DefeatIn, or on the stats (Next
    to DefeatIn) after a freeplay game over: the CoopDefeat controller's state machine. The unused "Continue game?" Timer panel stays off (no
    CoopDefeatScreen field uses it).
  - Continue (`Action::Continue`, protocol 21): the presser pays Monkey Money from their own
    profile once the match applies it (ContinueAction_Impl; `Replica::continues`: a second press
    in the same frame is refused and costs nothing; the first Continue ever is free:
    continuesUsed), then everyone's match replays the lost
    round (Game::continue_after_defeat: cost x 10 cash split over the players, x 5 in Half Cash; lives
    and shield back to the start; bloons, projectiles and cooldowns cleared; auto start held until
    Go). Not in CHIMPS or Deflation (DisableContinueModModel). The Defeat screen closes for all.
  - Restart (`Action::Restart`, after "Restart?"): everyone's game goes back to the copy kept as the
    match began (Replica::start), the frames carry on; with a player gone, the starting cash is split
    over those left.
- Not in RustTD6: the Public button (public matchmaking; the owner decided against it).
  - Empty slots: the spinner and "Waiting for player..." (SetSlotOpen / SetLobbyPublic, a private
    lobby); open/close slot buttons for the host only (RefreshOpenCloseButtons); no Invite (no
    platform friends).

