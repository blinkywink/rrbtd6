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
  SOLVED ON PAPER (2026-12-02, read lane; port plan P-DOTEXPIRYTICK, no clone change yet): alchemist_400_mks2
  rt 2679 is NOT a knowledge item and not the copy/refresh beat. Facts (recording + `RRBTD6_REC_AT=2676..2680` clone
  effects; clone uid 91 = game 1024): the acid's lastTick is 2319 -> 2439 -> 2559 in both (BD 1024 lines; refresh at 2436
  keeps lastTick, lifespan 243 -> ends 2679), so the next tick (2559 + 120) falls EXACTLY on the frame the mutator
  expires (2436 + 243 = 2679; only a refresh makes that coincide, the plain 243 / 120 acid never does, which is why no
  earlier recording showed it). Game rt 2679: 1024 is Blue at 657.5534 (2678), Red at 658.0742 (2679), 658.595 (2680):
  steps 0.5208 = the Red's step, so the tick popped it to Red BEFORE this frame's move. Clone: Red at 658.2826 =
  657.5534 + 0.7292 (the Blue's step): it ticked after the move. Decompile: DamageOverTime.OnDestroy
  (58.0 @0x181003f90, 57.4 @0x180fe5480): if model +0x60 (damageOnDestroy) set lastTick = INT_MIN, then CheckTick
  (@0x181003ac0: `now - lastTick >= model +0x44` -> lastTick = now, spawn effect, DealDamage vtable +0x9d8), so a DoT
  due on its mutator's last frame ticks from the mutator removal (Mutable.RemoveExpiredMutators 57.4 @0x180f36bc0 /
  58.0 @0x1812700b0: per-mutator frame counter -1, at 0 the +0x398 removal slot runs, then ApplyMutation), i.e. in the
  mutator timer step, before Bloon.Process's move, not in DamageOverTime.Process after it. (Callers of
  RemoveExpiredMutators unread: interface call, no direct xref; the recording is the evidence.) The clone already does
  this for zone exits (`exit_ticks`, game.rs ~22170) and a MOAB pop (`destroy_ticks`, ~21314) but a lifespan expiry in
  `tick_bloon_effects` (~29716) still queues the due tick in `dots`, which land after the move (~35344).
  PORT PLAN (P-DOTEXPIRYTICK, RRBTD6_NO_DOTEXPIRYTICK): in `tick_bloon_effects`, for a first-of-its-id Dot with
  `e.frames_left <= 0.0` after the decrement and `round_clock - tick >= interval`, do NOT push to `dots`: push to the
  `exit_ticks` queue (bloon id, damage, mods, immune, owner, distribute) like the zone exit (it lands before the move);
  set lastTick as OnDestroy does (the effect is removed anyway). Verify: alchemist_400_mks2 (expect MATCH, 80 -> 81 in
  mk_sub) and `sh tools/rec/compare.sh alch glue ice druid boomerang bucc mk_sub` with RRBTD6_BASELINE (an expiry tick
  frame in a matching set would contradict the rule: then the tick goes via `dots` when the effect was NOT refreshed).
  bucc_paragon_pop: matches bloons / positions / state since 0.742 (P-FPGRAPPLE); its weapon index is the known
  one-frame plane.
  DONE 2026-12-07 P-VAGRANTZONE (desperado_004_mks5 MATCHES, game.rs vagrant_zone_process, RRBTD6_NO_VAGRANTZONE):
  Zoned<__Canon> on 58.1 decompiled (research/dumps/decomp/unknown/0x1829b*.c, 0x1828be8d0): Init @0x1829b6fc0 (fields
  transform 0x78, getRange 0x80, zoneEnter 0x88, zoneExit 0x90, filter 0x98, coneAngle 0xa0, range 0xa4, inZone 0xa8,
  outZone 0xb0), Process @0x1829b7710 = base @0x1828be8d0 (queued new bloons, not destroyed, tracked + BehaviorCreated
  @0x1829b6cd0 -> inZone/outZone by IsInZone; tracked ones destroyed or Id changed -> BehaviorDestroyed @0x1829b6db0
  removes them) then inZone/outZone re-tested by IsInZone @0x1829b72e0 (isDestroyed -> out; 2D dist^2 <= range^2;
  filter). GetRateBloons @0x180fc0700 = rate / (min(inZone.Count x perBloon, max) + 1). So a destroyed bloon counts until
  the zone's next Process. Order (HYPOTHESIS, fits the Q lines): each attack's zones process as that attack ends,
  before the next attack's instant_pass lands its line/instant hits: rt 2061 pistol n 1 (its own kill still listed),
  shotgun n 0 (Q 1.97 -> 1.3586206: the pistol's kill landed before the shotgun's zone ran). Tried and wrong: all zones
  before the weapons (positions a frame late: desperado 002/003/004/005/025/032/052 + 502_village break) and the pre-fire
  snapshot (shotgun kept the Black: #36 2115/2144). Verified: desperado 35/35, --root desperado 22 -> 23/26, mk_sub
  76 -> 77/92, mk_rr 0 -> 1/3, no newly differ; cargo tests 414 ok.
  SOLVED ON PAPER (2026-12-02, read lane; port plan P-VAGRANTZONE, no clone change yet): desperado_004_mks5 "throw
  #35 game 2068 clone 2069" is NOT a knowledge item. Absent from mks5 and touching a Desperado: only
  VeteranMonkeyTraining (WeaponReloadPercentageModModel; rate 1.2 vs the full set's 1.164, which the clone's mks5 json
  already has) and BetterSellDeals (sell); see `tools/rec/mk_tower_items.py Desperado <masks>` and
  `tools/rec/mk_json_tower.py` (diff of one tower between two mk jsons).
  Facts (recording `W` / `Q` lines; the W `lastEmission` is NOT the throw frame: the throw is the step the W
  value 2068 first shows in, rt 2108->2109, and 2068 = that rt - 41): the pistol throws at rt 2060 (Vigilante buff,
  base rate 0.72, Q `0.72 -> 0.48681542`); at rt 2061 the buff ends (range 76 -> 60, base 1.2) and rateFrames is
  recomputed (Q `1.2 -> 0.81135905` = 1.2 / 1.45 / 1.02: Vagrant noTowers 0.45, per bloon 0.02, so n = 1 bloon in
  the zone; the shotgun 1.97 -> 1.3586 = n 0): 49 frames, next throw 2060 + 49 = 2109. The clone has n = 0 there
  (`RRBTD6_REC_AT=2059..2064 sh tools/rec/compare.sh --one ...`, clone towers: (last 2060, rate_frames 50) =
  1.2/1.45 -> 49.66 -> 50): next throw 2110, Black 4008 pops a frame late (first diff rt 2109: cash 10001334 vs
  10001323). The only bloon (Black 3984, 39.6 from the tower) was popped BY that 2060 throw (a line shot hits inside
  the fire step: PO/HP/X/H/HB lines before F 2076) and no other bloon exists at 2061, so the game's zone list
  still held the destroyed bloon.
  Cause in the clone: game.rs ~28688 rebuilds `zone_in` from `self.bloons` AFTER the weapon fired, so a bloon the
  same step's fire destroyed is already gone (the comment there only covers bloons destroyed AFTER the refresh).
  The game's Zoned<Bloon>.Process either ran before the fire in that step or reads a list that still has it;
  either way a bloon killed by this tower's own fire is in the list at the next step's buff-end recalc, and a
  pop's children are not (matches the INFERRED desperado_003 rt 2634 rule kept by the BehaviorCreated comment
  ~9395). No decompile of Zoned<Bloon>.Process (generic; VagrantWeaponBehavior.Process @0x180c98570 only removes the
  updateMutator, GetRateBloons @0x180c97d70 only checks the +0xa8 zone exists).
  PORT PLAN (P-VAGRANTZONE, RRBTD6_NO_VAGRANTZONE): in the tower turn, just before the weapon loop (where
  `vagrant_zone` is refreshed, ~24676) snapshot `(id, pos)` of `self.bloons`; at the zone refresh (~28688) build
  `ids` from that snapshot (same range test `<= r * r`; a fire doesn't move bloons) instead of the live list,
  still pushing BehaviorCreated spawns; bloons the fire only created (pop children) stay out. Verify:
  desperado_004_mks5 (expect MATCH, mk_sub +1) and `sh tools/rec/compare.sh desperado mk_sub mk_up mk_rr` plus
  `--root desperado` against RRBTD6_BASELINE (guards: 002 rt 1570, 003 rt 2634, 032 rt 1001, 052 rt 2598; if one
  breaks, the game's zone ran before the fire only for line / instant shots).
  TRIED 2026-12-07 (58.1 data, reverted): the snapshot as written (pre-fire (id, pos) at the vagrant_zone refresh ~24825,
  zone_in built from it at ~28852) fixes throw #35 (2068) but then throw #36 is game 2115 / clone 2144 (bloon diff from
  rt 2115, a Black only in the clone); without it the recording is 3 frames off (#35 2068/2069). desperado 35/35, --root
  desperado 22/26, mk_sub 76/92 unchanged either way. So the destroyed bloon must count at the 2061 recalc only, not
  stay in later lists: e.g. keep only bloons destroyed THIS step by this tower's fire (snapshot minus live = killed,
  added to the live list once), not the whole pre-fire list. TRIED too (live in range + this step's killed): identical
  result (#36 2115 / 2144), so pop children aren't it. Next: print the clone's zone_in / vagrant_n per step 2061..2115 with
  the snapshot on (RRBTD6_GREP) against the game's Q rate lines, find the step the count first differs.
  PARTIAL 2026-12-02 (read only): the 3 ColdChainBuffModel objects (i 345465-345467, only bloonTypes -> $ref 19275) have no `$ref` parent in decoded/named/objects.jsonl (grep `$ref": 34546x` empty), so they are held by array index or inline; the clone has no 'ColdChain' code. Dead end by grep: next, find the holder via the tower-model dump (research/dumps/towers/, grep ColdChain) or read ColdChainBuffMutator.Mutate @0x181227850 directly.
  CORRECTION 2026-12-02: @0x181227850 is not code (decompile = bad data, wrong address). The real method is
  ColdChainBuffModel.ColdChainBuffMutator.Mutate @0x181554d60 (methods-58.0.jsonl; decomp in
  research/dumps/decomp/ColdChainBuffMutator/): if the target is the expected type it walks an enumerable taken from it
  and, per element, calls an interface getter and stores the mutator's field at +0x70 (the model's bloonTypes) into
  the result's +0x40. A bloon-type filter write only (no numeric effect); the holder search is no longer needed.
  Exact element/field names are unresolved (Ghidra types missing); the clone needs nothing until a recording shows ColdChain.

### Monkey City GiveCashOnPop scaling: decision (2026-12-02, credit run)
Clone check: `EffectKind::Gold { flat, mult }` (game.rs ~1230) is copied from the Lead/Rubber to Gold
model as-is; the Monkey City mutator code (~34196) only touches CashModel bonusMultiplier. The 58.0
MutatorTower.Mutate (@0x1810727c0) multiplies flatCashAmount and cashMultiplier of a GiveCashOnPopModel by m, but the
read does not resolve whether the Gold behaviour (added to the bloon by a projectile hit) is reachable
from the tower-model walk the mutator does. NOT ported: no 58.0 recording of Monkey City + Lead to Gold
exists, and a wrong scale would change pop cash. Next step needs a recording scenario (Monkey City +
Alchemist Lead to Gold, compare cash per pop).

- Silas FreezeDurationSupport read (2026-12-02, [read] lane): @0x181060730 takes the target Tower, gets a list of
  its behaviours of one class (FUN_181b8c360 on class 0x185731d98), and for each element fetches the sub-behaviour
  of type 0x1857371c8 (the Freeze model, duration float at +0x74) and sets duration = d*mult + d (additive
  param_1+0x70 only when mult param_1+0x74 == 0), then appends the mutator id to its name (+0x48). Returns 1 if
  any applied. Which towers qualify is the model's tower filter ($ref 64967..): tower data is not in
  local_extracted, so it was NOT read; the Freeze-model owners and the filter stay open. Scenarios for the batch:
  `python -I tools/rec/gen_silas_freeze.py` writes tools/mod/scenarios/silasfreeze_* (Silas L5 + IceMonkey
  000/200/030/050/205, Glue 203, Village 020 control, and the L4+Ice200 control). Port plan after recording:
  compare ice freeze durations with/without Silas L5, then add HYPOTHESIS P-SILASFREEZEDUR (x1.5 on the Freeze
  duration of qualifying towers).
- Silas FreezeDurationSupport, filter + owners resolved (2026-12-02, [read] lane, local_extracted/decoded):
  model `FreezeDurationSupportModel` (Silas L5+, 16 copies): isGlobal, appliesToOwningTower false,
  multiplier 0.5, additive 0, mutatorId "silasFreezeDuration", isUnique true, filters = one
  FilterTowerBehaviorModel(towerBehaviors ["FreezeModel","ChilledModel"], isInclusive true,
  requiresAllBehaviors false). FilterTowerBehavior.FilterTower (@0x180e29cc0) = FilterTowerModel(tower.towerModel
  +0x1a0); FilterTowerModel (@0x180e2bca0) walks `towerModel.GetDescendants<EntityBehaviorModel>()` (TypeInfos
  via tools/il2cpp/type_usage.py: 0x1857315b8/0x1857350f8/0x1856fa4d8), and the tower passes if ANY descendant's
  Model.name (+0x20) `String.Contains` any listed string (substring, not equality; inclusive+any = OR; with
  isInclusive false the result is inverted, requiresAll (+0x39) makes it AND). ProjectileBehaviorModel derives
  EntityBehaviorModel, so projectile-level FreezeModel/ChilledModel count. The mutator then scales every
  `GetDescendants<FreezeModel>` of that tower: `lifespan` (+0x74) = lifespan*0.5 + lifespan = x1.5 (ChilledModel
  untouched). Passing towers by `python -I tools/rec/silas_freeze_towers.py --tiers`: IceMonkey (all 65 tiers
  with a FreezeModel: lifespans 1.5/1.75/2.2/3+6/0.6+10+3), Druid 400/401/402/410/420/500+ (4.5), Mermonkey
  02x..05x (0.5/1/3), Corvus L5+ (0.5, hero), Skywarden (004/005/014/015/024/025/104/105/204/205 have FreezeModel
  1.0; 003/013/023/103/203 are Chilled-only: filter passes, Mutate finds no FreezeModel = no effect). Glue,
  Village, Silas himself are NOT in the list (Glue has no FreezeModel; the earlier glue/village scenarios are
  controls). Caveats: the decoded data is the local extract (not re-checked as 58.0), and the mutated names get
  "silasFreezeDuration" appended (+0x48 of the Freeze model) which matters only for duplicate-mutator checks.
  Scenarios added to gen_silas_freeze.py: druid400, mermonkey020/040, skywarden004/003 (new files
  tools/mod/scenarios/silasfreeze_l5_*). Port plan: see HANDOFF [research] P-SILASFREEZEDUR chunk.
