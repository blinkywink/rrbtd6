# Owner requests

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

### Owner-reported (2026-12-09, lower priority; not forgotten)

1. DONE 2026-12-16 (size-modes.md; Settings > Extras, plus our size sliders in Advanced): BTD6's Extras: Big Bloons, Small Bloons, Big Monkeys, Small Monkeys (the game's own switches,
   client-side visual size only, no sim change). Port them exactly from the game's Extras menu (find the
   setting keys and the scale values in the decompile/settings dump), then the owner looks at how the
   switches fit RustTD6's settings UI before it ships.

### Owner-reported (2026-11-10, must be done exactly; not forgotten)
Owner's rule: nothing half done. Each fix must look and play exactly like the game (verify against
the game code / recordings), or it hides problems later.
- Monkey Village: the fire animation disappears, then reappears (visual).
  FIXED (2026-11-12): its VillageFire system (looping, max 1 particle, lifetime 1 s, 1 a second) went out for
  a cycle: particles.rs emitted before ageing the live particles, so the replacement was refused by the
  dying one at max 1 (and its count dropped). Emission now comes after the update, as in Unity. Not checked
  on screen; a test needs a GL context (EffectDef loads textures).
- Alchemist: buffs it gives other towers don't show their icon over those towers' heads.
  FIXED (2026-11-12): brews and Overclock add their mutators' indicators (AddAcidicMixture /
  AddBerserkerBrewToProjectileModel and OverclockModel ctors: buffLocsName / buffIconName, not stackable).
  DONE (2026-11-15): icon order. Not the mutator list: BuffIndicatorUi.Awake (@0x180a412f0) makes one
  icon per GameModel.buffIndicatorModels entry (99, keyed by FullName = iconName + buffName,
  @0x181118700) under buffsUi, and UpdatePlacedTowerBuffs (@0x180a43b60) only Shows the ones activeBuffs
  name (allBuffIcons TryGetValue), so icons sit in that list's order and a FullName missing from it isn't
  shown. Exported as game.json `buff_order`; Game::buff_icons sorts by it (test buff_icons_in_model_order).
  (For reference: Mutable.mutators is a SortedListLite<TimedMutator> by DESCENDING
  BehaviorMutator.priority (+0x34; SortMutators @0x180f373d0), and SortedInsert (@0x18014ca90) puts a new
  equal-priority one BEFORE the first equal element its binary search probes, not at the end.)
  UpdateBuffs (@0x180c186b0) order, READ 2026-11-16: (1) the tower's TimedMutators with a
  buffIndicator (done); (2) every Support in the game whose CanShowInactiveBuffIcon (slot 140) is true
  for this tower: an INACTIVE icon (canEventuallyBuff 1, canCurrentlyBuff 0); the base returns false,
  only MonkeySubParagonSupport overrides it (DONE: Game::buff_icons_shown step (2), test at
  "MonkeySubParagonSupport.CanShowInactiveBuffIcon"); (3) AddDiscountZoneBuffs
  (iterator MoveNext @0x180c2f200, READ): Tower +0x288 (a set of DiscountZone) cleared; for path
  0..2 with the tower's TowerModel.tiers[path], if get_owner (PlayerOwnerId +0xb8) == -1 (as
  decompiled; single player's owner IS -1: every recording's IN lines end in -1), not isParagon, not
  TowerManager.IsTowerPathTierLocked and not Tower.IsUpgradeBlocked: the set UnionWith
  Tower.FindDiscountZones(path) (MoveNext @0x180c30a00: TowerManager.GetZoneDiscount(towerModel,
  position, path, tier + 1, owner, the path's next upgrade name) -> its zones); then one ACTIVE query
  (canCurrentlyBuff 1) per zone with its TowerBehaviorBuffModel indicator. IsTowerPathTierLocked
  (@0x180c2c9f0): locked unless TowerModel.upgrades (+0xe0) has an upgrade on the path, then tier
  locks / TowerInventory (never here). DONE (2026-11-16): ported with GetZoneDiscount
  (@0x180c2bd90, Game::zone_discount): every DiscountZone (tower not IsSuspended) unless isGlobal
  needs DistanceSquared(zone tower, p) <= zone TowerModel.range^2 and, at d^2 <= 1.4e-45 (its own
  spot), affectSelf; for an upgrade (path >= 0) not 0 < tierCap < tier; tierMin <= tier;
  dontAffectOthersInCoop: same owner; upgradeId (if set) == the upgrade's name; towerBaseIdList
  holds the baseId. Grouped by stackName in TowerManager.discountStacks (a Dictionary kept for
  the game: `discount_keys` keeps its key order), each group Sorted by discountMultiplier
  (b__6_0 @0x180c32c90) then Reversed (List.Reverse @0x181c484a0), cut to its first zone's
  stackLimit; GetDiscountMultiplier (@0x180c29250) sums the kept multipliers in f32.
  GetTowerUpgradeCost (@0x180c2acc0): cost (or the override) -> TowerUpgradeLocks behaviours ->
  GetFreeUpgrade -> discount = zone + GetAreaDiscount (map area +0x48 per area model) +
  ComeOnEverybody (SimulationBehaviorDiscount) -> cost x (1 - discount) (0 when free); mode 13
  (and an artifact flag) extras; tower behaviour cost multipliers. DiscountZoneModel is now
  game.json tier `discount_zones` (no longer a "discount" support; that kind is only
  FreeUpgradeSupport, still a STAND-IN for GetFreeUpgrade). Village xx1 / xx2 icons
  (BuffIconVillagexx1 / xx2) and Sun Temple / hero ones come from the same zones. Test
  village_discount_zones. DONE (2026-11-17): GetFreeUpgrade (VERIFIED-DECOMP @0x180c294e0): any
  FreeUpgradeSupport whose tower's (mutated) TowerModel.range reaches the spot (DistanceSquared),
  upgradeTierLimit >= the tier and CheckBehavior (its filters) makes the upgrade free
  (Game::free_upgrade); GetTowerCost (@0x180c2a420) has none, so placing near a 4-x-x Village is no
  longer free (it was: the stand-in added it to every discount; test free_upgrades_not_free_placement).
  GetAreaDiscount and GetSimulationBehaviorDiscount (ComeOnEverybody) give 0: no map area model has
  a discount and no ComeOnEverybody model is in the game data. The final rounding (@0x180521800:
  half-to-even multiple of 5) was already game_cost. Mode 13 / artifact extras not here (no such mode). (4) every GenericTowerBehaviorBuff (only BuffIconSheriffGiddyUp, a
  hero), CashbackZone, SellIncreaseZone (none in the models), each via TestPlacementTowerBuff (slot
  137), added only when canCurrentlyBuff (+0x19); (5) AddOtherBuffs (iterator MoveNext
  @0x180c2f870, READ 2026-11-16): the tower's weapon behaviours (vfunc 0x958), ability behaviours
  and tower behaviours each yield their own GetBuffs(); overrides: BuffIconPerTowerInRange (Druid
  x-x-x with BuffIconDruidBananaFarm: GetBuffs MoveNext @0x180d11ab0 yields one query, active,
  availableBuffCount = the count of its zone list (behaviour +0x70, list +0xa8), nothing when 0;
  Filter @0x180d04d70: a Tower whose baseId is in towerIdFilter; GetTowerRange @0x180d04ef0:
  rangeOverride if > 0 else the tower's TowerModel.range), VagrantWeaponBehavior (Desperado
  BuffIconWanderer / Shotgun / Rifle), Overcharge (BuffIconOvercharge, ParagonOvercharge).
  DONE (2026-11-16): BuffIconPerTowerInRange (Druid x-4+-x; game.json tier `tower_count_icon`): its
  towerZone is a Zoned<Tower> (+0x70), counted live as Zoned<Bloon> tests (centre distance^2 <=
  range^2); the query's availableBuffCount is the count, and GroupStackableBuffs stores a new
  FullName with it (adds 1 only for queries with availableBuffCount 0; buff_icons now carries it).
  BuffIcon.Show (@0x180a41020): "x" + availableBuffCount when >= 1 (just the number with dontShowX,
  not modelled), else roundsRemaining for a timed one, else empty. Test druid_banana_farm_icon.
  READ (2026-11-16): VagrantWeaponBehavior.GetBuffs (MoveNext @0x180c97370): one query per Vagrant
  weapon with an indicator (BuffIconWanderer / Shotgun / Rifle, stackable false, max 0):
  n = max(0, Math.Round(noTowersRateBonus / towerRangeBonusReduction) - its tower zone's count)
  (0.45 / 0.09 = 5), availableBuffCount n, canCurrentlyBuff n > 0, canEventuallyBuff n == 0: the icon
  always shows, INACTIVE at 0 (BuffIcon.Show: inactiveObj instead of activeObj). DONE (2026-11-16):
  ported (weapon `vagrant_icon`, count from Tower.vagrant_zone / vagrant_counts; f32 ratio rounded
  half-to-even); Game::buff_icons_shown carries the stored query's canCurrentlyBuff and the HUD
  draws an inactive icon as BuffManager.prefab's BuffPrefab/Inactive: the Image 11.7 lower with
  the GrayscaleUI material (uitree::with_gray). Test vagrant_buff_icon. Not checked on screen.
  BuffPrefab also has TextMaxReached (red, same rect as Text): "x" + unavailableBuffCount when
  availableBuffCount is 0 and unavailable >= 1 (no clone query has unavailable counts yet).
  CLOSED (2026-11-16): Overcharge GetBuffs (MoveNext @0x180e65430: one active query, availableBuffCount = currentStack (+0x78), indicator from OverchargeModel.GetBuffIndicatorModel, when stacks > 0): the model's only OverchargeModel (mutationId ParagonOvercharge, BuffIconOvercharge) is referenced by no tower in the game data, so it never shows. OPEN: roundsRemaining text (TimedMutator +0x20 roundsRemaining; BuffIcon.Show shows it when availableBuffCount < 1): which mutators are added with roundsRemaining > 0 isn't found yet (Tower.AddMutator is virtual, 133 callers of AddMutatorIncludeSubTowers alone).
  BuffQuery: indicator +0, timedMutator +8, tower +0x10, canEventuallyBuff +0x18, canCurrentlyBuff
  +0x19, availableBuffCount +0x1c, unavailableBuffCount +0x20. GroupStackableBuffs: a stackable
  (+0x38) FullName adds 1 per query with availableBuffCount 0, up to maxStackSize (+0x3c).
  DONE (2026-11-16): Favored Trades' icon. CashbackZone.TestPlacementTowerBuff (@0x180d06500):
  nothing for a sub tower (TowerModel.isSubTower +0x100, exported as SubTowerSpec.is_sub) or a
  paragon (+0x12c); else canCurrentlyBuff = Vector2.DistanceSquared(zone tower, tower) <= zone
  TowerModel.range^2 (Tower.towerModel is the mutated model: Tower.UpdatedModel). The zone's own
  ship counts. BuffIconBuccaneerxx4 (maxStackSize 3) exported as tier `cashback.icon / buff_name /
  buff_max`; test favored_trades_buff_icon. Not checked on screen.
  DONE (2026-11-17): Ultraboost's permanent stack icon: OverclockPermanentMutator.ctor (@0x18128f440)
  gives the BehaviorMutator the model's child BuffIndicatorModel (GetBuffIndicatorModel @0x18128e560:
  BuffIconEngineerx5x / EngineerMonkeyOverclockUltra, stackable, max 10) and StackCount (@0x180a4a1c0)
  is its stacks: one query with availableBuffCount = stacks, "x" + n (overclock.permanent buff_icon /
  buff_name / buff_max, Tower.ultra_icon; test overclock_boosts_picked_tower). Not checked on screen.
  DONE (2026-11-17): roundsRemaining text. Every AddMutator* call site in GameAssembly (scanned: the
  roundsRemaining argument) passes -1 except passthroughs (Support / RangeSupport.AddMutator, the
  inputs, the save loader) and Geraldo's JarOfPickles / SharpeningStone / SeeInvisibilityPotion /
  Fertilizer Behavior.Activate (@0x180fa4700 ...): roundsRemaining = the model's rounds, their
  mutator's indicator (buffIconName, buffLocsName). Their icons are now queried and BuffIcon.Show's text
  (@0x180a41020: "x" + availableBuffCount when 1+, else roundsRemaining when above 0, else empty) is
  drawn from Tower.items' rounds left (buff_icons_shown's 4th field; test geraldo_shop_items). Not
  checked on screen. (3) and (5) were already done. DONE (2026-11-17) (2): MonkeySubParagonSupport.
  CanShowInactiveBuffIcon (VERIFIED-DECOMP @0x180d3ddc0): false while its tower's TargetType id
  (Tower +0xc8, Tower.SetTargetType) is "Submerged" (no TargetType in the data is: Submerge sets
  "Submerge"), else a MonkeySub or hero tower within the Navarch's TowerModel.range gets the inactive
  BuffIconMonkeySubParagon query after the tower's own (Game::buff_icons_shown; test
  sub_paragon_inactive_icon). Not checked on screen. The UpdateBuffs list is complete.
  PLAN (2026-11-12, read): the icons are Tower.activeBuffs (BuffQuery: buffIndicator, timedMutator, tower,
  canEventuallyBuff, canCurrentlyBuff, availableBuffCount, unavailableBuffCount), rebuilt by Tower.UpdateBuffs
  (@0x180c186b0): one per mutator on the tower whose BehaviorMutator has a buffIndicator (+0x40; with
  onlyShowBuffIfMutated (+0x41) only if WasModelMutated), availableBuffCount from the mutator's vfunc 0x188; then
  every tower's supporting behaviours (TowerBehaviorBuffModel.GetBuffIndicatorModel, range check vfunc 0x9f8)
  and AddDiscountZoneBuffs / AddOtherBuffs. BuffIndicatorUi.UpdatePlacedTowerBuffs (@0x180a43b60) groups them by
  BuffIndicatorModel.FullName (GroupStackableBuffs @0x180a42c00: the copy with the larger maxStackSize kept;
  a stackable one adds 1 per copy up to maxStackSize, or its unavailable counts) and BuffIcon.Show
  (@0x180a41020) shows "x" + count unless dontShowX, the inactive image when not canCurrentlyBuff. The clone's
  Game::buff_icons only sums supports (so one Village's x2): port activeBuffs from the mutators the clone
  applies (overclock, brews, village...), with BuffIndicatorModel exported per mutator.
- Monkey Village 3xx / 4xx / 5xx buffs (and MIB) show a stack count (2x) with only one village;
  these buffs don't stack in the game.
  FIXED (2026-11-12): Game::buff_icons groups as BuffIndicatorUi.GroupStackableBuffs: one icon per FullName
  (iconName + buffName), counted only when stackable (maxStackSize > 1, BuffIndicatorModel.ctor
  @0x181118650), "x" + n from BuffIcon.Show; the Village's three Primary Training supports share one icon and
  maxStackSize 0, so no count. Supports export buff_name / buff_max.
- Monkey Village middle-path ability: no buff icons or animations shown, and it may not actually
  raise attack speed as the game does.
  CHECKED (2026-11-12): the rate is right: village_040 / 050 (scenario ability at 120 with a Dart beside it)
  match frame for frame, throws included. Its buff icon (CallToArmsBuff, BuffIconVillagex4x) and the cast
  effect (CallToArms prefab) are exported and shown; between rounds it can be used (canActivateBetweenRounds).
- Monkey Village bottom path: the 5th tier must only be buyable with a Banana Farm in range; its cost
  depends on the farms in range, and it absorbs them. Implement exactly. All of the bottom path's
  extra money effects must work exactly.
  DONE (2026-11-12): MonkeyopolisUpgradeCost (IsUpgradeBlocked @0x180d48d60, GetUpgradeCost @0x180d489a0):
  on its path the 0-0-5 needs a same-owner Banana Farm below tier 5 in range (squared distance < range^2,
  GetTowersInRange <..>d__31.MoveNext @0x180c31d90) and costs costPerFarm (5000) per farm in place of the
  model's cost, before the discounts; the button shows MonkeyVillageRequirement ("Requires Banana Farm",
  UpgradeButton.UpdateSpecialLockUI @0x180b9bca0). Monkeyopolis.Process (@0x180d49350), in the tower's
  turn: every such farm in max(rangeBeforeUpgrade, range) is destroyed without refund, its (int) worth added
  to the village's; crates = max(total / 2000, 1); crate cash (crates x 200 + 1000) / 10 (EmissionMutator).
  DONE (2026-11-18, set village_std, see Now): Commerce discount, Monkey Town / City income, Monkeyopolis cost, all cash-exact.
  (Old:) the bottom path's other money effects (Monkey Commerce discount, Monkey Town / City income) are
  still to check one by one. FOUND: Monkey Town's CashIncrease (OnBloonDamaged @0x180d05d80) puts its
  mutator on every bloon the buffed tower damages (Bloon vtable +0x2a8 AddMutator, while it has health);
  the clone instead pays the buffed tower's own pops x multiplier (game.rs "Monkey Town (CashIncreaseModel)").
  RESOLVED (2026-11-12): the mutator (BloonWorthMutator @0x180d03a30: DistributeCashModel multiplier + (m-1))
  isn't dontRemoveOnBloonDegrade, so it is gone before the next DistributeCash.PostDegrade (@0x180fea0e0:
  cash x incomeMultForRound x multiplier + additive, x sim modifier) reads the model: recording village_003's
  F cash, every pop pays $1 (Dart 816 degrades Black 752 at rt 2804, its next pop at 2989 pays $1). The clone
  no longer pays Monkey Town's tower pops x1.5. Tool: RRBTD6_REC_CASH=1 with --one prints the clone's cash per
  recorded frame (DBGAIM CASH rt cash) to set against the F lines; village_002 / 003 / 004 / 005 match except
  the round-end bonus the harness doesn't pay. CHIMPS has no Village income (crates, Monkey City), so those
  need a non-CHIMPS recording to check.
