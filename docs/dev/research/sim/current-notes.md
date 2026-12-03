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
