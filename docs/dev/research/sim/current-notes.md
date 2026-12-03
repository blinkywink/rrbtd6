# Current notes

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

## Now (top = next)

- 58.0 CODE RE-READ LIST (2026-12-02): research/dumps/update/code-diff-57.4-58.0.txt (tools/update/
  code_snapshot.py diff 57.4 58.0). Sim methods we cite whose calls changed, re-read each with the
  clone code that cites it: FlagshipAttackSpeedIncrease.CanBuff (now IsWater checks), Slow.Collide
  (SlowModel.get_Mutator), GalvanizedBehavior.OnBloonDamaged, FlightBoostAbility.Activate/Deactivate
  (Rosalia), WindlashBehavior.Process + StartStage1 GONE (Skywarden), DesperadoMark.PreDegrade GONE,
  TowerManager.GetTowerCost / GetTowerUpgradeCost / GetFreeUpgrade (+GetSimulationBehaviorAdditive-
  Discount), ArriveAtTarget.SetTarget, RotateToTarget.Process / ApplyRotation, Pickup.Process,
  FreezeNearbyWater.*, BloonWorthMutator.Mutate, ChimpsModModel.Mutate, Bloon.PreCheckDamageOutcome,
  MutatorTower.Mutate.   DONE 2026-12-02: Slow.Collide (58.0 @0x180ffe470 vs 57.4 @0x180cde360: same Permafrost/DamageModel immunity flow, only field offsets moved; clone matches; decompile with tools/il2cpp/decompile.py <VA>).
  DONE 2026-12-02: DesperadoMark.PreDegrade GONE = 58.0 removed DesperadoMarkModel.popCashMultiplier (model has only desperadoDamageMultiplier @+0x38, read by GetModifiedDamage @0x18131d910, damage flow unchanged; field_offsets.json 58.0 vs old-57.2). build_game_data defaults the missing field to 1.0, so the clone's mark cash_mult is already 1 on 58.0 data; game.rs:20835 comment is 57.4-only. No clone change.
  DONE 2026-12-02: WindlashBehavior.Process (58.0 @0x181372ee0; StartStage1 inlined): lifetime+1, duration x60 end, applyWind && !windActive interval+1 -> (int)(windInterval x60) -> MOAB/affectMoab + IsBloonValidForPushback gate: same flow as the clone's windlash_step/start_stage1 (wind58 path); the per-frame step toward the track point is gone (the clone keeps it under RRBTD6_WIND57 only). Clone matches.
  DONE 2026-12-02: Bloon.PreCheckDamageOutcome (58.0 @0x180fd4160 vs 57.4 @0x180fb5650): line-for-line identical (immune/nonTargetable/camo gates, Ghoul-tag GetModifiedBloonDamage check, damage-type immunity) apart from addresses; clone (game.rs ~6589) matches.
  DONE 2026-12-02: GalvanizedBehavior.OnBloonDamaged (58.0 @0x180feec30): only the owner check (param_4 == tower) + any bloon mutator whose damage type matches the model's list -> EmitProjectile (emitCooldown lives there, already ported; sky 25/25); the extra CALLS are folded duplicate @0x181326900; clone matches.
  DONE 2026-12-02 (read only, NO clone change): ArriveAtTarget.SetTarget 58.0 @0x180fa6f60 vs 57.4 @0x180c87ad0: same math (origPos = startPos, targetPos = Target.Position, timeToTake = model value, or |targetPos-origPos|/speed when speed > 0; expireOnArrival clears the +0x1a4 flag; isInitialTargetValid = Target.IsValid, perc = 1 when invalid). Only change: the OnDestroy watch on the target root is now de-duplicated (Unwatch of the previously watched root, cached at +0x98) instead of adding a handler per call; only matters for a re-SetTarget'd shot (altSpeed retime), so the clone needs nothing. Unwatch / 58.0 OnBloonDestroyEvent not dumped.
  DONE 2026-12-02 (read only, NO clone change): FlightBoostAbility.Activate @0x181160480 / Deactivate @0x1811609a0 / Process @0x181160cb0 (58.0). Same: Activate = TogglePursuit(true), SwapProjectile.emitBoth on, wasActive; Deactivate/Process-end = emitBoth off + the model +0x50 call (57.4 +0x48). CHANGED: Activate adds the AirUnitMutator (moveSpeedMultiplier on the air unit's movement floats) only to Rosalia via AddMutatorIncludeSubTowers with the model's lifespan (+0x34) instead of 0xffffffff, no GetTowersInRange loop; Deactivate/Process-end no longer call TogglePursuit(false) or RemoveMutator. Who ends pursuit in 58.0 is not in these three (RosaliaMovement.Process @0x1810af9d0 has no boost check; its TogglePursuit(0) is the jump-start). Clone ends pursuit at lifespan (P-BOOSTENDORDER): needs a 58.0 rosalia_l10_mk/r40 re-record (rt 1600 jump home) to confirm before touching it.
  DONE 2026-12-02 (read only, NO clone change): FreezeNearbyWater.FilterTower @0x18104c630 / CreateMutator @0x18104c430 / ZoneEnter @0x18104ccd0 (58.0) vs 57.4 @0x180d24fd0 / @0x180d24dd0 / @0x180d258d0: same flow (land tower on water area (type 1) or the tower itself on a frozen area passes; CreateMutator builds the DisplayModel + AddBehaviorToIceTowerMutator from the model; ZoneEnter adds it, paragon via AddParagonMutator); only field offsets moved (Map +0x2a8, area type +0x4c). Clone's frozen_platform matches.
  DONE 2026-12-02 (read only, NO clone change): BloonWorthMutator.Mutate (58.0) @0x180d03a30 (Monkey Town: multiplier += m-1, additive += increase) and @0x1811d1d60 (Trojan: additive += layerNumber x perTier): clone matches; @0x1811d1ae0 / @0x181238b80 are the same multiplier/additive form plus an overlay add. OPEN (unproven): @0x1811d1d60 also sets DistributeCashModel additionalCash (+0x34 decomp, json +60) to 0 when TypedTagsBitmask has 0x20000 (Super tag?); clone (`extra_cash`, game.rs ~21238) still pays a Super Ceramic's 86 under a Trojan mark. Confirm tag + effect with a Trojan-vs-Super recording before changing.
  DONE 2026-12-02 (read only, NO clone change): ChimpsModModel.Mutate 58.0 @0x181475160 (57.4 @0x1811189b0): same field-by-field zeroing/set flow (1462 vs 1475 lines). CHANGED only: the 57.4 list Array.Clear on a freshly fetched collection is gone and the 58.0 loops reset cached model mutators (IncreaseBloonWorthWithTierModel.ResetMutator @0x1815304b0 = `_mutator` (+0x50) := null, cache invalidation only, no gameplay effect). Clone matches.
  DONE 2026-12-02 (read only, NO clone change): RotateToTarget.Process @0x181106720 / ApplyRotation @0x181105f50 (58.0) vs 57.4 @0x180dd80d0 / @0x180dd7930: same flow (paused attack returns; aim = target - tower origin, optional tower turn at +0x34 additionalRotation, weapon rotation = additional + rotation - parent rotation); model offsets shift +8 only. CHANGED: new RotateToTargetModel bool ignoreMainAttackIfPaused (+0x3a): with useMainAttackRotation, if it is set and the main attack (+0x80) IsPaused, the attack's own rotation base (+0x60) is used instead of the main attack's. The Bloonscrapper data has it off (P-ROTMAIN comment, game.rs ~31889), so the clone needs nothing; build_game_data.py does not read the field (add it only if a mod/tower sets it).
  DONE 2026-12-02 (read only, NO clone change): TowerManager.GetTowerCost @0x180e355c0 / GetTowerUpgradeCost @0x180e35df0 / GetFreeUpgrade @0x180e34520 (58.0; 57.4 @0x180c2a420 / 0x180c2acc0 / 0x180c294e0). Flow unchanged (free-tower charge, TowerInventory discount, simulation-behavior discount, zone, area, multiplier). The only new call is Simulation.GetSimulationBehaviorAdditiveDiscount @0x180c05a60 = sum of TheEarlyBird.GetDiscount over the Rogue behaviours (rogueTowerXpScale list), added to the discount sum: Rogue Legends only, which the clone doesn't have (DEVIATIONS), so no effect. Clone matches.
  DONE 2026-12-02 (read only, NO clone change): Pickup.Process 58.0 @0x180fee900 vs 57.4 @0x180ccf400: same flow; UpdateInputCursorLocation (@0x180ccf840) is just inlined (cursorActive -> not camo (+0x44) -> frame-CreatedAt >= delayFrames (+0x40) -> |cursor-Position| < collectRadius (+0x38) -> foundPoint), then farmerPickup=0, ++currentCollectFrames, innerCollectRadius/maxCollectFrames -> Pickup(null) else Lerp 0.25. Only Vector2 helper calls differ. The cursor pickup port (sim-fixes-done NEXT) is unchanged.
  DONE 2026-12-02 (read only, NO clone change): MonkeyCityIncomeSupport's MutatorTower.Mutate 58.0 @0x1810727c0 (57.4 @0x180d45eb0; the 58.0 Initialise is @0x181066a30). Same flow and models (CashModel bonusMultiplier += m-1; PerRoundCashBonus x m; offsets +8). CHANGED: the model enumerated as GiveCashOnPopModel (IEnumerator type 0x185738ab8) now has BOTH flatCashAmount (+0x38) and cashMultiplier (+0x3c) multiplied by m (57.4: only +0x3c, as (x-1)*m+1). Only reaches a tower carrying a GiveCashOnPop (Lead/Rubber to Gold effect, clone EffectKind::Gold) under a Monkey City mutator; the clone applies no such scaling. OPEN: confirm with a 58.0 recording before porting (the 57.4 model type of that loop was not resolved).
  DONE 2026-12-02 (read only, NO clone change): RangeSupport's MutatorTower.Mutate = 58.0 @0x18109c300 (ctor @0x18109cad0, 6 fields; found via methods_live.tsv ordering next to RangeSupport.AddMutator @0x1810a9ac0; it was among the already-decompiled files). Same flow as 57.4 @0x180d795b0 (additive +0x70 or multiplier +0x74 x source; range +0x64, TravelStrait lifespan scaled via a call stub); only the field offsets moved. Clone matches.
  PARTIAL 2026-12-02 (read only, no clone change): decompiled @0x181060500 (reduces a model's float +0x24 by x*pct and its square +0x4c, and each list entry's +0x38/+0x3c by pct; pct = mutator model +0x60; a percent-reduction debuff), @0x181060670 (adds (model+0x64 - 1) to a float +0x30 of a component found by FUN_181c37310), @0x181060730, @0x18100be90 (additive +0x70 / multiplier +0x74 via func 0x18152d720 on +0x74 of a target). Owners still unnamed (not matched to clone code); identify by comparing against 57.4 siblings next run. Decomp in research/dumps/decomp/MutatorTower/.
  PARTIAL 2026-12-02 (read only): 58.0 @0x181060730 is the 58.0 twin of 57.4 @0x180d27500 (same flow, offsets +8): additive (+0x70) / multiplier (+0x74) on a float (+0x74, 57.4 +0x6c) of a component set via 0x18152d720 (= set_Lifespan, folded with FreezeModel's, so probably a lifespan/duration support), then String.Concat of the mutator id into +0x40. @0x18100be90 has the same shape plus BuffTowerModel. Still unnamed: next, find which clone support applies a lifespan +/x (grep 'lifespan' in game.rs support code).
  PARTIAL 2026-12-02 (read only): owner of 57.4 @0x180d27500 (58.0 twin @0x181060730) found by methods-acs.jsonl address order: it sits between CircleMovement.* and ColdChainBuff.Initialise @0x180d27820, so it is ColdChainBuff's nested mutator (ColdChainBuffModel is a hero model, 3 uses, ObynGreenfoot per EXACTNESS.md). It loops over a tower's child list and applies lifespan +additive / x multiplier to each child's component. CORRECTION 2026-12-02: methods-acs (57.4) names 57.4 @0x180d27500 as ColdChainBuff.ApplyBuffToTowers (not MutatorTower.Mutate; the decomp file name is a misnomer), ColdChainBuffMutator.Mutate is @0x181227850, and ColdChainBuffModel's data has only bloonTypes (3 objects), so the lifespan add/mult loop is likely not Obyn-specific: next, read the 3 users in decoded/named/objects.jsonl and @0x181227850. Clone has no 'ColdChain' code: next, find the Obyn upgrade that uses ColdChainBuffModel (dump) and check whether the clone's matching lifespan rule matches. (ProjectileLifespanSupport.Mutate @0x180d80550 is a different one.)
  PARTIAL 2026-12-02 (read only, no clone change): owners of the 4 unnamed MutatorTower.Mutate by address order in methods_live.tsv (a nested Mutate/.ctor pair is emitted just before its outer class's Initialise): @0x18100be90 = AbilityCooldownScaleSupport (clone: game.rs ~24247 already VERIFIED); @0x181060730 = FreezeDurationSupport (additive/mult on freeze duration; 58.0 twin of 57.4 @0x180d27500, NOT ColdChain; clone has no FreezeDurationSupport, check which tower grants it); @0x181060670 = HeroXpScaleSupport (adds m-1 to XP scale; Submerge grants one, game.rs ~17100); @0x181060500 = pre-FootprintZone, owner unclear (percent-reduction debuff). CLONE CHECK 2026-12-02 (FreezeDurationSupport): data has 16 FreezeDurationSupportModel, all Silas (BuffIconSilasLevel5, mutatorId silasFreezeDuration, isGlobal, multiplier 0.5, additive 0, filters $ref 64967..). @0x181060730 mutates each tower's Freeze behaviour model: duration = d*mult + d (x1.5; additive path only if mult==0) and appends the mutator id to its name. Clone has NO equivalent (grep silasFreezeDuration/freeze_duration in renderer/src, tools/assets: none), so other towers' freeze durations are not x1.5 with Silas L5+ on the map. Open: needs a recording (Silas L5+ with Ice/Glue-freeze tower) before implementing as HYPOTHESIS P-SILASFREEZEDUR; filters ref and which freeze models it hits not yet read. Inference from layout, not proven: confirm by the ctor's model type (.ctor @0x1810609f0/181060af0/181060bc0).
  PARTIAL 2026-12-02: other MutatorTower.Mutate overloads (58.0 list: tools/external/ghidra_tmp/methods_live.tsv, type column is only 'MutatorTower'; the type is not named, find by body). Decompiled 18 candidates (@0x181071a00, 181072270, 1810732c0, 181073a00..181074020, 18109b630..18109c730, 1810b2b50..1810b3e80). RangeSupport's (57.4 @0x180d795b0, TravelStrait lifespan scaling) is NOT among them (set_Lifespan may be inlined; fields +0x78/+0x7c expected): next, look at the remaining overloads (@0x181060500.., 18100be90.., 1810d50c0.., 18114ac70..) or read 58.0 RangeSupport.AddMutator via Initialise's callees. @0x18109c730 = a paired-list +0x44 add scaled by model +0x60 (unidentified owner).
  (Some CALLS entries are identical-code-folding noise: check the decompile.)
- 58.0 UI (2026-12-02): the user's install showed a broken heroes screen. Cause: setup for 58.0 stopped at
  76.7% (export_game_version.py needs research/dumps/methods-all.jsonl, which an install doesn't keep; fixed
  0.832), so the install kept build 1024's extraction, made before the container index (c354f340):
  catalog_sprite_paths 2,116 entries, hero icon / icon_square both "HeroIconX.png". After 0.832 installs,
  re-check the heroes screen. REAL 58.0 change, modelled in uitree.rs (Node::from_json): every screen's
  SafeArea component lost safeValue / ignoreX / ignoreY / isCustom and gained minLeft / minRight /
  minBottom 50, minTop 0; SafeArea.Update (@0x180b65290) insets the screen by them on a desktop monitor.
  Not modelled: +80 bottom while the gamepad JewelBar is active. Screens our code lays out by hand on
  top of these prefabs may need a look once 0.832+ data is installed.
- GERALDO ITEMS IN RECORDINGS (2026-11-30): SimRecorder scenario `geraldo` [{item, frame, x, y}] calls
  UnityToSimulation.PurchaseGeraldoItem(geraldoId, point, GeraldoItemModel) after the frame and writes
  '# geraldo ...'. First try (dart_paragon_totem{0,1,2}_r40, top level of recordings): the calls run
  (MelonLoader log: "SimRecorder geraldo ParagonPowerTotem ... frame 60/61") but buy NOTHING (cash,
  damage identical in all three). Suspects: Geraldo's normal placement failed ("placed Geraldo at
  -80.8,-30.9: False", then force-created by CreateTower, which may skip his shop stock / GeraldoShop
  set-up), stock not refreshed after UpgradeToLevel(20), or the purchase needs the bridge's input id /
  a frame of action processing. Next: log bridge.GetGeraldoShopInventory(id) and
  CheckGeraldoPurchaseLocation before buying; place Geraldo on a spot that places normally. The clone's
  harness doesn't read '# geraldo' yet either.
  (2026-12-01) HYPOTHESIS P-SACRIFICELATE (RRBTD6_NO_SACRIFICELATE): the three dart_paragon_totem*_r40 failed at
  rt 121 (purchase after rt 120): the sacrificed 0-5-0 (446) released darts 792/799/806. Not off cadence: its
  throw started at rt 115 (W animStart frame 134) and Weapon.Process (@0x180c50670) releases it
  animationOffsetFrames (6) on, at 121. So the sacrificed towers DO process in the purchase frame:
  ParagonTower.Process (@0x180d52a90) runs StartSacrifice -> TowerManager.DestroyTower on each, and
  ProcessRootObject (@0x180f415e0) skips destroyed objects, so the sacrifice must come after their Process (the
  Paragon 424 also starts a throw at 121 before the sacrifice pauses it; INFERRED: the Paragon model's new
  behaviours join the end of the process list). The old "sacrificed towers skip their last frame" rule
  (ninja_paragon_r40) is replaced: what it hid there was the Ninja Paragon's new Support (x0.92 rate, +10 range)
  reaching the 0-0-5 at rt 61 and remaking its Caltrops points; in the purchase frame a Paragon's supports now
  reach no other tower (supports_at_ex). totem0/1/2: state 125 -> 0 frames; ninja_paragon_* still match; no
  losses over geraldo paragon paragon_probe mk_up mk_sub merge combo lives maptowers mk_combo mk_maptowers rerec.
  FIXED (2026-12-01) HYPOTHESIS P-BASESEEN (RRBTD6_NO_BASESEEN), all three + mk_sub/dart_paragon_pop (rt 1273) +
  mk_up/dart_paragon_mk (rt 1379, the same cause after all): the Juggernaut split read the turret 0.5 deg off.
  The base itself was a frame early: W 424 (SimRecorder writes t.Rotation in the Simulate postfix, i.e. the
  post-turn base) shows a Black spawned at rt 382 -> first step 384 (clone 383), the last bloon popped at 396 (by
  Geraldo's Explosion, in its own Process) -> last step 397 (clone 396); a Zebra spawned at 1936 -> first step
  1938 (clone 1937). The throw at 396 stores its offset (aim - base) on the base before that frame's turn, so the
  clone's early step put the offset 0.5 off and the split at 400 along -75.388 instead of -75.888. Cause: the
  turn's pause/resume test (BloonManager.GetGlobalBest @0x180fca710 = PathManager.targets[First], cleared and
  refilled once a frame by PathManager.Process @0x180f6c720; null when the cached bloon is destroyed) sees the
  bloons as the frame began. The clone's frame-end step now takes the bloons as the towers began (`any_bloon`
  before towers_phase) for a Paragon. Not for Churchill: his clone turn runs a frame AHEAD of his W line (pre-move
  = W, see the churchill_l14 entry), so the frame-end test already is his next frame's start; with the new test
  churchill_l13_r60 (rt 862, the last bloon popped by his own machine gun) and churchill_l03_mk (rt 1294, a
  spawn) break, so the rule is scoped to `tw.paragon`. The Paragon's clone turn sits on the game's frame (W at rt
  1447 is -75.388, the post-move angle, the frame its throw starts). Why the two differ in the clone is open (both
  list ChurchillBaseRotationModel before their AttackModel). TRIED, REVERTED: P-BASELAG (the turret's transform
  holding the pre-turn base for a frame, UpdatePositionFromParent @0x18103ae90): totem0 to rt 1451 only and
  churchill_l10_r40 / l20_r80 broke. Totals: geraldo 18 -> 21/21, mk_up 95 -> 96/98, mk_sub 82 -> 83/92; paragon
  12/12, paragon_probe 8/10, merge 17, combo 17, mk_combo 14/19, maptowers 96, mk_maptowers 26, lives 397/400,
  churchill 3/3, brickell 3/3, hero_levels 277/285, mk_hero 50/52, root dart 72/72 unchanged.
  bucc_paragon_mk / _pop (plane spawner) are a different cause: unchanged by this.

- KNOWLEDGE SUBSETS (2026-11-30, pending/mk_sub: tools/rec/mk_subset_scenarios.py, scenario
  mk_masks; harness loads game/mk/<masks>.json built by tools/rec/mk_subset.py build): 8 random
  subsets over mk_t4's towers (*_mks0..7) plus *_paragon_pop (recorded set + ParagonOfPower,
  Support bit 21, which every earlier "all knowledge" recording LACKS: the owner's set is
  1fffff). First 58: 55 match. OPEN: alchemist_400_mks2 rt 2679 (a Red 0.21 further in the
  clone; alchemist_400_mk with the full set matches, so suspect an item ABSENT from mks2 that
  the clone still applies: absent ones touching an Alchemist include SpeedyBrewing,
  CheaperSolution, ExtraBurnyStuff, BigBloonBlueprints; list with `comm -13` of mk_subset.py
  names), druid_400_mks2 rt 2653 (a BallLightningProj pops a Red only in the game: the known
  druid_400_mk ball lightning / TinyTornadoes family), desperado_004_mks5 (one throw 1 frame
  late at 2091). The *_paragon_pop batch decides P-POPOFF (ParagonOfPower's rate buff).
  Re-recorded (pending/mk_rr, 2026-11-30): the game reproduces all three (F lines identical
  but a one-frame start offset) and the clone shows the same differences against both runs,
  so they are clone bugs, not game nondeterminism. Full batch: 82/92 (paragon_pop leftovers:
  ice / sub / bucc, position-only dart / sniper / combo6 / combo7_ninja).
  (2026-11-30, the tower session) alchemist_400_mks2: the Red is bloon 1024, a Pink copy of 954 ("M copy 1024 from
  954" at 2318, so it carries 954's acid DoT), re-acided at 2436 by AcidSplash 1132 ("M add ... alchemist:acid time
  243 ... before 126 after 243": a refresh), then "M deplete" at 2436, 2438 and 2558 (120 apart), so the next tick
  is due ~2678, where the clone's Red is a frame further on. Two ticks two frames apart at 2436 / 2438 suggest two
  acid DoTs on the bloon (the copied one and the refreshed one) on their own beats. Same family as combo5_status_mk
  (a re-applied DoT's beat). Next: the clone's DoT list on 1024 at 2436-2440 against the BD lines (lastTick per
  DoT index), and which absent knowledge item changes the acid (AcidStability is present; SpeedyBrewing /
  ExtraBurnyStuff / CheaperSolution / BigBloonBlueprints absent).
  bucc_paragon_pop: matches bloons / positions / state since 0.742 (P-FPGRAPPLE); its weapon index is the known
  one-frame plane.
  PARTIAL 2026-12-02 (read only): the 3 ColdChainBuffModel objects (i 345465-345467, only bloonTypes -> $ref 19275) have no `$ref` parent in decoded/named/objects.jsonl (grep `$ref": 34546x` empty), so they are held by array index or inline; the clone has no 'ColdChain' code. Dead end by grep: next, find the holder via the tower-model dump (research/dumps/towers/, grep ColdChain) or read ColdChainBuffMutator.Mutate @0x181227850 directly.
  CORRECTION 2026-12-02: @0x181227850 is not code (decompile = bad data, wrong address). The real method is
  ColdChainBuffModel.ColdChainBuffMutator.Mutate @0x181554d60 (methods-58.0.jsonl; decomp in
  research/dumps/decomp/ColdChainBuffMutator/): if the target is the expected type it walks an enumerable taken from it
  and, per element, calls an interface getter and stores the mutator's field at +0x70 (the model's bloonTypes) into
  the result's +0x40. A bloon-type filter write only (no numeric effect); the holder search is no longer needed.
  Exact element/field names are unresolved (Ghidra types missing); the clone needs nothing until a recording shows ColdChain.