- Banana Farm: picking up bananas should play a sound.
  CHECKED (2026-11-12): the game plays none. A pickup sound only comes from CreateSoundOnPickupModel (54 in the
  model data, on Collectables), and no Banana Farm cash projectile has one; Pickup.Process (@0x180ccf400) only
  calls the projectile's Pickup, Cash.Pickup (@0x180c99510) adds cash and CreateTextEffect (CashUp), and neither
  Simulation.AddCash, CashDisplay, nor the Banana / BananaCrate / CashUp prefabs (no AudioSource or sound
  script) play anything. The clone already plays CreateSoundOnPickupModel where it exists (pickup_sounds).
  If the owner hears one in the real game, record it (SimRecorder) to find its source.
- Engineer: the ability does nothing. FIXED (2026-11-12): Overclock / Ultraboost (and Take Aim, Darkshift, Mega
  Mine...) have AbilityModel.canActivateBetweenRounds, which Ability.IsReady (@0x180df9e80) honours; the clone
  refused every targeted ability between rounds (`Ability::between_rounds`, `Game::ability_ready`). Targets per
  TapTowerAbilityBehavior.IsBanned (@0x180e5dcb0, `Tier::tap_banned` / `tap_beasts`, the user itself allowed);
  duration (int)(lifespanFrames x tierBasedDurationMultiplier[min(tier, n-1)], a hero's last). OverclockInput:
  "Select a Monkey" helper message (GameMessageManager / HintMessage slide, helper_message.rs), the
  OverclockTowerMarker / TakeAimTowerMarker on every valid tower, a banned tower only shows InvalidTarget and the
  mode stays, empty ground does nothing; Enter/ExitCustomMode keep and restore the selection and show the cancel
  button. The pulse (initialEffect) and the buff display (OverclockBuff / UltraBoostBuff / TakeAimBuffedFx) play.
  DONE (commit 76c51f4): TakeAim.Activate's Tower.AddMutatorIncludeSubTowers (@0x180e5cf10) reaches child towers
  (`include_subs`). DONE (2026-11-16): the point inputs' helper texts: RepositionTowerInput / RedeployInput.GetHelperMessage (@0x180a3ee30) return their CIData's helperMsg, Darkshift.GetCustomInputData (@0x180e21b30) / Redeploy (@0x180e522c0) set it to the model's helperMessageLocsKey (DarkKnightDarkshift x-x-3, DarkChampionDarkshift x-x-4/5, "Heli Pilot Redeploy Message"; exported as darkshift.helper); DeployInput (@0x180a59b20) reads DeployCIData.helperMsg, which PlaceProjectileAt (@0x180e4dcf0, Mega Mine) sets to "MortarMessage". Texts' "{INPUT_TYPE}" is LocsTextReplacer's (Main.<LoadLocs>d__32 @0x1805007a0): GetText("Click") on PC (menus::load_loc; INFERRED "Tap" on mobile). Test point_ability_helpers. Not checked on screen. Still OPEN: the buff icon over the tower (BuffManager,
  buffIconName) as for the Alchemist item below.
