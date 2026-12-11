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

- **TYPE sets (2026-12-10):** pending/types_t17 347/385, types_t20 346/385, types_t22 341/385 after P-WINDGROW / P-TAGSANY (data: tools/rec/patch_tags_any.py) / P-ACTOWN; types_t42 142 -> 215/286 after P-EMITABS / P-HITREGROWN / P-BIRDGROW; leads in research/sim/open-issues.md "TYPE SETS".
- **BAD set (2026-12-09):** pending/bad 69/112 after P-ZONEBAD / P-GALVBAD / P-STATEBAD (BadImmunity filters zone slows, Galvanized stun, a shot's own state mutator), then P-SWITCHACTIVE / P-CANCELNOTARGET / P-EXHAUSTPASS (2026-12-10; wizard_050, mermonkey_050, tack_paragon now diverge much later); remaining 18 are tower one-offs, leads in research/sim/open-issues.md "BAD SET".
- **0.845 (2026-12-10):** hosted data data-ad2628689a45 (game_data 32). BAD / boss immunity audit (P-WINDBAD ... P-FILTERBADIMM, P-ZONEBAD, P-GALVBAD), new coverage sets `bad` (70/112) and `types_t*` (bloon-type rounds, ~350/385 early, 215-224/286 later), all-rounds map runs (full140) queued. Map mechanics complete (gizmos, trains, statue, buy UI; map 132/135), Churchill/Brickell/Rosalia, Jungle's Bounty, Castle Revenge 9 paths, Dreadbloon (partial). Full Mac regression 5297/6130 sets incl. type rounds; no set dropped.
- **0.844 (2026-12-09):** hosted data data-e87321f8cff6 (game.json with `late` / `boss_fx`). Full Mac regression 2803/3235, rt 27/650, x_boss 1/12 (Vortex), custommap 6/6, power 7/9 (2 Hovercraft probes OPEN). Shop hotkeys setting, launcher update-gate fix, Lake Pro, Geared farm/hero, BloonariusPrime heroes, bucc, rt frame-1 rules, map Removeables/RegenRemovables. PC recordings now Mac-only.
- **0.843 (2026-12-09):** hosted data data-b2ac3f140398. Full Mac regression 2792/3235, custommap 6/6, powers 14/14, rt 21/650
  (no panics; ~530 rt first differ at rt 1-2 on a projectile: one shared start-of-run cause, custom-maps session on it).
  P-PULSELINK dropped (58.2 pulse is global; ice_050/052/250, ability_ice_050, late_ice_050_r98, icemonkey_050_mk re-recorded on 58.2).
  P-HERO2UNCHK (CreateTowerAt keeps a second hero). Indexer on the Umbrel box publishes mods/challenges/maps (reference memory).
- **Recordings:** live per-set counts are in `website/regression_last.txt` (written by every
  compare.sh run; authoritative, don't copy counts here). All 57.4 tower sets were full; the
  per-tower notes are in `docs/dev/research/sim/tower-status.md`.
  Not full at the last run: sky 26/39 and druid 23/35 (58.0 wind rule; being re-recorded), mk_sub
  83/92, mk_combo 14/19, mk_ab 22/25, hero_levels 280/285, lives 398/400, map_features_suspect 1/5,
  paragon_probe 8/10, mk_up 96/98, mortar 26/27, t5_maps 24/25, a few *_open sets.
- **Hosted game data (owner decision 2026-12-07):** every install runs exactly our data (rules, numbers, text, UI layouts,
  maps, round sets, display plans, mod data: 744 files; not art nor the files describing one art file: models/ effects/
  sprites/ bloon_displays/ shaders fonts motion binds; not the indexes of the player's own BTD6 files) hosted as a
  release (`data-<sha12>`, kept by release.yml's cleanup) and laid over each install by setup's last step
  (`hosted_data`, tools/data_pack.py: other data files removed; co-op reports the pack's BTD6 version; a failed
  download keeps the install's own data; skipped in a git checkout).
  Newer BTD6 builds: the pack's relink_manifest.json (every art file of a 58.1 install: path + content hash) lets
  setup relink art a newer build renamed or moved (identical content first, then a whole renamed folder whose file
  lists are >= 80% alike, clearly best, each used once; then a single PNG by look: dHash <= 6/64 bits, same
  proportions, unambiguous); still missing -> local_extracted/relink_report.json. Every display plan writer passes
  its plan through tools/assets/hosted_plans.prefer(): our 58.1 prefab wins wherever the install still has it, so
  a newer BTD6 exports the art our data names. publish_data.sh refuses an install older than the tools, and
  test_data_pack fails when STEP_VERSIONS moved on without republishing (hosted_data.json "tools").
  After a data or exporter change: `sh tools/publish_data.sh`, commit tools/hosted_data.json, release.
- **Regressions run on the Mac (owner, 2026-12-08):** `sh tools/rec/mac_regress.sh --brief <sets>` (same args and
  RRBTD6_BASELINE as compare.sh) syncs the working tree to ~/rrbtd6-regress-tower and changed game data to
  ~/rrbtd6-regress, runs compare.sh there (8 jobs). Recordings live on the Mac (sync_mac.sh); PC copies go once verified there.
- **TARGET 58.2 (owner, 2026-12-08):** Steam updated BTD6 to 58.2 (buildid 27219645) at 2026-12-08 17:55, mid-batch;
  the owner chose to move to 58.2. Everything targets 58.2 now. 58.1 recordings (before 17:55) stay valid unless 58.2
  changed what they use. Code diff research/dumps/update/code-diff-58.1-58.2.txt: the sim-cited CALLS (Pickup.Process,
  GyrfalconPattern.IsBloonValid, CorvusManager.OnBloonDegrade) are the same ones that flipped the other way 58.0->58.1:
  method-extent noise; new ones are UI/cosmetic (InstaMonkeyRewardPanel, PowersMenu.PowerUseSuccess IsModdedGame,
  CosmeticHelper) plus Map.* extent noise. heli_110.rec (made after the update) is in recordings/quarantine_582.
  BUT the diff missed a real sim change: FilterWithTags.CantTargetMoab (58.2 @0x180f326b0) with inclusive now looks only
  at the "Moabs" / "Purple" tags, not BloonType.IsMoab ones, so Silas's Ice Wall (inclusive ["Bad"]) and ~100 other
  projectiles (inclusive Zomg/Ddt/Bad/Bfb lists) query the grid with margin 40 (build_game_data.py `cant_moab`; re-extracted
  2026-12-09 with game_mk.json and mk/*.json; recording _canary582/silas_l20_r80 matches with it, the 58.1 Silas
  recordings (hero_levels/hero_maps*, silas_l20_mk) no longer: re-record them on 58.2). `--only game_data` used to read the
  previous build's decoded/ model, container index and research/dumps metadata: extract_all.py now stamps each step's
  build (.extract_stamps.json, research/dumps/metadata_fingerprint.txt) and re-runs stale inputs first. 58.2 canaries (2026-12-08):
  sub_052 (P-EFFECTDYING) and map_geared_spike_204_r40 (P-MOVEMODELPOS) were clone gaps the new recorder's start
  exposed, now match on both versions; super_502 rt 309 is a one-frame open gap (a seeker's look at a wind-carried
  MOAB: the game turns to the MOAB's frame-start spot + circle offset, the clone drops it, P-SEEKOFFTRACK).
  Older history: target was 58.1 (58.1.12441) from 2026-12-07. 58.0 -> 58.1 game data:
  9 tower models cosmetic, BUT Bloonscrapper changed for real (every weapon eject 0,12.65,0.5 -> 0,0,0; ScrapCash ability
  moved from tier 3 to tier 4; tier 4/5 abilities no longer usable between rounds): its 17 58.0 recordings fail on 58.1 data (0/17) and are re-recorded first; code: research/dumps/update/code-diff-58.0-58.1.txt (sim ones:
  TowerManager.GetFreeUpgrade, Pickup.Process, GyrfalconPattern.IsBloonValid, CorvusManager.OnBloonDegrade, ChimpsModModel /
  VigilanteMutator shapes). 58.0 recordings stay valid; every older (57.x) recording is being re-recorded on 58.1 by
  `bash tools/rec/rerecord_581.sh tools/rec/rerecord_581_queue.txt` (2,006 names, log %TEMP%
erec581.log; old ones to
  recordings/pending_574/). New recordings start with the recorder's cash grant (10,000,000): normal, the replay matches.
  58.1 code diff read 2026-12-07 (58-leads.md "58.1 code diff"): the flagged methods are offsets/labels only; the one real
  change, Bloonscrapper.OnRoundComplete (scrap -> cash at round end), is ported (RRBTD6_NO_SCRAPROUNDCASH), no recording yet.
  58.1 re-records desperado_032 / bucc_upgrades_r30 fixed 2026-12-07 (P-LINESORTFROM, P-COLLIDEFREE; 58-leads.md end).
  58.1 engineer_400 / 420_close / 420_last / 420_strong fixed 2026-12-07: map area points now f32 as the game builds them (P-AREAF32, export_map.py; maps + embedded Tutorial patched; +24 pending, +37 root, none lost); hosted data needs republishing (58-leads.md end).
  58.1 hero_maps*/lives 2026-12-08: curved track points 1 ulp off (CubicSpline.EvalSpline op order from machine code, P-SPLINEEVAL; path nodes f32, P-PATHF32; 52 local maps patched): 2497 -> 2801/3571, none lost; hosted data needs republishing + rounds_maps bump (58-leads.md end).
  58.1 hero_maps*/lives 2026-12-08 (2): 54 maps had `"logic": null` since 2026-12-01 (areas without ids): export_map.py writes area ids, 44 local maps patched + mechanics re-run (Workshop/Cargo MOAB paths open again): sets 864 -> 880, root map 39 -> 41; az probe fixed after (P-PROBEFORCED, P-BASESKIPID: sets 881, root map 42, none lost); hosted data needs republishing (58-leads.md end).
  58.1 Silas/Psi 2026-12-08 (3): cantHitMoab from every filter's CantTargetMoab (P-CANTHITMOAB, game.json `cant_moab`; local game.json + mk/*.json patched): grid margin 0 + MOAB-class out; touched sets +21 newly match (Silas walls, MOAB-speed maps, lives_silas_l20), 7 newly differ, all 57.4 recordings (re-record); hosted data needs republishing (58-leads.md end).
  58.x sweep 2026-12-08 (4): path spawn/leak from pointInfos (3D lengths), PreGamePrep keeps paths without a dumped leak, LeakPoint `leak_at` (3 maps patched; republish data): 58.x diffs 273 -> 183, none new (58-leads.md).
  58.x Rosalia 2026-12-08 (5): untilLeak computed again (lost with export_map.py), P-ROSASPAWN refuted/off, 58 boost end keeps pursuit, unboosted pursuit range 50 (isGlobal): 58.x diffs 520 -> 472 over psets, none new; left rosalia_l18_r80, rosalia_l10_r40, bloonariusprime_rosalia (58-leads.md end). P-SYPHONCLOCK (Benjamin), P-LIMITDESTROY (Obyn Wall of Trees): +1, +8.
  58.x 2026-12-09 (6): DarkDungeons/MidnightMansion leaks already fixed by `leak_at`; CHIMPS/Impoppable farms get no x-x-5 bonus lives (P-BONUSLIVESMODE), Grand Sabotage stretches shuriken lifespans (58.x RangeMutator, P-ZONERANGELIFE): psets DIFF 492 -> 486, none new; left ninja_520, heli 050/052/250 (58-leads.md end). P-PRESPAWN (between-frame ability casts don't see the frame-end emission's bloons): 18 type-set hero recordings newly match, none lost.
  58.x 2026-12-09 (7): wind-carried targets: off-track pick by the bloon's current cell (P-WINDCELL) and no early move for a bloon whose wind is newer than the Attack (P-WINDLATE, MoveWithWind's own process place): ninja_520, heli_050/052/250 match (ninja 35/35, heli 27/27), psets none newly differ (58-leads.md end).
  58.2 BloonariusPrime heroes 2026-12-09: turned-on paths get the chained distanceUntilLeak (RRBTD6_NO_ACTIVEUNTIL): 5/7 match; dand fixed (Path.DistanceToPath keeps the called path's entry router, RRBTD6_NO_ENTRYFIRST); P-PUSHSEGPASS (a knockback refiles only after its collision pass; rosalia_l18 1456 -> 1910); P-ROSALEADMOAB (her mover keeps a MOAB-class leader whose circle reaches range, its segment within range+40; rosalia_l18 matches on 58.2); P-OFFSETLAG (Brickell's base reads the pistol throw's rotation 2 frames past its ignore window; brickell_l11 1951 -> 2772); P-INSTANTZ (an InstantDamage shot is at its target's height, VERIFIED-DECOMP; brickell_l11 matches); P-BASECHECKNEXT (Churchill's base takes its no-bloon pause check one turn later, after the next collision pass; churchill_l14/l15/l17 + 3 more match); Magic Barrier's leak x0.5 rounds half to even (VERIFIED-DECOMP BloonModel.GetTotalLeakDamage @0x181151e20, inlined Math.Round; RRBTD6_NO_LEAKROUNDEVEN; darkpath / downstream / coveredgarden dand match); silas open: every l10 Silas map, the game's Ice Wall never meets a MOAB the Frozen Burial froze (ruled-out list in heroes.md) (research/heroes.md end).
  Geared 2026-12-09: a recorder-forced tower is on area -1 (CreateTower's set_AreaPlacedOn), so Map.RotateArea never carries it; replaces P-GEARHERO (RRBTD6_NO_FORCEDNOAREA); 14/14 Geared match.
  58.x 2026-12-09 (8): lg_* mixed towers 8 -> 10/93: no-cursor Dartling Target is (0, 0) (P-PTRZERO), Gyrfalcon start clamped to the map (P-GYRSTARTMAP), pet abilities start at x0.33 cooldown (P-SUBABILITYINIT); psets +4 (lives, maptowers), none dropped; rest mostly Bloonscrapper / Sniper+Skywarden / Druid (other owners), Desperado open (58-leads.md end).
  58.x 2026-12-09 (9): md_* 9 -> 11/24: Spirit of the Forest draws over every map path incl. hidden/inactive (P-SPIRITALL, P-SPIRITREV; 58-leads.md md_*_cargo), 0 newly differ.
  58.x 2026-12-09 (10): rt_* 21 -> 23/650: setup/frame-1 synced draws for hero level-up RandomPosition reshuffle (P-HEROLEVELRANDPOS), Etienne drone idle draw in DroneSupport.Process (P-DRONEPROCESS), Gwendolin's one start shuffle (P-ONESHUFFLE); 58-leads.md "rt_* random mixes" lists what's still off, 0 newly differ.
  58.x 2026-12-09 (11): rt_* 23 -> 24/650: P-ROUNDSETTRACK (VERIFIED-DECOMP, replaces P-ONESHUFFLE: onlyTargetPathsWithBloons TargetTracks, Spike Storm's included, made at the round set and again at the first Process; spike_042 58.2 now matches), live placement defers Etienne's drone draw (P-DRONEPROCESS); 58-leads.md "rt_* families" has the open ones (Wall of Fire rt_0417, acid pool rt_0058, Striker x1.25 pierce), 0 newly differ.
  58.x 2026-12-09 (12): rt_* 24 -> 26/650 (+ lg_56): P-CAMOMODEL (a camo mutator going on remakes main track lists; Etienne's UAV at rt 4), P-PETNOTMADE (a Beast Handler pet isn't in TowerManager before its handler's first Process: brew MutatedOrder draws), P-THROUGHWALLNOLOC (through-walls Wall of Fire finds no closestPoint: no offset draws); 2424 recordings 0 newly differ. Open: acid pool lists (rt_0058 / rt_0143 Castle Revenge), see 58-leads.md (3).
  58.x 2026-12-09 (13): rt_* 26 -> 27/650 (+ lg_40, lg_84): P-ACIDIDLE (acid pool lists count dormant paths), P-HIGHESTTIER (FilterHighestTowerTierModel, VERIFIED-DECOMP: Skywarden's +3 range only up to tier 2..5; data: game_data step 26); 2537 recordings 0 newly differ. Open: Castle Revenge path set (58-leads.md (4)).
  58.x 2026-12-09 (14): P-PATHHIERARCHY (VERIFIED-DECOMP MapLoader.GatherMapPaths: paths under an inactive parent aren't sim paths; Castle Revenge 15 -> 9 paths; rounds_maps step 7): mp_castlerevenge_mortar matches, 5 Castle Revenge rt runs match through rt 60; 2542 recordings 0 newly differ.
- **58.0 port:** setup clean on 58.0 (Mac 430 s). Re-recording of the 363 recordings that use a
  changed tower/hero plus 147 new scenarios is queued/in progress: plan and steps in
  `research/btd6-58-recordings.md`; impact list `BTD6_58_IMPACT.md`.
- **Bosses** (branch claude/bosses-451da6, 2026-12-08): boss logic in renderer/src/game/bosses.rs (skull actions,
  timers, entrance invulnerability, spawn cash, round end with a boss out, leak = game over, boss aim order, skull damage cap, round limit, spawn walk to track, spawn curves from game/anim_curves.json with Unity's exact AnimationCurve.Evaluate), BossUI health bar;
  both boss recordings (dart_204, super_300) match exactly; what's left, numbered, in BOSSES.md "What's left".
- **Community custom maps** (2026-12-09, merged to master): RE in `research/custom-maps.md` + `research/custom-maps-render.md`; `custom_maps.rs` builds the sim map for `custommap-<code>`, `custom_map_render.rs` bakes its picture (mean 1.8-3.9/255 vs the game's bakes; corner sprites/borders open) and draws props live; challenges load their referenced map and mods (type 3, instead of the player's, OFFICIAL_MODS.md "Mods in a challenge"); all 6 custommap_* recordings MATCH (`--root custommap`). Left: the owner's signed-in `--index maps --show-fields` probe (tools/indexer/README.md); solo challenge Restart drops its rules/mods (pre-existing).
- **Bloonscrapper** (58.0's new tower): port in progress, see `research/towers/bloonscrapper.md`.
- **Mods:** BTD6 Mod Editor mods import as RustTD6 mods: 22 of 41 popular real mods
  (`research/mods-import.md`, blockers: new tower families 8 mods, round sets we lack 6, heroes /
  power roots 4). Mods screens follow 58.0's Content Browser / Mod Manager / Creator Hub
  (DEVIATIONS section 7 lists what's left out). Community list: mini PC indexer every 12 h
  (`COMMUNITY_MODS.md`).
- **Wasm mods:** branch `wasm-mods`, unmerged: Rust mods compiled to Wasm; `research/wasm-mods.md`. Mod shaders: first slice (`sprites` fragment hooks) built; `research/mod-shaders.md` As built. Mod input events (`on_key` / `on_mouse`, claims, `Action::ModInput`, co-op VERSION 26) built; `research/mod-api-v2.md` "Input events". Mod camera (`camera` / `camera_reset` / `pointer_lock`, engine look mode, looks in `ModInput`, co-op VERSION 27) built; `research/mod-api-v2.md` "Camera", example `orbit-camera`. Mod versus stage 1 (players on hooks, slots / leave, cash per player, spawn `path`, `before_fire` skip / target, `before_ability`, `before_round_start`, co-op VERSION 29) built; `research/mod-versus.md` sec. 9; stage 2 (per-player widgets / popup / pick, `end_match`, `place_tower` `player`, co-op mod actions' script IDs, VERSION 30, example `versus-lanes`) built; sec. 10.
- **Mod field schema (spike):** branch `spike/mod-schema` (rebased on `wasm-mods` after versus stage 2), unmerged. One row per mod field generates getters, write checks, write effects, the id lock, SDK accessors and `mods/FIELDS.md`; hand tables deleted; `entity_rows` bulk read and `command_bin` prototyped. `research/mod-schema.md`.
- **Mod presentation layer (spike):** branch `spike/presentation-layer`, unmerged: separate `present.wasm` per script (`on_frame`, `rtd6_present` imports checked at link), `send` messages in `ModInput` to `on_message` (co-op VERSION 28); predict-walk live co-op snap 0; `research/mod-presentation-layer.md`.
- **Release:** 0.835 published 2026-12-02. Later commits (Creator Hub, round-set import) wait for
  the next batch.
- **Visual gaps (powers / Geraldo, 2026-12-08):** inventory table in VISUALS.md "Geraldo items, Powers and placeables": every item / placeable Power model draws. Fixed: the cape's WornHerosCapeTransformation, sub-tower placement clips, Rare Quincy turntable spin (needs setup re-run + publish_data, see VISUALS). Power full-screen effects shown (sprite colour tracks, fullscreen displays, lifespan; setup particles 7). Power towers (2026-12-09): Spooky Creature, Pontoon, Portable Lake, Battle Cat (ExpireTowerAfterAbility), Energising Totem (roundsRemaining range gate, recharge_totem: no TSM button yet), Tech Bot (2026-12-09: Link / Unlink as tower-target abilities, tech_bot_turn in the bot's process turn, banned lists from TechBotLinkModel.cctor; abilities taking a point / tower not auto-used; Ambush Tech zone stored, only ambushTechActive bots read it: the Pro), Sword of Power / She-Ra / Skeletor (2026-12-09: TowerExpire on a Power tower = power_expiries, GainShieldOnAttack via Weapon.SpawnDart's OnTowerAttack + maxShieldMods, ActivateAbilityAfterInterval = interval_ability_turn, HideAbility, FilterInHeroSkinId supports read Game.hero_skin = the single-player menu skin; co-op heroes have no skin: profiles don't carry it), Super Monkey Beacon (Pro Power: PowerProUpgradeModels exported as its upgrades, bought with cash on one path to tier 3; AddFreeTowerAfterRounds = free_tower reset), Monkey Boost Pro (RRBTD6_NO_POWERZONES: Spread / AttackCollision zones = Buff::spread / walls applied to the tower's model in its turn by powers::zone_model_mutate; Mizaru's replaceImmuneBloonProperties 0 = an immune-0 zone; useTowerRange zones ignore the 9999999 range; IgnoreStun accepted: the clone stuns no tower), Banana Farmer Pro (RRBTD6_NO_POWERBANANA; RE in the session notes banana_farmer_pro_re.md: cashback_more / collect_zone_more = the extra Cashback / camo CollectCash zones, peel_credit = BananaPeelLimitProjectile, camo_farms = CamoBananas, banker_turn / banker_deposit / bank_income_mutators = MonkeyBanker (RRBTD6_NO_BANKER), regrow_* = RegrowBananas with the farm picked by the theme's TSMActionButton through the merge pick (RRBTD6_NO_REGROW; TowerChange::RegrowLink)), Tech Bot Prime (RRBTD6_NO_TECHPRIME; tech_bot_prime_re.md: ambush gate (own zone / bots' zones), Link zone (Zoned order) with activateInRadius, the Link mutators (cooldown scale, ability projectile x1.5 / x1.2, one-frame x2 as tag-less DamageModifierForTag = tag_match on every bloon), TriggerUnlinked duplicates, Go Go Go (synced Next(100) per ability, 600-frame cooldown cuts), ActivateTechBot + Auto/Manual TSM buttons (TowerChange::TechManual), the ambush bot spawner through the TechBotAmbushNetwork theme's point button (set_point / co-op Point); links still skip point / tower abilities) placeable. Ability.UpdatedModel cooldown carry (all towers, RRBTD6_NO_ABILITYCARRY): the ability with the same model _name keeps remaining/old x new frames, resetCooldownOnTierUpgrade resets on a higher top tier (20 tower sets unchanged); game.rs power_behavior_ok lists what a Power tower may have; needs setup game_data 26 + publish_data. Placeable too: Portable Lake Pro (RRBTD6_NO_LAKEPRO; portable_lake_pro_re.md): areas by areaPlacedOn (Tower.area_on: lake id + area index; deck_hit: the newest area under the point decides, HYPOTHESIS P-AREAORDER from Map.CreateArea inserting at 0 (older build), filterInTowerSizes by radius, a refusing area refuses the spot, RRBTD6_NO_AREAPICK), range / footprint supports with FilterTowerByPlaceableArea, round-start acid (brew kind acid, maxCount per round to maxAmmo; sub-towers' shots not counted), round-end cash per tower, KnockBloonOutOfBounds (EffectKind::OutOfBounds: off-track, invulnerable, 3 a frame, 1e9 kill credited to the Lake off the map, P-KNOCKKILL order), Hovercraft DoorGunner / Deploy (hover_turn; ban lists; carried tower follows a frame behind at z 250 (RRBTD6_NO_HOVERZ), its abilities paused but their cooldowns keep running (RRBTD6_NO_HOVERCDRUN), sold with the Lake, one passenger at a time: all recorded 2026-12-09). Lives: same model class as Banana Farm's (runtime type 962), so the capped bonus_lives path stays (the RE note's "misnamed" claim is wrong). Not modelled: the reposition buff toggle, the carried tower's height (visual). Tower Powers in recordings (2026-12-09): the recorder's ActivatePower never makes a tower Power's tower (probes *_probe / power_lakepro_areaorder / power_lakepro_knock), so the harness skips `# power` for them and scenarios place them as towers (power_tower_placed gives the start state). Re-probes power_energisingtotem_tw, power_lakepro_areas_tw, power_lakepro_knock_tw all MATCH. Settled by them: area order (newest area first, P-AREAORDER resolved); makeshift-area outlines are position + Polygon.Rotate(points, tower rotation) (Game::deck_point; was mirrored; RRBTD6_NO_MAKESHIFTROT; turned towers' sign still P-MAKESHIFTROT); a kept Attack keeps its weapons when the attack order moves its weapon's occurrence (RRBTD6_NO_KEEPBYATTACK; also fixes x_chain_wizardmonkey); the knock kill's frame (order vs DoT ticks still P-KNOCKKILL). Probes with the new recorder fields (2026-12-09): power_lakepro_refuse_tw MATCH (High Dive refuses a Super, Pontoon / Portable Lake filtered out of a pool, Sub on a pool, a Lake Pro whose pool crosses the track; unit test portable_lake_pro_refusals_recorded), power_lakepro_hover_tw / hoversell_tw: bloons, state and weapons MATCH; OPEN only a last-bit difference in a carried tower's projectile start (rt 533 / 689, -93.300575 vs -93.30058). The harness now matches `# tability` by AbilityModel name first (Turbo Charge's is AbilityModel_Ability). Recorder: a targeted use is queued, so its logged ok / uses read 0 even when it fires (passed to the recorder session). Out of scope: Dungeon Statue (not a player Power: the Dark Dungeons map machine, DarkDungeonsStatue purchase + CreateTowerAction in maps/darkdungeons/mechanics.json, an orbiting upgradeable projectile; map-feature work, MAP_FEATURES.md; DONE 2026-12-09, map_darkdungeons_statue_tw MATCH). Lake Pro RE notes: BonusLivesPerRound on towers (the Lake Pro's and BananaFarm's) is the uncapped tower variant (amount, text lifespan): build_game_data routes it to the capped bonus_lives path; check farm recordings before changing. SellStackedTowers: a marker in the sim (Map.CheckForStackedTowers is the removables' check), its reader is Unity-side, not found, rabbit merge walk/effect (sim), Rejuv "+lives" text (string literal), Gadgeteer item skins.

## Unattended queue (credit runs: take the first unchecked chunk; tick it with a one-line result)

Small, self-contained pieces of the bigger items below. Lanes let two runs work at once without
touching the same files: [read] = decompile reading + notes only, never edits renderer/src; [mods] = importer / mod code (official_mods.py, mod_content.rs,
build_game_data.py); [research] = decompile reading, notes, sim (game.rs). A run given a lane takes
only that lane's chunks; edit only your own chunk's line here. New chunks get a lane tag. Each needs no owner, no recording and no
real game. Verify as CLAUDE.md says; if a chunk turns out bigger than one run, split it here.

- [x] [research] 58.0 re-read: DONE 2026-12-02 (credit runs, ~20 methods; findings in research/sim/current-notes.md: Desperado PreDegrade gone, Silas FreezeDurationSupport missing from clone, Trojan additionalCash open): the next method on the item-2 list (one per run until the list is done).
- [x] [mods] DONE 2026-12-02 (roots added in mod_content.rs + SET_ROOTS; official_mods + `cargo test mod` pass; full real import of UEV/HGE/CRY/AMT not run): allow the `heroes`, `power_towers`, `power_projectiles` Set roots: `validate` in
      renderer/src/mod_content.rs + SET_ROOTS in tools/assets/official_mods.py; check UEV, HGE, CRY,
      AMT in research/realmods now import (research/mods-import.md); tests: `sh tools/check.sh --only official_mods`
      and `cargo test -j 2 --bin btd6-game mod`.
- [x] [mods] DONE 2026-12-02 (DamageStateModel was already read via damageDisplayStates; added to READ_THROUGH_FIELDS so its removal isn't refused; official_mods test passes, real GSP import not run): DamageStateModel removal (GSP).
- [x] [mods] DONE 2026-12-02 (analysis only, no code; VXM stays refused; details in research/mods-import.md): ApplyModModel (VXM) can't be read through like DamageStateModel; it needs a knowledge model RustTD6 lacks.
- [x] [research] DONE 2026-12-02 (plan in modes-and-knowledge.md, no code): Mods: design a mod-visible Monkey Knowledge model (per-tower knowledge links + KnowledgeModel mutatorMods Set, for VXM) against modes-and-knowledge.md; write the plan there, no code.
- [x] [mods] DONE 2026-12-02 (answer in research/mods-import.md: all four are in round_sets.json already, only build_game_data/RUSTTD6_ROUND_SETS emit Default+Alternate): which of the Mastery / Endurance / Accelerated / Rogue round sets setup exports.
- [x] [mods] DONE 2026-12-02 (ROUND_SETS_EXPORTED in build_game_data.py + RUSTTD6_ROUND_SETS in official_mods.py; official_mods test passes, real VUA/TLE import not run): Emit MasteryModeRoundSet, EnduranceRoundSet, AcceleratedRoundSet in build_game_data.py (~4322) like
      AlternateRoundSet and map them in RUSTTD6_ROUND_SETS (official_mods.py ~4367); test VUA/TLE import.
- [x] [mods] DONE 2026-12-02 (RogueRoundSet + 6 Rogue*Set added to ROUND_SETS_EXPORTED and RUSTTD6_ROUND_SETS; TLE/BGD list RogueRoundSet; official_mods test passes, real import not run): Same for RogueRoundSet and the Rogue*Set variants.
- [x] [research] DONE 2026-12-02 (rules in research/mods-import.md; open: Identity.Counted, byte order): Mods: TowerFamily research only: decompile the addresses listed in research/mods-import.md
      (TowerFamilySources.*, TowerFamilyModel.*, ModGuidScope.get_DeriveMask, the Derive lambda) and
      write the guid/rename rules there. No code.
- [x] [research] DONE 2026-12-02 (rules in bloonscrapper.md; moabsBlockBloons/ApplyWindToMoab already modelled, leak cause still open: compare the release test): Bloonscrapper: scrapper_000_r40's MOAB leak at rt 1834: read ApplyWindToMoab and how
      moabsBlockBloons is used (decompile), write the rules in research/towers/bloonscrapper.md.
      Port only if it's a contained change behind RRBTD6_SCRAPPER, with `compare.sh` on the scrapper set.
- [x] [research] DONE 2026-12-02 (rules in bloonscrapper.md; open: float consts, Charge/GetPatrolPosition): Bloonscrapper: HoverMovement (tiers 003-005): decompile Process @0x181056020 and its model's
      fields; transcribe the rules into research/towers/bloonscrapper.md (code in a later chunk).
- [x] [research] DONE 2026-12-02 (no port: 58.0 scales GiveCashOnPop but reachability from the tower walk and the 57.4 type are unresolved; needs a 58.0 recording; see current-notes.md): Monkey City GiveCashOnPop: 58.0 MutatorTower.Mutate (Monkey City) also scales GiveCashOnPop flat/mult
      (current-notes.md). Read the clone's GiveCashOnPop handling (grep in renderer/src/game.rs), decide from the
      decompile whether the clone needs it, port if decompile-backed and contained, `sh tools/check.sh` + cargo test.
- [x] [read] DONE 2026-12-02 (rot is per Emit call, see open-issues.md ~line 227; getter FUN_1824b5050 and the +0x60 chain unread, new [research] chunk below): helipilot_040_ab_mk rt 3585 eject-offset rotation.
- [x] [research] DONE 2026-12-02 (no port; clone already rotates once per throw; recording is 57.4-vintage and now diverges at rt 2229 on the 58.0 wind landing rule, notes in open-issues.md ~line 284): helipilot_040_ab_mk rt 3585: per the open-issues.md port plan (rot once per Emit call), print the clone's rotation per emission of the 3584 throw; port only if the clone rotates per emission.
- [x] [read] DONE 2026-12-02 (knowledge only changes the ability attack's pierce/rate/cooldown, nothing on the plane; game PM smooth at 400-402; plan in open-issues.md ~line 208, new [research] chunk below): monkeyace_040_ab_mk / 050_ab_mk rt 401.
- [x] [research] DONE 2026-12-02 (local_extracted/game/game.json is still 57.4 values, so most 58.0 diffs were stale data; families + tools in research/sim/58-leads.md; next chunk below): Fresh 58.0 leads: list the recordings made on 58.0 (`find research/dumps/recordings -name '*.rec' -newermt 2026-12-01`,
      ~800: druid, hero_levels, sky, scrapper, lives, bucc, hero_maps*), run `sh tools/rec/compare.sh --brief` on those sets,
      and write each DIFF with its first-diff rt as a new [research] chunk here (one per mismatch family). Recordings older
      than 2026-12-01 are 57.4: don't chase their leads unless the same mismatch shows on a 58.0 recording.
- [x] [research] DONE 2026-12-02 (58.0 game.json + mk promoted via tools/rec/promote58.py, tests green, stale-57.4-recording fallout noted in research/sim/58-leads.md): 58.0 data promotion.
- [x] [mods] DONE 2026-12-02 (Edit::RoundSet{id,base} in mod_content.rs + test; mods-import.md "RoundSet edit"): HGV step 2a, Rust: a content edit that clones a round set under a new name.
- [x] [mods] DONE 2026-12-02 (clone_round_set + round_set edit in official_mods.py, unit tests pass, real HGV import not run: no 58.0 game_model here; mods-import.md "step 2b"): HGV step 2b, importer: a RoundSetModel bundle with sourceId != rootId (HGV: one target = the source set's singleton guid, ops walk `segments` among the clone's own elements) clones the source's round_set_records under rootId (no by_guid entry, guid_of copied), emits `round_set` edit + Sets for the diff; HGV then imports; test `RoundTests`.
- [x] [mods] DONE 2026-12-03 ("Rounds:" cycle button in challenge_editor.rs for mod-made sets only, unit test passes, look unchecked; mods-import.md "step 3"): HGV step 3: mod-made round sets selectable (challenge editor lists GameData.round_sets names into Challenge.round_sets; owner-visible UI, keep minimal) + a Rust test.
- [x] [mods] DONE 2026-12-03 (Rust: Edit::Tower accepts hero bases, copy goes into `heroes`, test passes; importer side not contained, HKF stays refused, reasons in mods-import.md "hero copies"): HKF (family of the hero Quincy): `Edit::Tower` refuses hero bases; decide in mods-import.md whether a hero copy is feasible (heroes table, hero shop entry) and implement only if contained.
**58.0 ONLY (owner rule, 2026-12-03): a chunk may only use recordings dated 2026-12-01 14:42 or later (`stat` the file). Chunks marked [~] PARKED, or whose recording is older, are skipped. Never fix a diff that only shows on a 57.4 recording.** The current 58.0 failing list (525 recordings, from the Mac regression) is research/sim/58-mac-diffs.txt: first the update58 scenarios (306), then lives (36), maptowers, hero_levels, mk_sub, mk_hero, mk_t5/t4, hero_maps2, dart, mermonkey.
- [x] [read] DONE 2026-12-03 (31 of 56 already match; 25 differ: Rosalia projectile-flight offset x19, Super infernal, DanD extraShield x3, 2 singletons; 58-leads.md "sweep A"): 58.0 sweep A: update58 map_* scenarios (56 in 58-mac-diffs.txt): `sh tools/rec/compare.sh --one <smallest>` for each distinct first-diff, group into families, write them in research/sim/58-leads.md (rt, tower, suspected rule); no code.
- [ ] [rec] 2026-12-08: recording now batch + speed 10 (`RECORD_BATCH=1 RECORD_SPEED=10`, record.sh; ~10 s a recording, 4e6197bc; 25/25 batch recordings matched). Queued after the 58.1 re-records: 1437 never-recorded scenarios ($TEMP/q_new_fixed.txt: 690 tower states deduped by tower id, 141 x_, 606 maps/heroes/modes; rt_/lg_/perf/fx left out). They land top-level (NEW _root/<name>); file them into pending/<set>/ and compare per tower.
- [ ] [research] Rosalia map family (58-leads.md "sweep A" family 1, 19 recordings, map_ravine_rosalia_l10_r40 smallest early diff): at the first position-diff rt print the diverging projectile (model, target) in the clone with RRBTD6_GREP, read the game's mover for it, port only if decompile-backed.
- [x] [read] DONE 2026-12-03 (only the 28 mermonkey + alchemist_001 exist here, alchemist/druid update58 are Mac-only; 7 differ in 3 families, 58-leads.md "sweep B"): 58.0 sweep B: update58 mermonkey (28), alchemist (25), druid (24).
- [x] [research] Mermonkey 0-0-4 Trance Totem (58-leads.md "sweep B" family 1): SOLVED as a 58.0/58.1-only rule. FilterWithTags.CantTargetMoab then counted an inclusive MOAB type ([Bad, Zomg, Bfb] -> cantTargetMoab), and Targetting.QuickTargetCheck skips such an attack while only MOABs are on the track. 58.2 reverted it (VERIFIED-DISASM @0x180f326b0), so the 58.0 totem recordings (mermonkey_004/_004_mk/_004_mks7, combo4_beast_mermonkey(_mk), combo5_water(_mk); these 7 match with the 58.0 rule) need re-recording on 58.2 to show the totem. P-ATTACKCANTMOAB (attack cant_moab, no +40 segments, QuickTargetCheck) is ported for 58.2 and neutral on 28 sets.
- [x] [read] DONE 2026-12-03 (44 of 70 local names differ: Rosalia, Skywarden x7 groups, Desperado, Bucc, Dart; Dartling x5x and Glue match; 58-leads.md "sweep C", takedown cash plan 4a) 58.0 sweep C: update58 dartling (23), bucc / monkeybuccaneer (30), rosalia (17), sky (16), gluegunner (8), desperado (8), dart (8): same as sweep A.
- [x] [research] DONE 2026-12-07 (ported: monkeybuccaneer_050_ab_mk MATCH, bucc 35/36 and mk_ab / mk_up unchanged otherwise; decoded 58.1: 5 GiveCashOnPop "MoabTakeDownCash" mult 1 flat 0) P-TAKEDOWN58 (58-leads.md "sweep C" 4a): 0-5-0 ZOMG Takedown pays 2x plain (58.0 Collide lost the BloonWorthMutator, GiveCashOnPop instead); port the plan behind RRBTD6_NO_TAKEDOWN58, monkeybuccaneer_050_ab_mk must MATCH, bucc / mk_ab / mk_up must not drop.
- [x] [read] DONE 2026-12-03 (93 names, 57 match, 36 differ in 9 groups: Rosalia 19, Totem 6, DanD leak 2, Ice 3, sub paragon, Brickell l11; 58-leads.md "sweep D"): 58.0 sweep D: lives (36), maptowers (13), hero_levels (13), mk_sub (12), mk_hero (11), mk_t5 (10), mk_t4 (9), hero_maps2 (9), mk_combo (7), mk_up (6): same as sweep A.
- [x] [read] DONE 2026-12-04 (base follows the pistol's transform only, UpdatePositionFromParent is a per-frame process; stale read at T+122 needs window+2, plan P-BASESTALE at the end of heroes.md): Brickell l11 rt 1951 (hero_levels/brickell_l11_r60, heroes.md ~line 27): read who calls TransformBehavior.UpdatePositionFromParent (@0x181371d20, tools/il2cpp/xrefs.py) and how ChurchillBaseRotation follows the mine attack's aim; write a port plan in heroes.md + a [research] chunk. Notes only.
- [ ] [research] P-BASESTALE (heroes.md end, "READ 2026-12-04" item 6): game.rs base_rotation_step ~23662 `now <= offset_aim_until + 2` behind RRBTD6_NO_BASESTALE; brickell_l11_r60 must MATCH, compare.sh brickell hero_levels + --root brickell must not drop.
- [ ] [research] Take the first family in 58-leads.md written by a sweep chunk that has no PORTED/FIXED mark, find the rule in the decompile, port it behind a RRBTD6_NO_<NAME> flag, run the affected sets with RRBTD6_BASELINE (compare.sh), mark it PORTED with the before/after counts.
- [x] [mods] DONE 2026-12-03 (Group start_frames/end_frames + importer fallback; HGV and TLE now import, modes 12/12; mods-import.md end) Frame-exact round group timing (HGV 15078 to 15888 frames, TLE 144 to 714.0000610351562): `round_group` / `_seconds_for` find no f32
      seconds for some frame values (~4% below 1200 frames; mods set frames directly). Plan in mods-import.md: decide from game.rs ~8990
      (`span_of`, VERIFIED-DISASM) whether `data::Group` can take optional exact frame fields (serde default, no change for vanilla),
      emit them only when no seconds fit, compare.sh on a round-heavy set must not change; then re-run the real HGV / TLE import.
- [x] [mods] DONE 2026-12-03 (hero families import via `RRBTD6_EXTRA_HEROES`; HKF 113 edits, all 41: 40 import, VXM left; Rust real-mod tests pass; mods-import.md end) HKF importer (hero Quincy family): the four importer steps listed in mods-import.md "hero copies" (level ids with the " " separator,
      HeroModel records, RRBTD6_EXTRA_TOWERS hero block + heroes entry, per-level UpgradeModel rename); test with unit data, real import if it passes.
- [ ] [mods] VXM (ApplyModModel): implement the plan in modes-and-knowledge.md ("mod-visible Monkey Knowledge") only if it can stay behind the
      mod path (no change to baked game_mk.json runs); otherwise write what blocks it in mods-import.md and tick.
- [x] 2026-12-09 Mermonkey cash (mermonkey_320) SOLVED: P-FREEZEDUP (a freeze without cascadeMutators re-added is a second
      TimedMutator; +14 Silas hero_levels). Needs `tools/rec/patch_freeze_refresh.py` on built data. Ice x5x: the pulse is
      global in 58.2 (P-PULSELINK removed 2026-12-09, Dec 2 ice recordings re-recorded), 58-leads 6d. Dartling x5x already 27/27.
- [ ] [read] 58.0 family diagnosis (research/sim/58-leads.md families 4-9: Dartling x5x/150/250, Mermonkey cash, Ice x5x,
      Village std 003-005, cash-off-by-a-few, Brickell l11): one family per run, on the 58.0 recordings and the promoted
      58.0 data; run `sh tools/rec/compare.sh --one <rec>` at the first diff, read the 58.0 decompile of the method that
      differs, and write a port plan in 58-leads.md + a [research] chunk. Only 58.0 recordings (dated 2026-12-01+):
      leads seen only on older (57.4) recordings are out of scope for now.
- [x] [research] DONE 2026-12-03 (ported; dartling root 6/6, bomb 1/1, remaining diffs are 57.4 recordings; 58-leads.md end) 58.0 untagged CollideExtraPierceReduction = cost 1 (58-leads.md "Family 4 SOLVED"; verified 6/6 on a patched side tree): set `pierce_cost` to 1.0 in build_game_data.py ~1647 + regenerate game.json, re-run compare.sh dartling bomb.
- [~] SUPERSEDED by the Rosalia map family chunk above (P-ROSAJUMP58 and P-ROSABOOST58 had no effect): [research] (P-ROSAJUMP58 tried 2026-12-03: no effect, see 58-leads.md end; start from compare.sh --one at the first diff) 58.0 lead family 1, Rosalia (research/sim/58-leads.md, 31 recordings, P ~419-489 / S ~425-515): find the missing rule (decompile first), port if backed.
- [x] [research] DONE 2026-12-03 (ported ab3bfe26, village_std 4/4, full Mac regression: 6 newly match, none differ) P-TOWN58 (58-leads.md "Family 7 SOLVED", village_00x_std): Monkey Town = extra AddCash n layers x income x 0.5 per hit, no mutator; port the 4-step plan behind RRBTD6_NO_TOWN58, compare.sh village village_std must stay 8/8.
- [ ] [research] 58.0 lead families 2-3 (Skywarden root recordings, DanD hero maps), one per run, re-listed with the promoted data first (58-leads.md).
- [x] [research] DONE 2026-12-02 (no port: game's plane is OFF-path for one frame at 401, clone t is right; trigger unknown, notes in open-issues.md after the rt 401 plan): monkeyace_040_ab_mk rt 401.
- [x] [read] DONE 2026-12-02 (+0x8f8 = GetName, +0x9e8 = RecalculatePathSpeed which no subclass overrides, so the rt 401 off-path can only come from FindCurrSupplier; Ability.Activate has no UpdatedModel call; notes in open-issues.md after the rt 401 plan): PathSupplier vtable slots +0x8f8 / +0x9e8.
- [x] [read] DONE 2026-12-02 (UpdatedModel only follows a mutator change and cannot re-pick the plane, ruled out; notes in open-issues.md after the rt 401 note; xrefs.py needs installed-build VAs): monkeyace MK rt 401: use `python tools/il2cpp/xrefs.py` to find the callers of Tower.UpdatedModel / UpdateTargetType (@0x180c1a0d0 / 0x180c19880) and say whether any runs for an MK Ace ability at rt ~400 (open-issues.md rt 401 note); notes only.
- [x] [read] DONE 2026-12-02 (shared list is layerIds, passed on only by CreateSplit; clone model matches, family membership/+0x90 init unread; plan in open-issues.md rt 2685 lead, new [research] chunk below): map_quad_dand_l10_r40 rt 2685 LightningProj family layers.
- [ ] [research] map_quad_dand_l10_r40 rt 2685: per open-issues.md plan, print lt_group of the bolts around 2681-2683 vs the game's LG lines; fix family assignment only if decompile-backed (read Lightning ctor/Clone first).
- [ ] [research] Trojan zeroing additionalCash (BloonWorthMutator.Mutate, open in current-notes.md): finish the
      decompile read of what the Trojan does to a tagged bloon's additionalCash, check the clone, port if backed.
- [x] [read] DONE 2026-12-02 (read in current-notes.md; filter ref unread, data not local; scenarios via tools/rec/gen_silas_freeze.py): Silas L5+ freeze x1.5 (FreezeDurationSupport, current-notes.md): read which freeze models and
      filters it hits (filters $ref 64967.., decompile @0x181060730), then add the Silas + freeze-tower scenarios to
      tools/rec/gen_state_scenarios.py so the batch records them. Do not port without the recording.
- [~] PARKED (57.4 recording or needs the real game: skip, only revive if the same diff shows on a 58.0 recording): [research] open-issues.md "OPEN one-frame differences" (~line 185): take the first lead not marked FIXED/SOLVED,
      read the decompile for it, compare with `sh tools/rec/compare.sh <set>` on existing recordings, port only a
      decompile-backed fix (HYPOTHESIS P-NAME tag), note the result there. One lead per run.
- [ ] [research] open-issues.md: OPEN long_mixed_r1 rt 61 (Paragon purchase, projectile 1651): read + fix as above.
- [x] [read] DONE 2026-12-02 (no decompiled hold path; plan in open-issues.md next to the rt 158 lead: check the recording's step lengths first): long_imp_r81 rt 158 Adora bolt 2480.
- [ ] [research] long_imp_r81 rt 158: from the recording's bolt 2480 step lengths at 154-159 find whether the process order or a double move on the 157 repeat-collide frame explains the hold (plan in open-issues.md), port if decompile-backed.
- [x] [read] DONE 2026-12-02 (already SOLVED 2026-11-30/12-01, etienne_l20_r80 MATCH, see open-issues.md ~line 477): etienne_l20_r80 rt 1308.
- [x] [read] DONE 2026-12-02 (sniper_paragon_mk already SOLVED P-PASSBORNSKIP; dand_l10_mk: Simulation extraShield (+0x278) found in TakeDamage, port plan in open-issues.md after the "extra shield point" lead): dand_l10_mk rt 3062 / sniper_paragon_mk rt 593.
- [x] [read] DONE 2026-12-02 (druid_400_mk rt 3571 same-cell order: CollisionGrid<T> has no decompile (generic, va null); notes in open-issues.md after the rt 3571 lead): BloonGrid query order.
- [x] [read] DONE 2026-12-02 (no static VA anywhere; only a run-time SimRecorder probe finds them, plan in open-issues.md after the rt 3571 lead, new [research] chunk below): CollisionGrid<Bloon> generic-instance VA.
- [~] PARKED (57.4 recording or needs the real game: skip, only revive if the same diff shows on a 58.0 recording): [research] SimRecorder.cs ~1110: extend the getinline_movenext probe to print the BloonGrid class's Add/Remove/Query/GetInRange VAs (needs one real-game launch, warn owner), then decompile them and write the bucket order (open-issues.md rt 3571).
- [x] [read] DONE 2026-12-02 (combo4 lead stale: recording re-recorded for 58.0; combo3: clone rotates the sentry's eject markers 11.1 deg past the shot direction D, plan in open-issues.md ~line 371, new [research] chunk below): combo3_engineer_sniper_mk rt 1760 and combo4_beast_mermonkey_mk rt 1404.
- [~] PARKED (57.4 recording or needs the real game: skip, only revive if the same diff shows on a 58.0 recording): [research] combo3_engineer_sniper_mk rt 1760: per open-issues.md plan, print the clone's DBGAIM EM for sentry 9774 and make the eject rotation the throw's aim direction if decompile/recording-backed.
- [x] [read] DONE 2026-12-02 (Chilled shard targeting read, clone lacks the camo/boss/+0x93 filter and uses distance not bracket order; plan in open-issues.md after the combo4_dartling_sky rt 919 lead): combo4_dartling_sky rt 919 IceShrapnel extra shard.
- [ ] [research] combo4_dartling_sky rt 919: per open-issues.md plan, print the clone's shard candidates (kind, camo, distance) and add the decompile-backed filter to the shard target list in game.rs ~32140.
- [x] [read] DONE 2026-12-02 (rules in open-issues.md after the combo4_dartling_sky rt 919 lead: brackets sorted by segment point distance, no per-bloon distance test, camo NOT skipped for shards; new [research] chunk below): CompareBracketClose @0x180fc9650 / BloonManager.GetTargets bracket order.
- [ ] [research] combo4_dartling_sky shard bracket walk: port the plan in open-issues.md (Close bracket walk collecting `count` bloons for Chilled shards, P-SHARDBRACKET); supersedes the camo-filter wording of the rt 919 chunk above.
- [ ] [research] extraShield: find which decompiled method writes Simulation +0x278 (extraShield), model it in the leak path as written in open-issues.md (dand_l10_mk extra shield), behind RRBTD6_NO_EXTRASHIELD; compare `lives` and dand sets.
- [x] [mods] DONE 2026-12-02 (7 of 8 family mods import via `tower` edit + Sets; HKF hero family refused; displayName/portrait unused, not run in the game; mods-import.md "eighth run") TowerFamily importer (plan in mods-import.md "seventh run": targets/rules use BASE guids, no mask needed; clone tower `<rootId>_<sourceId>` + its `modifiers` rules run on the clone only, per-tower guid scope; then bundle ops portrait/cost/displayName; data in ../rrbtd6_58/local_extracted).
- [x] [mods] DONE 2026-12-02 (analysis only, split into the line above): TowerFamily: implement the guid/rename rules written in research/mods-import.md in the importer (skip and
      note it if Identity.Counted / byte order is still unresolved); tests: `sh tools/check.sh --only official_mods`.
- [x] [mods] DONE 2026-12-02 (ran against ../rrbtd6_58/local_extracted: 30/41 import, round Remove fixed for GSP/TLF; TLE is an unrepresentable f32; details in mods-import.md "sixth run"): Re-run the real import of the official mods in research/realmods (UEV, HGE, CRY, AMT, VUA, TLE) with
      the new roots and round sets, fix refusals that are importer gaps, note the rest in research/mods-import.md.
- [x] [mods] DONE 2026-12-02 (ignored test imported_official_mods_compile_and_their_towers_play; 37/37 real imports load after raising the 256-edit cap and clamping a negative RandomEmission count; mods-import.md last section): feed every imported real mod through Manifest::parse + compile + 120 frames.
- [x] [mods] DONE 2026-12-02 (new ignored test imported_official_mods_towers_fire_at_bloons: all 31 added towers place, 26 fire, 5 silent for non-mod reasons; mods-import.md last section) Family copies in play: extend that test (or a sibling) to place each added tower (`debug_spawn`/place API in game.rs) against a bloon wave and check it fires; fix importer/data gaps found.
- [x] [mods] DONE 2026-12-02 (all five kinds loop a signed count; exporter clamps to 0 and game.rs no longer forces one shot; mods-import.md last section): Negative / zero `count` in the other emission kinds (Parallel, RandomArc, Arc, EmissionWithOffsets): read each Emit in research/dumps/decomp, clamp in build_game_data.py only where the decompile says "no shots".
- [x] [mods] DONE 2026-12-02 (analysis only, not contained: only Mode.round_set selects a set, the game picks one via the challenge's roundSets; HGV stays refused; mods-import.md last section): HGV (round set made from DefaultRoundSet).
- [x] [mods] DONE 2026-12-02 (Challenge.round_sets + apply_mode, test passes; steps 2-3 of HGV remain, mods-import.md last section): Challenge `round_sets` (names) applied in game/challenge.rs apply_mode like DailyChallengeModel.PreApplyDC (mods-import.md HGV section), with a unit test; no UI, no importer change.
- [ ] [research] Bloonscrapper HoverMovement (tiers 003-005): port the rules now in research/towers/bloonscrapper.md
      behind RRBTD6_SCRAPPER (HYPOTHESIS tag); verify with `compare.sh` on the scrapper sets with RRBTD6_BASELINE.
- [ ] [research] Port the Adora long_imp_r81 rt 158, etienne_l20_r80, dand_l10_mk extraShield and Lightning
      sharedCollidedWith plans from open-issues.md (one per run, oldest first), each verified against a baseline.
- [ ] [research] Run `cargo test -j 2 -p btd6-game` and `sh tools/check.sh`; fix real failures that are not the 2 known
      Mac-only ones; add unit tests for sim rules that have none (one tower family per run).
- [x] [mods] DONE 2026-12-02 (41 realmods: 33 pass check(), 8 refused, all TowerFamily; singleton-op refusals now one line per type; tools/assets/mod_refusals.py; details in research/mods-import.md) Importer robustness: feed every mod in research/realmods through the validator, list each refusal by
      reason in research/mods-import.md, and fix the importer-side ones with tests (skip refusals that need new sim code).
- [x] [mods] DONE 2026-12-02 (plain_reason/plain_reasons in mod_browser.rs: tower-family wording, dedupe, cap 8; mod_browser tests pass; TowerFamily + real-import chunks above stay blocked, see mods-import.md): In-game mod browser / mods catalogue (docs/dev/research/mods-import.md): find gaps in what the importer
      reports to the user (clear refusal messages), improve them with tests.
- [x] [read] DONE 2026-12-02 (PathManager.targets filing + GetGlobalBest rules read, port plan P-GLOBALBEST in open-issues.md after the churchill_l10_mk rt 1307 lead): churchill_l10_mk rt 1307 PathManager.Process / FindGlobalBest.
- [x] [read] DONE 2026-12-02 (sim.process is a LockList in creation order, PathManager runs first of all, +0x778 = Bloon.IsInvulnerable, +0x218 = nonTargetable; notes in open-issues.md after the P-GLOBALBEST plan): Process-list order: find what appends root objects (Map root, towers, bloons) to Simulation +0x138 (decomp, `grep -rl "0x138).*// process"`, RootObject/Entity init, methods-all.jsonl) and say if PathManager.Process runs before the towers' Process in a frame; also name the Bloon vtable +0x778 virtual and the +0x218 flag (FindBestBloon skip gates); notes in open-issues.md after the P-GLOBALBEST plan.
- [x] [read] DONE 2026-12-02 (rules in open-issues.md after the rt 1308 lead: re-picks every frame, Close from the parent if useParentForClose, clone already matches; no port needed) etienne_l20_r80 rt 1308: PursuitSettingCustom / PursuitSetting GetTarget for Close (decomp/PursuitSetting*): from which point and how often the Close pursuit re-picks; write the rules next to the rt 1308 lead in open-issues.md (~line 734+).
- [~] PARKED (57.4 recording or needs the real game: skip, only revive if the same diff shows on a 58.0 recording): [research] P-GLOBALBEST: port the plan in open-issues.md (churchill_l10_mk rt 1307 lead): base-rotation test = frame-start First bloon still alive, behind RRBTD6_NO_GLOBALBEST; compare churchill brickell paragon mk_up geraldo with RRBTD6_BASELINE.
- [x] [read] DONE 2026-12-02 (EmitIceShrapnel read to the end: the hit bloon is NOT excluded from the shard targets, only added to each shard's collided layer list; plan update after the P-SHARDBRACKET plan in open-issues.md): EmitIceShrapnel past the line-237 tail.
- [x] [read] DONE 2026-12-02 (58.0 ctor/Initialise/Process/CreateSplit never create +0x90, only CreateSplit shares it, clone lt_group already matches; the Lightning decomps @180cc.. are 57.4, 58.0 ones @180fe9..; notes after the rt 2685 lead in open-issues.md; next step is the existing [research] rt 2685 chunk) Lightning +0x90 sharedCollidedWith initialisation: decompile `Lightning::.ctor` / `ProjectileBehavior::Clone` (`python tools/il2cpp/decompile.py <Type::Method>`), say where the list is created and whether a bolt made by CreateProjectileOnContact / OnExhaust shares it; write it next to the map_quad_dand_l10_r40 rt 2685 lead in open-issues.md (~line 316).
- [x] [read] DONE 2026-12-02 (answer already in open-issues.md ~272-286: UpdatedModel is vtable slot 20 called by Mutable.ApplyMutation, ability path cannot reach it, ruled out) Tower.UpdatedModel @0x180c1a0d0 callers: find (decompile.py, methods-all.jsonl xrefs) whether the MK ability path (Ability.Activate / knowledge re-apply) ends in UpdatedModel / UpdateTargetType; answer the monkeyace_040_ab_mk rt 400 lead in open-issues.md (~line 267).
- [x] [read] DONE 2026-12-02 (one Emit per throw, both offsets share one rot = AirUnit.Rotation via FireFromAirUnit; no port, lead stays stale; notes in open-issues.md after the helipilot rt 3585 lead) helipilot_040_ab_mk rt 3585: decompile the unread FUN_1824b5050 / +0x60 chain of the heli weapon Emit (open-issues.md ~line 357) and say whether the game emits twice per throw; notes only.
- [ ] [research] P-SHARDBRACKET addendum: the walk must keep the hit bloon as a candidate (open-issues.md note after the P-SHARDBRACKET plan); fold into the shard bracket walk chunk above.
- [x] [read] DONE 2026-12-02 (filter is ShrapnelFilter, it EXCLUDES the hit bloon, +0x93 = isImmuneToSlow; CORRECTION in open-issues.md after the P-SHARDBRACKET addendum): Chilled shard filter: which delegate EmitIceShrapnel passes, what BloonModel +0x93 is.
- [ ] [research] Chilled shard filter: the P-SHARDBRACKET addendum above is VOID (the hit bloon is excluded); port the walk per the open-issues.md CORRECTION (candidates: not isImmuneToSlow, not tags 0x1000/0x8000, camo skip, bracket order) and read `is_immune_to_slow` from engine data.
- [ ] [research] P-SILASFREEZEDUR: port per current-notes.md (Silas L5+ FreezeDurationSupport: x1.5 on every FreezeModel lifespan of towers with a Freeze/Chilled-named behaviour descendant; not Glue/Village), behind RRBTD6_NO_SILASFREEZEDUR; tools/mod/scenarios/silasfreeze_* before/after, no recording exists so mark HYPOTHESIS-free only as VERIFIED-DECOMP @0x181060730/@0x180e2bca0.
- [x] [read] DONE 2026-12-02 (filter = FilterTowerBehaviorModel name-substring Freeze/ChilledModel over GetDescendants; owners Ice/Druid/Mermonkey/Corvus/Skywarden, not Glue; notes in current-notes.md, tools/rec/silas_freeze_towers.py + dump_ref.py, 5 new scenarios) FreezeDurationSupport (current-notes.md ~138): `python tools/il2cpp/methods_of.py FreezeDurationSupport`, decompile Initialise/Mutate, find the tower/upgrade that grants it (grep the decoded models) and the filter it applies; notes only, then a gen_state_scenarios.py scenario list if a tower is found.
- [x] [read] DONE 2026-12-02 (Counted/byte order were already resolved; RewriteStrings = exact-match on every instance string field + string[], not List<string>, skips childDependants; notes at the end of mods-import.md) mods-import.md ~78: decompile `Identity.Counted` and `FUN_181390a70` (byte order of the guid XOR) and which string fields RewriteStrings covers; write the answer there, notes only.
- [x] [read] DONE 2026-12-02 (not knowledge: the acid's due tick lands on its expiry frame, so DamageOverTime.OnDestroy ticks it before the move; plan P-DOTEXPIRYTICK in current-notes.md after the KNOWLEDGE SUBSETS alchemist lead): alchemist_400_mks2 rt 2679.
- [~] PARKED (57.4 recording or needs the real game: skip, only revive if the same diff shows on a 58.0 recording): [research] P-DOTEXPIRYTICK: port the plan in current-notes.md (alchemist_400_mks2 rt 2679: a Dot due on its mutator's expiry frame ticks before the bloon moves, via exit_ticks), behind RRBTD6_NO_DOTEXPIRYTICK; compare alch glue ice druid boomerang bucc mk_sub with RRBTD6_BASELINE.
- [x] [read] DONE 2026-12-02 (stale: re-recorded on 58.0, rt 61 matches now; Target.get_IsValid is false once destroyed and the clone already models the process-order cases; notes after the rt 61 lead in open-issues.md; new first diff rt 112 in the [research] chunk below) long_mixed_r1 rt 61 (open-issues.md ~723): is a bloon popped in an earlier collide pass still a valid Target (Target.get_IsValid / Bloon.IsDestroyed timing) for older tracking shots (Adora) in the next frame's Process? Notes + port plan only.
- [ ] [research] long_mixed_r1 (58.0 recording) first position diff rt 112: ring of 8 far projectiles ~1 unit off (open-issues.md after the rt 61 note); find which tower makes them (`compare.sh --one long_mixed_r1.rec`, 2.8 GB, slow), then the pierce diff at rt 389.
- [x] [read] DONE 2026-12-02 (not a knowledge item: the clone's Vagrant zone drops a bloon the same step's fire destroyed, game keeps it, n 0 vs 1 -> 50 vs 49 frames; plan P-VAGRANTZONE in current-notes.md KNOWLEDGE SUBSETS, new [research] chunk below): desperado_004_mks5 rt 2091.
- [x] [research] DONE 2026-12-07 (MATCHES; each attack's Vagrant zones process as the attack ends, Zoned<T> decompiled, see current-notes.md): desperado_004_mks5 P-VAGRANTZONE: port the plan in current-notes.md (Vagrant zone_in from a pre-fire bloon snapshot, game.rs ~24676 / ~28688, RRBTD6_NO_VAGRANTZONE); verify mk_sub + desperado sets with RRBTD6_BASELINE.

## Now (top = next)
- [x] [ui] 2026-12-09 on branch claude/social-mods-ui-740356 (DEVIATIONS 7 + 14 "Social screen as the game's"): home Mods button opens RustTD6's own mods screen (RustTD6 mods only); Social = full PlaySocialScreen (empty/inert panels listed there); Play/Create open the Mods page on the Content Browser / Creator Hub (Browser::set_entry), Mod Manager popup from map select lists both kinds (BTD6 mods / RustTD6 mods lines). Not seen rendered (launch refused): check the Social layout. Content Browser Maps tab (2026-12-09): the game's map card (ContentBrowserMapPanel), per-card NK map data + preview through card_info.rs (one request at a time, 8 s timeout, 3 tries, RRBTD6_CARDLOG=1 logs to community_challenges/card_log.txt), a card click downloads the map then opens Difficulty/Modes on custommap-<code>.
- [x] [ui] DONE 2026-12-08 on branch claude/challenges-browser-5c3f4d (community_index.rs; COMMUNITY_MODS.md "Game side"; DEVIATIONS 7): Content Browser Challenges tab (chunked list, code search, NK Open Data rules on ChallengeRulesScreen, cached; Play solo with the rules), Mods tab on chunks (community.json no longer read). Left: stale remote/community.json on the branch (indexer side); setup needs menu_additions 11 for the challenge card. Was: Community challenges + chunked browser (2026-12-08): the mini PC indexer publishes mods/ and challenges/ per-sort chunks (96 records each: id, name, map, created, plays, upvotes; meta.json) on rusttd6-mods' community branch, 5,000 per sort, refreshed every run (~50 min). Game side to build: a Challenges tab that loads chunks as the player pages, play-by-code (rules live from data.ninjakiwi.com/btd6/challenges/challenge/<code>), and the Mods tab moved to chunks. The old single community.json (2.7 MB, read by the current game, client limit 4 MiB) can pass 4 MiB as mods grow (3 sorts x 5,000): move the game to chunks before then. Branch also carries a stale remote/community.json (2.2 MB) to drop. Trending not built (server day weights).
- [x] [research] DONE 2026-12-07 (P-ACIDINDEX: a splash pools by its potion's AcidPoolEmission index, not a shared count; no 58.x code change; 58-leads.md): 58.1 re-records: alch_032 / alch_205 / alch_502 newly DIFF (all bottom path 2 = Acid Pool; the clone pops one layer more: alch_205 rt 219 Pink vs Yellow, alch_032 rt 2150 Black vs 2 Pinks; their 57.x recordings matched) -> decompile 58.1 Acid Pool (AcidPool / its projectile + DamageModel) vs ours. beast_032: 3 position frames only (proj at rt 2256 off ~0.8).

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
2. Sim: 58.0 code re-read: most methods done 2026-12-02 and match the clone (per-method results and
   decompile addresses in `research/sim/current-notes.md`; add new results there, not here). Open from it:
   Silas L5+ x1.5 freeze duration (clone has none; needs a Silas + freeze-tower recording, then
   P-SILASFREEZEDUR); Monkey City also scales GiveCashOnPop; Trojan zeroing additionalCash; FlightBoost
   (confirm with a 58.0 Rosalia re-record). Still to read: methods whose calls changed in 58.0.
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