- Sandbox: clicks on its menus still reach the menu behind (the bloon menu overlays the monkey
  purchase menu); nothing behind it should be clickable anywhere (the top area already blocks).
  FIXED (2026-11-12): while the cursor is over the open sandbox bloon menu or the Powers menu, Hud::draw sets
  uitree::block_input for everything handled before them (shop buttons, Go, TSM, Geraldo shop); map input was
  already blocked (Hud::blocks). Not checked on screen.
- Beast Handler: on upgrade, the beast sub-tower (e.g. the T-Rex) jumps around; it should stay where it
  was and upgrade in place. Each beast's target location must be settable exactly as in the game.
  FIXED (2026-11-12): BeastHandlerLeash.UpdatedModel (@0x180d02300) keeps the leashed pet (same tower: spot,
  id, process order) and UpdateRootModel gives it the new pet model, slots swapped by baseId; only an empty
  slot gets a new pet. sync_pets now rebuilds a kept pet in place (test beast_pet_stays_on_upgrade).
  DONE (2026-11-16): the move buttons (Game::pet_move_state / pet_move_ok / move_pet, hud MovePet,
  main.rs pet_pick; test beast_pet_move). Ported from the research below: CanMovePet (pet `can_move`),
  the 120-frame cooldown and its fill (timesOfLastMoves from -999999999, Simulation.time), the point's
  validity (pet areas without 4 / 6, the handler's range), the pet turned when rotateWhenMoved (pet
  `rotate_moved`: Microraptor), placed there, the handler turned to it (RotateToLeashedTower @0x180d00ae0,
  leash `leash_rotate`), OnPlace's PlacementEffect. STAND-IN (merges themselves are done, above; a move point may be in a contributor's range): the handler's
  moveAnimationState clip, and co-op (no pet move action) aren't done; not checked on screen.
  RESEARCHED (2026-11-16). Move flow, VERIFIED-DECOMP:
  TSMThemeBeastHandler.CanMovePet (@0x180b8d110): the slot's pet model has BeastHandlerPetModel (TypeInfo slot
  0x184f66a10) with canMove (+0x34) and a live pet of that def. The button is TSM key "MoveButton" /
  "MoveButtonSecond"; UpdateFromSimInfo (@0x180b8d9b0) reads sim info (lastMove1 +0x10, lastMove2 +0x14, now
  +0x18): interactable when now - last > 119, else the cooldownFade image shows with fill 1 - (now - last) / 120
  (constant @0x183e4ff80 = 120.0f, VERIFIED). BeastHandlerLeash.GetTowerBehaviorCustomInputData (@0x180cfc930) for
  Move: none if the slot has no pet or the pet is destroyed (+0x21); a DeployCIData: helperMsg "Select Point In
  Range", towerId = handler id, towerModelToDeploy = a copy of the pet's TowerModel with areaTypes 4 and 6
  removed, withinBaseTowerId "BeastHandler", withinBaseTowerPath = the pet behaviour's +0x2c,
  withinCircleIntersectRange = the handler TowerModel.range, towerPos = the handler's position,
  useBeastHandlerContribution true (DeployCIData.ctor @0x18119e210 defaults: withinRange -1, tier -1, path -1, circle -1; the pet sets path only). Merge
  keys "MergeButton" / "MergeButtonSecond" list the towers IsTowerValidForMerge accepts. ApplyCustomInputData
  (@0x180cfa7d0), Move: pet = leashedTower (+0x80) or leashedTowerSecond (+0x88), skipped if destroyed; if the pet
  behaviour's +0x35 (rotate flag) the pet is turned to face the new point (RotateTower((angle - current) x
  constant)); then its Z = Map.GetTerrainHeight(point), AreaPlacedOn = the area at the point (or default),
  Tower.PositionTower(point), the pet's display offset from its model, RotateToLeashedTower(handler, pet),
  timesOfLastMoves[slot] = Simulation +0x30 -> +0x10 (the sim time used by the cooldown), Tower.OnPlace(pet).
  Merge: Contribute(target handler's BeastHandlerLeash, this, towerModel / towerModelSecond).
  Point validity, VERIFIED-DECOMP DeployInput.IsPositionValid (@0x180a59dd0): false unless the pet model can be
  placed there (the normal placement check, the copied model's areaTypes); withinRange < 0 skips the distance
  limit; with withinBaseTowerId set and useBeastHandlerContribution: valid if IsSimTowerValid(the handler), else
  if any handler in the handler's ContributingHandlersByBeast[beastTowerTypeByPath[path]] is. IsSimTowerValid
  (@0x180a5a460): tier -1 skips the tier test; circle >= 0 needs dist(that tower, the input's handler) <=
  that tower's TowerModel.range + circle (= the handler's range); and dist(point, that tower) <= that tower's
  range. So a pet moves anywhere placeable within its handler's range, or within a contributing handler's range
  whose circle meets it.
- Missing textures / animations, e.g. the Wizard and Ice Monkey paragons turning wrongly: fix them as
  they're found.

### Owner-reported UI fixes (2026-11-01, must be done; not forgotten)
- (2026-11-02, owner screenshot: the Prince's undead bloons were huge grey ovals, its undead MOAB
  off the track) FIXED in the exporters, all projectiles re-exported: export_projectiles.py drew
  each atlas-trimmed sprite image over its full m_Rect, stretching it (UnpoppedArmyBloon's 120 x
  170 art over 256 x 256 = 23.5 units, a bloon is ~12); images are now padded back to the rect
  (552 PNGs changed: nearly every projectile sprite was too big and distorted). export_model.py
  baked a prefab root's own position in (UnpoppedArmyMoab 64.9, Bfb 128.5, Barracuda, Piranha,
  ammo crates, Goliath missile); prefab exports now drop it. Not checked on screen.
  Then (owner: undead MOABs turned, bloons odd, flashing; the Prince stuck facing away): the prefab
  root's rotation is dropped too (UnpoppedArmyMoab / Bfb roots turned 90 about x; Moab3D's is
  plain); layers record a mirroring parent as flip y and the renderer mirrors about the pivot (18
  projectiles, incl. UnpoppedArmyBloon, WallOfFire, MagusWallOfFire, Nail: likely the owner's Wall
  of Fire "angle"); TravelAlongPath projectiles face the track (Game::track_heading) since their
  `vel` swings -0.42 / +0.01 every other frame (the undead flipped 180 each frame); a tower none of
  whose attacks turns it any more is drawn at its placement facing (Prince of Darkness).
0. (2026-11-02, owner) Wizard: Wall of Fire's look is close but its angle is wrong; the Necromancer
   raises no undead in sandbox (the game wakes NecromancerTargetTrackWithinRange only on two round
   events TargetTrack.Initialise @0xe07c50 subscribes, generic MethodRefs 0x184f598c8 / 0x184f59790
   not named yet; owner: the real sandbox raises undead from sent bloons' pops, so HYPOTHESIS
   P-SANDBOXNECRO: sandbox Necromancers always have their track points; FIXED in the clone); sandbox abilities were dead (FIXED: Ability.IsReady
   / Process use AreRoundsActive, true in sandbox) and Reset Cooldowns gave 33% (FIXED: entries set to
   0); an upgrade's new ability now starts at 33% like Initialise. Owner doubted a lone Archmage
   soloing a BAD: recording wizard_500_bad (round 100, CHIMPS) shows the real one does, and the
   clone MATCHES it (7683 frames).
1. DONE (2026-11-02, not hand-tested): Glaive Lord's orbiting glaives are drawn where the sim's
   Orbit puts them (eased 3 <-> 15 degrees a frame, exact circle), each turned by its RotateModel
   (-720 x 0.016666668 = -12 degrees a frame, RotateModel.ctor @0x1811faeb0; `OrbitState::age`), with
   its purple Glow trail (proj_ effect). They wobbled: export_projectiles.py took a tilted node's
   height (4 up) as an in-plane offset and dropped every z; sprite layers now use full 3D transforms
   (all 368 layered prefabs re-exported, 22 changed: the 3 orbit glaives and acid puddles lost a height,
   WallOfFire, WolfSpirit, Sky arrows, NauticSeige dart, Herald lance and others gained their forward /
   back z). A sprite turned -90 about x (UnpoppedArmyBloon) lies along -z: its image is mirrored, which
   the layer format can't say (not new). Open, not done: plain spinning projectiles (boomerangs) use +spin and ignore
   their start rotation; the y flip says it should be -(start + spin x age), unverified on screen.
2. DONE (2026-11-01, not hand-tested): the "i" button on a selected tower shows a description for
   all 3 paths at once, not just the highest (owner's meaning): the next upgrade, else the one the
   path has, else a closed path's first upgrade.
3. DONE (2026-11-01, not hand-tested): the upgrade-icon strip that shows the tower's current tiers
   isn't selectable (no press animation); holding the mouse on an icon shows that upgrade's
   description pop-up on the left, which goes away when the mouse is released.
4. DONE (2026-11-01, not hand-tested): Sandbox: with the bloon menu open, a press on the map only
   closes it and never selects a tower.
5. In-game Powers menu: the MENU is built (2026-11-02, not hand-tested), `renderer/src/powers_menu.rs`:
   the shop's PowersButton opens / closes the game's PowersMenu prefab with its PowersSlideOut clips
   (Open / Close, Wide in the bottom-bar layout: HYPOTHESIS P-POWERSWIDE), one button per Power not
   isHidden that SkuSettings.CanShowPower allows (as the Powers screen), in ui/runtime/powers.json order
   (HYPOTHESIS P-POWERORDER: RebuildPowers' generic wrapper @0x184f63918 not named), its bg from
   StandardPowerButton.UpdateIcon, its count from local_profile.powers (N0; "∞" in sandbox,
   HYPOTHESIS P-SANDBOXCOUNT), the icon in lockedColor when it can't be used (no count, CHIMPS via
   ArePowersAllowed's "Clicks", or RoundDisabled), wheel scrolling. Covers the shop / map input under it.
   USING Powers (2026-11-02): a press on a usable Power takes it in hand (Action::Power, main.rs
   `power_pick`, its Selected glow), the next map click runs Game::use_power (`game/powers.rs`,
   PowerManager.Activate @0x180f37920) and PowerUseSuccess takes one from the profile (not in sandbox:
   HYPOTHESIS P-SANDBOXNOCONSUME, dontUsePlayerInventory). Built: Super Monkey Storm (DamageAll.Activate
   @0x180f31f00) and Monkey Boost (MonkeyBoost.Activate @0x180f34c60, durationFrames = (int)(duration x 60),
   TimedMutator like Vigilante's), Thrive (Thrive.Activate @0x180f42a60: roundsLeft 2, OnRoundStart
   @0x180f42ee0 counts down; pop cash x GetCashModifierFromSimBehaviors @0x180b46ae0 in
   DistributeCash.PostDegrade @0x180fea0e0, isUnique so two don't stack; HUD ThriveGlow), Cash Drop
   (CashDrop.Activate @0x180f312d0: game.json `power_projectiles`, a 2500 collectable picked up like
   bananas; its CashDropCollect mesh planned by export_powers.py, display_plans/Powers.json). Dart Time
   (DartTime.Activate @0x180f32170: endFrame = now + (int)(duration x 60); TowerTimeSlowMutatorClass.Mutate
   @0x1811138a0: WeaponModel.rate x 1 / towerAttackSpeed (and animationSpeed, Heli / Path / Fighter
   movement speeds x towerAttackSpeed: not modelled); BloonTimeSlowMutatorClass.Mutate @0x1810fd010:
   BloonModel.speed x bloonSpeed as a "DartTime" Slow effect (GrowModel / bloonSpeed not modelled);
   BloonSpawned / TowerCreated: new ones too, hooked in spawn_at and compute_buffs). Types behind
   il2cpp TypeInfo usages: `python -I tools/il2cpp/type_usage.py 0x...` names them, through the binary's
   Il2CppMetadataRegistration.types (4 slots before fieldOffsetsCount).
   Track items DONE: Road Spikes, Glue Trap, MOAB Mine, Camo Trap (TrackPower.CheckLocation @0x180f43250:
   a path within 5, HYPOTHESIS P-TRACKPOWERRANGE; CreateProjectile @0x180f43420: the projectileModel at
   the spot), from game.json power_projectiles, their displays planned in display_plans/Powers.json. Then
   Tower Powers: game.json `power_towers` (build_game_data.py power_towers(): each Power's TowerModel through
   tower() / tower_tiers(), plus "unmodelled": its tower behaviours the clone doesn't simulate); Game::new
   adds the ones with none as extra tower defs (never in the shop) and use_power places them free
   (HYPOTHESIS P-POWERTOWERPLACE). Cave Monkey and Banana Farmer (CollectCashZone as Banana Farm x-x-5's,
   P-COLLECT) qualify; Dungeon Statue (hidden, Dark Dungeons) has no tower display to export. Setup exports all 17 models
   (export_tower_assets.py in bloon_models v7). NEXT for the rest, by what each needs: TowerExpireModel
   (Sword of Power, She-Ra, Skeletor), IgnoreAllMutatorsTowerModel, AbilityModel on a Power tower (Tech
   Bot, Battle Cat, beacons), CollectCashZoneModel for Banana Farmer Pro (with PowerProTowerModel), AddMakeshiftAreaModel (Pontoon,
   Portable Lakes), EnergisingTotemBehaviorModel, SavedSubTowerModel (Dungeon Statue), PowerProTowerModel.
   Not done for any: the full-screen effects, sounds, the real placement drag (StartPowerPlacement
   @0x180ac09b0) and CheckLocation. Also not done: the
   Powers / Pro filter toggles (ToggleFilterPowers @0x180ae25b0, ToggleFilterPowersPro @0x180ae2380), GetMoreButton
   (ShowPurchasePowerUpScreen), touch-drag scrolling.
6. DONE (2026-11-02, not hand-tested): sandbox Powers button. The clone hid the bloon menu's
   SBPowersBtn; it now opens / closes the Powers menu (BloonMenu.TogglePowers @0x180b5e500; its
   powersAnimator icon flip not done). The shop's PowersButton is off in sandbox: ToggleBloons has its
   exact rect (HYPOTHESIS P-SANDBOXPOWERSBTN).
7. Sandbox test bloons (2026-11-01, not hand-tested): rendering FIXED: every bloon sprite is DrawMode
   Simple, so size comes from pixels / ppu, not the stale m_Size (Test Bloon was stretched to 23.7 x
   23.7, Regrow bloons 18% too wide, plain ones 5% too big); art trim applied; Test MOAB turns along the
   track. Health CHECKED: 999999 / 100000000 are the game's BloonModel values. Menu position FIXED: first
   two items, per the owner (BloonMenu.SortBloons wasn't conclusive).
8. DONE (2026-11-01): Glaive Dominus T-posed because its clips are relative to the model under the
   Animator's LOD_1; export_animated.py now finds the clips' root. Fixed 31 models: all five frozen
   paragons, Dan D Monke, Druid's tree and others.
