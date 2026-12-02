# BTD6 58.0 impact (57.4 -> 58.0)

Assessed 2026-12-01, read-only, against the Steam install after Steam's update (buildid 27023642, depot
960091 manifest 7563074842488908100, `game_version` 58.0.12416, Unity 6000.3.23f1 -> 6000.3.28f1, IL2CPP
metadata still v39). Baseline: `local_extracted` (57.4, Steam buildid 26122510, manifest
7090788201417300689). Decision since taken: **move to 58.0**. Scratch extraction:
`C:\Users\Admin\AppData\Local\Temp\x58` (5.7 GB, not in the repo). A copy of the 57.4 Steam
GameAssembly.dll is at `C:\Users\Admin\AppData\Local\Temp\x58_keep\GameAssembly_57.4_steam.dll` (the
other copy is tools/external/ghidra_tmp, which decompile.py moves aside on its next run).

**Patch notes.** No official 58.0 notes were found online yet. The Steam announcement feed for app 960090
ends at "Update 57.0!" (2026-10-08). BloonsWiki answered 403, Reddit can't be reached and search
indexes nothing newer than 56/57. The 57.0 post's v58 preview fits the data: a new "scrappy" support tower
(Bloonscrapper), 10+ new Monkey Knowledge (11 found), a higher player level cap, a Sniper Ammo Swap
rework (found), Mod System v1 and MOAB Mine Powers Pro (not in the data: the powers and Powers Pro
models are unchanged). So everything below comes from the data diff: game.json (index and stamp noise
removed), the decoded GameModel (every Tower/Upgrade/Knowledge/Power model, including behaviour types
that game.json doesn't export), map exports and bundle hashes. Once notes come out, check them against
section (a). Every numeric change below should then appear in them, and anything else in them is either
native code or text.

## Summary

| Area | 58.0 change |
|---|---|
| Setup (extract_all) | **Breaks for every player on 58.0.** Two blocking errors, both small fixes (see Setup). Otherwise it runs end to end in about 19.5 min with 4 workers. |
| New content | Tower **Bloonscrapper** (Support, $850, 15 upgrades, no paragon). Map **Scrapyard Derby**. **11 new Monkey Knowledge**. 10 Trophy Store items, 9 emotes. |
| Balance | 20 towers/heroes changed (see a). Bloons, rounds, round sets, freeplay, modes, start, income, bosses, Powers, Geraldo and paragon degrees are unchanged. |
| Maps | Scrapyard reworked (path 1376.9 -> 1139.3 long). No other map's track or areas changed. |
| Recordings (b) | 3616 recordings. 655 must be re-recorded for changed data, 13 for changed MK, 79 differ only in cash spent on upgrades, 49 have no scenario, and 2829 stay valid. |
| Recorder (d) | Steam is waiting on a **new EULA**, so the game never started (it isn't MelonLoader). After the user accepts it, MelonLoader 0.7.3 regenerates its interop. Then rebuild SimRecorder with a 2-line fix (WindlashBehavior). |

## Setup on 58.0 (tools/extract_all.py)

**Fixed 2026-12-01** (items 1, 2 and 5 below): decode.py takes a fifth create-window helper as another record
creator only when Load calls it nowhere else (57.4 decodes byte-identical to local_extracted/decoded,
58.0 the same as the scratch run; tools/tests/test_sim_model_helpers.py). The store exporter warns about
products whose icon sprite the build no longer ships and keeps them without an icon. The launcher no
longer says "Everything still works". No step version raised: 57.4 output is unchanged.

Run: `RRBTD6_SETUP_WORKERS=4 python -I tools/extract_all.py --game <Steam BloonsTD6> --root <scratch>`,
where scratch has its own tools tree (junctions, with copied, patched sim_model/ and assets/).

1. **sim_model decode crashes** right after the metadata step: `AssertionError: bad bool 12`, at the
   decode of `Set_v_Model_Fields record 1`. Cause: GameModelLoader.Load in 58.0 calls a **fifth unnamed
   create helper** (0x181bcf910, 4 calls between the last Read_* and the first Set_v_*). It is a second
   CreateRecords instantiation. `tools/sim_model/decode.py resolve_helpers()` takes only the first 4
   unnamed calls, so it never reads those 4 record blocks and the stream goes out of step. Fix: treat
   every further unnamed call in that window as CREATE_RECORDS; the address moves each build, so find it
   by position, not by VA. With that change, decode finishes cleanly: m=365597, 1028 record sets / setters (999
   in 57.4), and the stream ends at 17599276/17599280, the same 4 trailing bytes as 57.4.
2. **frontend/export_store_menu.py stops**: `Missing regular Shop presentation data: btd6_monkeymoney,
   btd6_doublecashmode, btd6_knowledgepoint`. Three visible Shop products have no resolvable icon or
   localised title. Make it a WARNING that leaves them out (UPDATE_DAY.md's rule), then see what changed
   in their StoreItem data.
3. Not a 58.0 issue: a root folder with a long path makes the bundle cache go over MAX_PATH
   (FileNotFoundError in unitypy_lowmem). `finish` needs `BTD6.exe` in the root, which a real install
   has.
4. Times with 4 workers: metadata 9 s, sim_model ~20 s, rounds_maps 81 s, tower_models 103 s, game_data
   22 s, extended_towers 143 s, bloon_models 55 s, frontend 55 s, pending_models 100 s, finish 70 s,
   gpu_assets 73 s, about 19.5 min in total. No WARNING lines.
5. The launcher's message for a newer BTD6 says "Everything still works", which is false until 1 and 2
   ship. Steam auto-updates players, so they hit this on their next setup or update. Ship these two fixes
   first, whatever else waits.
6. `tools/version_diff.py` lists all 44 towers as changed, because it compares `sources` indices, round
   `stamp`s and `runtimeTypeIndex`. It should skip those keys. The real list is in (a).

## (a) Changed content, 57.4 -> 58.0

Tier codes are path digits (`040` = 0-4-0). For heroes, "L" lists the levels a change applies to. The
full value list per tower is in Appendix A.

### Upgrade prices
| Tower | Upgrade | 57.4 | 58.0 |
|---|---|---|---|
| Glue Gunner | Glue Strike (0-4-0) | 4500 | 6000 |
| Wizard Monkey | Shimmer (0-0-3) | 1500 | 1300 |
| Wizard Monkey | Necromancer: Unpopped Army (0-0-4) | 2800 | 3000 |
| Spike Factory | Spike Storm (0-4-0) | 7000 | 8000 |
| Spike Factory | Carpet of Spikes (0-5-0) | 41000 | 45000 |
| Dartling Gunner | M.A.D (0-5-0) | 65000 | 55000 |
| Monkey Buccaneer | Double Shot (2-0-0) | 425 | 325 |
| Monkey Buccaneer | Destroyer (3-0-0) | 3350 | 3450 |

Base tower and hero prices are unchanged. The Shop gains Bloonscrapper ($850, set Support).

### Towers
- **Dart Monkey** 0-4-x / 0-5-x (Juggernaut line): weapon rate 0.2387 -> 0.4774 (attacks half as fast).
- **Bomb Shooter** 0-3-2: tag_mods add 4 -> 3. Paragon ability on_exhaust damage 150000 -> 200000.
- **Sniper Monkey** 0-4-x / 0-5-x: ability ammo shots 6 -> 24, on_contact pierce 5 -> 3 (Ammo Swap
  rework, as the 57.0 post said).
- **Ice Monkey** 3-0-1/2 and 4-0-1/2: effect projectile lifespan 0.08 -> 0.108. 5-0-0/510/520: 0.16 ->
  0.12. 5-0-1/2: 0.16 -> 0.162. Tier-5 upgrade effect name changed (visual only).
- **Glue Gunner**: glue lifespan 11 -> 9 on **every tier**. 4-x-x/5-x-x corrosive lifespan 7.7 ->
  6.3. 5-x-x damage 15 -> 10. Glue Strike price (above).
- **Super Monkey** 4-x-x/5-x-x (Sun Temple): the temple mutators' BonusCashZoneModel is replaced by
  AddBehaviorToTowerSupportModel + CashIncreaseModel (BonusCashZoneModel no longer exists).
- **Monkey Village** x-x-3+ (Monkey Commerce line): support mult 1.5 -> 0.5.
- **Desperado** x-x-4: knockback moabMultiplier 1.5 -> 1.0. x-x-5: 3.0 -> 2.0. 0-4-x/0-5-x: a second
  effect, effect damage 2 -> 1, and Give-cash-on-pop restructured (GiveCashOnPop/AddBehaviorToBloon
  +2/+3). 0-5-x crit roll 8 -> 6.
- **Dartling Gunner** 0-5-x: ability tag_mods add 250 -> 200. M.A.D price (above).
- **Skywarden** (every tier, 842 values): base pierce 4 -> 3 and 6 -> 5, stance range 1.35 -> 1.25, damage_speed
  max_stacks 20 -> 15. x-x-3+ chill 2 -> 3, chill shrapnel pierce 3 -> 2.5. x-x-5 shrapnel count 2 -> 10,
  damage 6 -> 12, pierce 3 -> 5 and pierce 6 -> 10. Galvanize values swapped 2<->3. 3-x-x Windlash: duration
  2 -> 3, vacuum gets filters/exclude tags, pierce 4 -> 3 and 6 -> 5, 5-x-x arrow damage 5 -> 3. FilterOutTag
  / DamageModifierForTag added on 20 models. The game's WindlashBehavior lost StartStage1/OnDestroy and
  gained AddWindMutator (code rework).
- **Monkey Sub** 0-5-x: First Strike blast no longer ignores blockers (ability renamed "Preemp First
  Strike Capability"). 4-0-x pierce 50 -> 35, 4-1/2-0 100 -> 85.
- **Monkey Buccaneer**: 1+ path tiers projectile lifespan 0.5 -> 0.35. 0-4-x/0-5-x/paragon takedown mult
  2 -> 1 with `increase` on. Cash-on-pop restructured (IncreaseWorthTextEffect removed, GiveCashOnPop
  added on 5 models). Prices (above).
- **Mermonkey** (all 64 tiers): water_range 1.35 -> 1.30. ApplyModModel added to every tier (MK hook
  for The Ocean's Chosen / Make a Splash). PiercePercentageSupportModel removed from 15 tiers (moved
  to the Coral Sharpening MK).
- **Mortar Monkey** (all 64): ApplyModModel added (hook for the new Comortarated Strike / Explosive
  Entry MK, idle without them).
- **Spike Factory** 22 models: an extra EffectModel (visual). Prices (above).
- Not changed: Boomerang, Ninja, Alchemist, Druid, Banana Farm, Engineer, Heli, Ace, Beast Handler,
  Tack.

### Heroes
- **Pat Fusty** L7-10 tag_mods add 2 -> 3, L11-15 2 -> 4, L16-18 7 -> 8, L19-20 7/8 -> 18.
- **Admiral Brickell** L10-12 ability cooldown 60 -> 75 and the placed projectile's lifespan 120 -> 90. L13-17 cooldown
  50 -> 60, L18-20 40 -> 50. Attack sub-projectile damage 7 -> 6 (L9-11), 12 -> 10 (L12-16), 22 -> 18 (L17-20).
  New buff icon (visual).
- **Etienne** L8-20: weapon eject offsets set to 0 (11 / -3.6 / 15.9 -> 0), plus IgnoreThrowMarkerModel
  (and L8 TravelTowardsEmitTowerModel).
- **Rosalia** (every level, 515 values): range 60 -> 50, attack range 40 -> 32, flight speed 84 -> 80, accel 375 ->
  475, slowdown 0 -> 20, L1 display laser/grenade swapped. Ability cooldowns: 45 -> 60 (L3-15); at L16-20 one ability goes 30 -> 45 and the other 45 -> 30 (L16-17) or 35 -> 30
  (L18-20).
  Kinetic ability rescaled (deploy radius 30 -> 25, explosion 1500 -> 4000, max_add 4500/12000 -> 9000,
  area_spawn rescaled). Her discount zone moves from Ace/Heli to Tack/Sub/... (TinkerTargetDiscount).
  Supports: BloonsInRangeAttackSpeedModel removed and PierceSupportModel added (L4+), MoveSpeedSupportModel
  added (L6+), BuffTowerSellValueInRadiusModel added (L11+), tier filters (L17+).
- **DanDMonke** (every level): pierce 6 -> 5 (L2-10), 8 -> 6, 10 -> 8 (higher levels), alternate interval 4 -> 5,
  alternate priorities reordered, morph rate 1.0 -> 0.85 (L9-12) / 0.75 -> 0.65 (L18-20), interval damage 2 -> 1 (L4-5)
  / 3 -> 2 (L11-15), morph cooldown 60 -> 45 (L17-20), L20 alternate damage 20 -> 6.
  BlockAbilityDuringAbilityModel added to The Masqued Macaque (L10+).
- **Silas** L13-20: one FilterInBaseTowerIdModel added (no game.json value changed, a structure change).
- Not changed: Quincy, Gwendolin, Striker Jones, Obyn, Churchill, Benjamin, Ezili, Adora, Sauda, Psi,
  Geraldo, Corvus. Hero XP tables are unchanged.

### Monkey Knowledge (11 new, 6 changed; existing bit indices unchanged)
- Changed: **Cheaper Doubles** Ninja Double Shot discount 100 -> 50. **Deadly Tranquility** reworked
  (EmissionArcCountMod +1 -> AddSimBehaviorToSimMod, now 1 Ninja: Bloonjitsu/Grandmaster/Ascended
  Shadow, highest tier). **Emergency Unlock** reworked into a toggle (cooldown 15 -> 3, sharedCooldown, now
  "follow cursor" toggle). **Tiny Tornadoes**: new projectile constantSpeed 0. Prerequisites changed for
  Extra Burny Stuff, Mana Shield, Paragon of Power. Ceramic Shock, Gorgon Storm, Vine Rupture and Glue
  Trap: a new `checkFilterBeforeApplying=false` field only (no effect).
- MK masks: new items take the next bits (Military 30-31, Magic 22-24, Support 22-27). The recorder's
  "all MK" masks (`ffffffff,3fffffff,3fffff,1fffff/3fffff,1fff,7fff`) leave every new item **off**.
  For all MK on 58.0: `ffffffff,ffffffff,1ffffff,fffffff,1fff,7fff`.

### Bloons, rounds, modes, Powers, bosses
Unchanged (game.json `bloons` differs only in exporter display fields; rounds and the alternate
round set match apart from a new per-group `stamp` field; modes, start, income, freeplay, Geraldo,
paragon degree, the 17 power towers' stats, bosses.json and powers.json are all identical). Exceptions:
Powers Pro **Monkey Boost Pro** tower list deduplicated (20 -> 10 refs, same towers). Power towers
CaveMonkey (stun overlay named) and SpookyCreature (grapple mult 2 -> 1, a new effect), which no
scenario uses. No new Power (no MOAB Mine Pro in the data yet).

### Maps
- New: **Scrapyard Derby** (`scrapyardderby`). It is the only map using the new removable-cost-increase
  fields (`useRemovealCostIncreaseModifier=1`, modifier 1.0).
- **Scrapyard** reworked: one path, 4 -> 1 raw segments, length 1376.9 -> 1139.3, new logic ids. Treat it as a
  new map.
- Other maps: track and areas are identical (checked against the 11 maps whose bundle hash didn't change,
  to tell exporter noise from real changes). New default-off mechanic fields appear everywhere
  (`removealCostIncreaseModifier`, `applyAfterDamage`, `checkFilterBeforeApplying`). Ancient Portal's area
  buffs are the same values in a different area order. Tricky Tracks' terrain mesh is now
  "TrickyTracksRamps" (±151.4 vs ±149.6 bounds: check heights).

## (b) Recordings: re-record vs still valid

All 3616 `.rec` under research/dumps/recordings (root, `pending/*`, `rerec_*`) were matched to their
scenario by name. The rules:
- **RE-RECORD**: a scenario tower whose start tier, or any tier it upgrades through, has a changed
  sim value or behaviour in (a). Any use of a changed hero (Pat, Brickell, Etienne, Rosalia, DanDMonke)
  counts. Silas counts only at start level >= 13. Scenarios on Scrapyard also count.
- **RE-RECORD (MK change)**: `mk` scenarios with Ninja at 3xx+ or 0-5-x (Cheaper Doubles / Deadly
  Tranquility), or Dartling with abilities (Emergency Unlock).
- **CASH ONLY**: the only difference is the price of an upgrade it buys or places (the F line's cash
  differs, the sim doesn't). Re-record if compare checks cash, otherwise keep.
- **VALID**: nothing it uses changed in the data. Caveat: native code changes are invisible in data
  (e.g. WindlashBehavior was rewritten). Re-record ~10 valid controls first (one per changed engine
  area: Skywarden-free maps, a hero map, an MK set) to confirm that 58.0 gives the same results.

Hero scenarios are flagged even if they start below the changed levels, because heroes level up
during a run. `_old` sets are counted like the others.

#### RE-RECORD: 655

- `(root)` (21): dart_040 [DartMonkey], dart_040_club [DartMonkey], dart_042 [DartMonkey], dart_050 [DartMonkey], dart_050_club [DartMonkey], dart_051 [DartMonkey], dart_052 [DartMonkey], dart_150 [DartMonkey], dart_240 [DartMonkey], dart_250 [DartMonkey], dart_paragon_deg_r40 [DartMonkey], dart_paragon_dmg_r40 [DartMonkey], dart_paragon_fx [DartMonkey], dart_paragon_fxp [DartMonkey], dart_paragon_hand_lvl2 [DartMonkey], dart_paragon_inv_r40 [DartMonkey], dart_paragon_r40 [DartMonkey], dart_paragon_rot3d [DartMonkey], end_victory_stats [DartMonkey], sky_420_strong_bf [Skywarden], sky_ricochet_r34 [Skywarden]
- `_probe` (1): ice_paragon_r40 [IceMonkey]
- `pending/_complex` (32): ability_bucc_040 [MonkeyBuccaneer], ability_bucc_050 [MonkeyBuccaneer], ability_dart_040 [DartMonkey], ability_dart_050 [DartMonkey], ability_dartling_050 [DartlingGunner], ability_desperado_040 [Desperado], ability_desperado_050 [Desperado], ability_glue_040 [GlueGunner], ability_glue_050 [GlueGunner], ability_mermonkey_040 [Mermonkey], ability_mermonkey_050 [Mermonkey], ability_sniper_040 [SniperMonkey], ability_sniper_050 [SniperMonkey], ability_sub_050 [MonkeySub], combo_village_003_dart [MonkeyVillage], combo_village_004_dart [MonkeyVillage], combo_village_005_dart [MonkeyVillage], late_bucc_050_r98 [MonkeyBuccaneer], late_dart_050_r98 [DartMonkey], late_dartling_050_r98 [DartlingGunner], late_desperado_005_r98 [Desperado], late_desperado_050_r98 [Desperado], late_glue_050_r98 [GlueGunner], late_glue_500_r98 [GlueGunner], late_ice_500_r98 [IceMonkey], late_mermonkey_005_r98 [Mermonkey], late_mermonkey_050_r98 [Mermonkey], late_mermonkey_500_r98 [Mermonkey], late_sniper_050_r98 [SniperMonkey], late_sub_050_r98 [MonkeySub], late_super_500_r98 [SuperMonkey], late_village_005_r98 [MonkeyVillage]
- `pending/_old_top_hold2` (2): map_lotusisland_bucc_052_r40 [MonkeyBuccaneer], map_peninsula_bucc_420_r40 [MonkeyBuccaneer]
- `pending/_place` (1): place_Skywarden [Skywarden]
- `pending/bomb` (1): bomb_032 [BombShooter]
- `pending/brickell` (3): brickell_l03_r20 [AdmiralBrickell], brickell_l10_r40 [AdmiralBrickell], brickell_l20_r80 [AdmiralBrickell]
- `pending/bucc` (17): bucc_010 [MonkeyBuccaneer], bucc_020 [MonkeyBuccaneer], bucc_025 [MonkeyBuccaneer], bucc_030 [MonkeyBuccaneer], bucc_032 [MonkeyBuccaneer], bucc_040 [MonkeyBuccaneer], bucc_050 [MonkeyBuccaneer], bucc_050_danger_r102 [MonkeyBuccaneer], bucc_052 [MonkeyBuccaneer], bucc_250 [MonkeyBuccaneer], bucc_320 [MonkeyBuccaneer], bucc_420_close [MonkeyBuccaneer], bucc_420_last [MonkeyBuccaneer], bucc_420_strong [MonkeyBuccaneer], bucc_500_flag [Mermonkey], bucc_520 [MonkeyBuccaneer], bucc_upgrades_r30 [MonkeyBuccaneer]
- `pending/bucc_old` (14): bucc_010 [MonkeyBuccaneer], bucc_020 [MonkeyBuccaneer], bucc_025 [MonkeyBuccaneer], bucc_030 [MonkeyBuccaneer], bucc_032 [MonkeyBuccaneer], bucc_040 [MonkeyBuccaneer], bucc_050 [MonkeyBuccaneer], bucc_052 [MonkeyBuccaneer], bucc_250 [MonkeyBuccaneer], bucc_320 [MonkeyBuccaneer], bucc_420_close [MonkeyBuccaneer], bucc_420_last [MonkeyBuccaneer], bucc_520 [MonkeyBuccaneer], bucc_upgrades_r30 [MonkeyBuccaneer]
- `pending/combo` (5): combo2_big [GlueGunner], combo4_beast_mermonkey [Mermonkey], combo4_quincy [Desperado], combo5_water [Mermonkey], combo6_abilities [SniperMonkey]
- `pending/combo_open` (1): combo4_dartling_sky [Skywarden]
- `pending/dand` (3): dand_l03_r20 [DanDMonke], dand_l10_r40 [DanDMonke], dand_l20_r80 [DanDMonke]
- `pending/dartling` (3): dartling_050 [DartlingGunner], dartling_052 [DartlingGunner], dartling_250 [DartlingGunner]
- `pending/desperado` (8): desperado_004 [Desperado], desperado_005 [Desperado], desperado_025 [Desperado], desperado_040 [Desperado], desperado_050 [Desperado], desperado_052 [Desperado], desperado_205 [Desperado], desperado_250 [Desperado]
- `pending/etienne` (3): etienne_l03_r20 [Etienne], etienne_l10_r40 [Etienne], etienne_l20_r80 [Etienne]
- `pending/geraldo` (3): dart_paragon_totem0_r40 [DartMonkey], dart_paragon_totem1_r40 [DartMonkey], dart_paragon_totem2_r40 [DartMonkey]
- `pending/glue` (22): glue_000 [GlueGunner], glue_000_close [GlueGunner], glue_000_last [GlueGunner], glue_000_strong [GlueGunner], glue_010 [GlueGunner], glue_020 [GlueGunner], glue_030 [GlueGunner], glue_040 [GlueGunner], glue_050 [GlueGunner], glue_100 [GlueGunner], glue_200 [GlueGunner], glue_250 [GlueGunner], glue_300 [GlueGunner], glue_320 [GlueGunner], glue_400 [GlueGunner], glue_420_close [GlueGunner], glue_420_last [GlueGunner], glue_420_strong [GlueGunner], glue_500 [GlueGunner], glue_502 [GlueGunner], glue_520 [GlueGunner], glue_upgrades_r30 [GlueGunner]
- `pending/hero_levels` (91): brickell_l01_r20 [AdmiralBrickell], brickell_l02_r20 [AdmiralBrickell], brickell_l04_r20 [AdmiralBrickell], brickell_l05_r40 [AdmiralBrickell], brickell_l06_r40 [AdmiralBrickell], brickell_l07_r40 [AdmiralBrickell], brickell_l08_r40 [AdmiralBrickell], brickell_l09_r40 [AdmiralBrickell], brickell_l11_r60 [AdmiralBrickell], brickell_l12_r60 [AdmiralBrickell], brickell_l13_r60 [AdmiralBrickell], brickell_l14_r60 [AdmiralBrickell], brickell_l15_r60 [AdmiralBrickell], brickell_l16_r80 [AdmiralBrickell], brickell_l17_r80 [AdmiralBrickell], brickell_l18_r80 [AdmiralBrickell], brickell_l19_r80 [AdmiralBrickell], dand_l01_r20 [DanDMonke], dand_l02_r20 [DanDMonke], dand_l04_r20 [DanDMonke], dand_l05_r40 [DanDMonke], dand_l06_r40 [DanDMonke], dand_l07_r40 [DanDMonke], dand_l08_r40 [DanDMonke], dand_l09_r40 [DanDMonke], dand_l11_r60 [DanDMonke], dand_l12_r60 [DanDMonke], dand_l13_r60 [DanDMonke], dand_l14_r60 [DanDMonke], dand_l15_r60 [DanDMonke], dand_l16_r80 [DanDMonke], dand_l17_r80 [DanDMonke], dand_l18_r80 [DanDMonke], dand_l19_r80 [DanDMonke], etienne_l01_r20 [Etienne], etienne_l02_r20 [Etienne], etienne_l04_r20 [Etienne], etienne_l05_r40 [Etienne], etienne_l06_r40 [Etienne], etienne_l07_r40 [Etienne], etienne_l08_r40 [Etienne], etienne_l09_r40 [Etienne], etienne_l11_r60 [Etienne], etienne_l12_r60 [Etienne], etienne_l13_r60 [Etienne], etienne_l14_r60 [Etienne], etienne_l15_r60 [Etienne], etienne_l16_r80 [Etienne], etienne_l17_r80 [Etienne], etienne_l18_r80 [Etienne], etienne_l19_r80 [Etienne], pat_l01_r20 [PatFusty], pat_l02_r20 [PatFusty], pat_l04_r20 [PatFusty], pat_l05_r40 [PatFusty], pat_l06_r40 [PatFusty], pat_l07_r40 [PatFusty], pat_l08_r40 [PatFusty], pat_l09_r40 [PatFusty], pat_l11_r60 [PatFusty], pat_l12_r60 [PatFusty], pat_l13_r60 [PatFusty], pat_l14_r60 [PatFusty], pat_l15_r60 [PatFusty], pat_l16_r80 [PatFusty], pat_l17_r80 [PatFusty], pat_l18_r80 [PatFusty], pat_l19_r80 [PatFusty], rosalia_l01_r20 [Rosalia], rosalia_l02_r20 [Rosalia], rosalia_l04_r20 [Rosalia], rosalia_l05_r40 [Rosalia], rosalia_l06_r40 [Rosalia], rosalia_l07_r40 [Rosalia], rosalia_l08_r40 [Rosalia], rosalia_l09_r40 [Rosalia], rosalia_l11_r60 [Rosalia], rosalia_l12_r60 [Rosalia], rosalia_l13_r60 [Rosalia], rosalia_l14_r60 [Rosalia], rosalia_l15_r60 [Rosalia], rosalia_l16_r80 [Rosalia], rosalia_l17_r80 [Rosalia], rosalia_l18_r80 [Rosalia], rosalia_l19_r80 [Rosalia], silas_l13_r60 [Silas(L13+ filter)], silas_l15_r60 [Silas(L13+ filter)], silas_l16_r80 [Silas(L13+ filter)], silas_l17_r80 [Silas(L13+ filter)], silas_l18_r80 [Silas(L13+ filter)], silas_l19_r80 [Silas(L13+ filter)]
- `pending/hero_maps` (10): map_blons_dand_l10_r40 [DanDMonke], map_chutes_rosalia_l10_r40 [Rosalia], map_fourcircles_etienne_l10_r40 [Etienne], map_haunted_pat_l10_r40 [PatFusty], map_quad_dand_l10_r40 [DanDMonke], map_rake_pat_l10_r40 [PatFusty], map_resort_etienne_l10_r40 [Etienne], map_scrapyard_sauda_l10_r40 [map:Scrapyard], map_skates_rosalia_l10_r40 [Rosalia], map_underground_rosalia_l10_r40 [Rosalia]
- `pending/hero_maps10` (2): map_bazaar_pat_l10_r40 [PatFusty], map_cracked_rosalia_l10_r40 [Rosalia]
- `pending/hero_maps11` (2): map_candyfalls_dand_l10_r40 [DanDMonke], map_cargo_etienne_l10_r40 [Etienne]
- `pending/hero_maps2` (15): map_cubism_dand_l10_r40 [DanDMonke], map_darkdungeons_dand_l10_r40 [DanDMonke], map_darkpath_dand_l10_r40 [DanDMonke], map_downstream_dand_l10_r40 [DanDMonke], map_encrypted_etienne_l10_r40 [Etienne], map_endoftheroad_etienne_l10_r40 [Etienne], map_erosion_etienne_l10_r40 [Etienne], map_firingrange_etienne_l10_r40 [Etienne], map_offthecoast_pat_l10_r40 [PatFusty], map_onetwotree_pat_l10_r40 [PatFusty], map_parkpath_pat_l10_r40 [PatFusty], map_ravine_rosalia_l10_r40 [Rosalia], map_resort_rosalia_l10_r40 [Rosalia], map_sanctuary_rosalia_l10_r40 [Rosalia], map_scrapyard_rosalia_l10_r40 [Rosalia,map:Scrapyard]
- `pending/hero_maps3` (3): map_bazaar_rosalia_l10_r40 [Rosalia], map_blons_rosalia_l10_r40 [Rosalia], map_bloodypuddles_rosalia_l10_r40 [Rosalia]
- `pending/hero_maps4` (3): map_bloonariusprime_rosalia_l10_r40 [Rosalia], map_candyfalls_rosalia_l10_r40 [Rosalia], map_cargo_rosalia_l10_r40 [Rosalia]
- `pending/hero_maps5` (1): map_balance_pat_l10_r40 [PatFusty]
- `pending/hero_maps6` (2): map_cornfield_dand_l10_r40 [DanDMonke], map_darkdungeons_pat_l10_r40 [PatFusty]
- `pending/hero_maps7` (2): map_carved_rosalia_l10_r40 [Rosalia], map_cornfield_rosalia_l10_r40 [Rosalia]
- `pending/hero_maps8` (2): map_coveredgarden_dand_l10_r40 [DanDMonke], map_cracked_etienne_l10_r40 [Etienne]
- `pending/hero_maps9` (3): map_bloonariusprime_dand_l10_r40 [DanDMonke], map_candyfalls_etienne_l10_r40 [Etienne], map_coveredgarden_rosalia_l10_r40 [Rosalia]
- `pending/hero_maps_bm` (8): map_encrypted_etienne_l10_r40 [Etienne], map_endoftheroad_etienne_l10_r40 [Etienne], map_erosion_etienne_l10_r40 [Etienne], map_firingrange_etienne_l10_r40 [Etienne], map_fourcircles_etienne_l10_r40 [Etienne], map_quad_dand_l10_r40 [DanDMonke], map_resort_etienne_l10_r40 [Etienne], map_sanctuary_rosalia_l10_r40 [Rosalia]
- `pending/hero_maps_mk` (2): map_bazaar_rosalia_l10_r40_mk [Rosalia], map_blons_rosalia_l10_r40_mk [Rosalia]
- `pending/hero_maps_mk2` (2): map_balance_pat_l10_r40_mk [PatFusty], map_cornfield_dand_l10_r40_mk [DanDMonke]
- `pending/ice` (4): ice_500 [IceMonkey], ice_502 [IceMonkey], ice_520 [IceMonkey], ice_upgrades_r30 [IceMonkey]
- `pending/lives` (60): brickell_l10_mk [AdmiralBrickell], brickell_l10_r40 [AdmiralBrickell], brickell_l20_r80 [AdmiralBrickell], dand_l10_mk [DanDMonke], dand_l20_r80 [DanDMonke], dartlinggunner_050_mk [DartlingGunner], dartmonkey_040_mk [DartMonkey], dartmonkey_050_mk [DartMonkey], desperado_004_mk [Desperado], desperado_005_mk [Desperado], desperado_040_mk [Desperado], desperado_050_mk [Desperado], etienne_l10_mk [Etienne], etienne_l20_r80 [Etienne], gluegunner_040_mk [GlueGunner], gluegunner_050_mk [GlueGunner], gluegunner_400_mk [GlueGunner], gluegunner_500_mk [GlueGunner], icemonkey_500_mk [IceMonkey], map_bloodypuddles_mermonkey_204_r40 [Mermonkey], map_haunted_desperado_204_r40 [Desperado], map_haunted_sniper_250_r40 [SniperMonkey], map_kartsndarts_glue_502_r40 [GlueGunner], map_lotusisland_bucc_052_r40 [MonkeyBuccaneer], map_lotusisland_sub_paragon_040_r40 [MonkeySub], map_lotusisland_sub_paragon_quincy_r40 [MonkeySub], map_lotusisland_sub_paragon_subs_r40 [MonkeySub], map_mesa_ice_520_r40 [IceMonkey], map_mesa_sky_024_r40 [Skywarden], map_peninsula_bucc_420_r40 [MonkeyBuccaneer], map_peninsula_mermonkey_204_r40 [Mermonkey], map_quad_sky_204_r40 [Skywarden], map_scrapyard_dart_205_r40 [map:Scrapyard], map_scrapyard_desperado_204_r40 [Desperado,map:Scrapyard], map_sunkencolumns_dart_paragon_r40 [DartMonkey], mermonkey_004 [Mermonkey], mermonkey_004_mk [Mermonkey], mermonkey_005_mk [Mermonkey], mermonkey_040_mk [Mermonkey], mermonkey_050_mk [Mermonkey], mermonkey_400_mk [Mermonkey], mermonkey_500_mk [Mermonkey], monkeybuccaneer_040_mk [MonkeyBuccaneer], monkeybuccaneer_050_mk [MonkeyBuccaneer], monkeysub_050_mk [MonkeySub], monkeysub_400_mk [MonkeySub], monkeyvillage_004_mk [MonkeyVillage], monkeyvillage_005_mk [MonkeyVillage], pat_l10_mk [PatFusty], pat_l10_r40 [PatFusty], pat_l20_r80 [PatFusty], rosalia_l10_mk [Rosalia], rosalia_l20_r80 [Rosalia], silas_l20_r80 [Silas(L13+ filter)], sky_003 [Skywarden], snipermonkey_040_mk [SniperMonkey], snipermonkey_050_mk [SniperMonkey], supermonkey_400_mk [SuperMonkey], supermonkey_500_mk [SuperMonkey], village_003 [MonkeyVillage]
- `pending/long` (3): long_imp_r81 [DartMonkey], long_mixed_r1 [DartMonkey], long_mixed_r1_mk [DartMonkey]
- `pending/maps` (1): map_scrapyard_dart_205_r40 [map:Scrapyard]
- `pending/maptowers` (15): map_bloodypuddles_mermonkey_204_r40 [Mermonkey], map_haunted_desperado_204_r40 [Desperado], map_haunted_sniper_250_r40 [SniperMonkey], map_kartsndarts_glue_502_r40 [GlueGunner], map_lotusisland_bucc_052_r40 [MonkeyBuccaneer], map_lotusisland_sub_paragon_040_r40 [MonkeySub], map_lotusisland_sub_paragon_quincy_r40 [MonkeySub], map_lotusisland_sub_paragon_subs_r40 [MonkeySub], map_mesa_ice_520_r40 [IceMonkey], map_mesa_sky_024_r40 [Skywarden], map_peninsula_bucc_420_r40 [MonkeyBuccaneer], map_peninsula_mermonkey_204_r40 [Mermonkey], map_quad_sky_204_r40 [Skywarden], map_scrapyard_desperado_204_r40 [Desperado,map:Scrapyard], map_sunkencolumns_dart_paragon_r40 [DartMonkey]
- `pending/mermonkey` (35): mermonkey_000 [Mermonkey], mermonkey_000_close [Mermonkey], mermonkey_000_last [Mermonkey], mermonkey_000_strong [Mermonkey], mermonkey_001 [Mermonkey], mermonkey_002 [Mermonkey], mermonkey_003 [Mermonkey], mermonkey_004 [Mermonkey], mermonkey_005 [Mermonkey], mermonkey_010 [Mermonkey], mermonkey_020 [Mermonkey], mermonkey_025 [Mermonkey], mermonkey_030 [Mermonkey], mermonkey_032 [Mermonkey], mermonkey_040 [Mermonkey], mermonkey_050 [Mermonkey], mermonkey_052 [Mermonkey], mermonkey_100 [Mermonkey], mermonkey_200 [Mermonkey], mermonkey_205 [Mermonkey], mermonkey_205_village_r102 [Mermonkey], mermonkey_250 [Mermonkey], mermonkey_300 [Mermonkey], mermonkey_320 [Mermonkey], mermonkey_400 [Mermonkey], mermonkey_420_close [Mermonkey], mermonkey_420_last [Mermonkey], mermonkey_420_strong [Mermonkey], mermonkey_500 [Mermonkey], mermonkey_502 [Mermonkey], mermonkey_502_close [Mermonkey], mermonkey_502_last [Mermonkey], mermonkey_502_strong [Mermonkey], mermonkey_520 [Mermonkey], mermonkey_upgrades_r30 [Mermonkey]
- `pending/mermonkey_old` (34): mermonkey_000 [Mermonkey], mermonkey_000_close [Mermonkey], mermonkey_000_last [Mermonkey], mermonkey_000_strong [Mermonkey], mermonkey_001 [Mermonkey], mermonkey_002 [Mermonkey], mermonkey_003 [Mermonkey], mermonkey_004 [Mermonkey], mermonkey_005 [Mermonkey], mermonkey_010 [Mermonkey], mermonkey_020 [Mermonkey], mermonkey_025 [Mermonkey], mermonkey_030 [Mermonkey], mermonkey_032 [Mermonkey], mermonkey_040 [Mermonkey], mermonkey_050 [Mermonkey], mermonkey_052 [Mermonkey], mermonkey_100 [Mermonkey], mermonkey_200 [Mermonkey], mermonkey_205 [Mermonkey], mermonkey_250 [Mermonkey], mermonkey_300 [Mermonkey], mermonkey_320 [Mermonkey], mermonkey_400 [Mermonkey], mermonkey_420_close [Mermonkey], mermonkey_420_last [Mermonkey], mermonkey_420_strong [Mermonkey], mermonkey_500 [Mermonkey], mermonkey_502 [Mermonkey], mermonkey_502_close [Mermonkey], mermonkey_502_last [Mermonkey], mermonkey_502_strong [Mermonkey], mermonkey_520 [Mermonkey], mermonkey_upgrades_r30 [Mermonkey]
- `pending/mk` (2): gluegunner_000_mk [GlueGunner], mermonkey_000_mk [Mermonkey]
- `pending/mk_ab` (4): monkeybuccaneer_040_ab_mk [MonkeyBuccaneer], monkeybuccaneer_050_ab_mk [MonkeyBuccaneer], snipermonkey_040_ab_mk [SniperMonkey], snipermonkey_050_ab_mk [SniperMonkey]
- `pending/mk_combo` (6): combo2_big_mk [GlueGunner], combo4_beast_mermonkey_mk [Mermonkey], combo4_dartling_sky_mk [Skywarden], combo4_quincy_mk [Desperado], combo5_water_mk [Mermonkey], combo6_abilities_mk [SniperMonkey]
- `pending/mk_hero` (16): brickell_l03_mk [AdmiralBrickell], brickell_l10_mk [AdmiralBrickell], brickell_l20_mk [AdmiralBrickell], dand_l03_mk [DanDMonke], dand_l10_mk [DanDMonke], dand_l20_mk [DanDMonke], etienne_l03_mk [Etienne], etienne_l10_mk [Etienne], etienne_l20_mk [Etienne], pat_l03_mk [PatFusty], pat_l10_mk [PatFusty], pat_l20_mk [PatFusty], rosalia_l03_mk [Rosalia], rosalia_l10_mk [Rosalia], rosalia_l20_mk [Rosalia], silas_l20_mk [Silas(L13+ filter)]
- `pending/mk_maps` (1): map_scrapyard_dart_205_mk [map:Scrapyard]
- `pending/mk_maptowers` (3): map_bloodypuddles_mermonkey_204_mk [Mermonkey], map_mesa_sky_024_mk [Skywarden], map_sunkencolumns_dart_paragon_mk [DartMonkey]
- `pending/mk_rr` (1): desperado_004_mks5 [Desperado]
- `pending/mk_sub` (19): bucc_paragon_pop [MonkeyBuccaneer], dart_paragon_pop [DartMonkey], dartmonkey_040_mks3 [DartMonkey], desperado_004_mks5 [Desperado], desperado_040_mks6 [Desperado], gluegunner_040_mks7 [GlueGunner], gluegunner_400_mks0 [GlueGunner], ice_paragon_pop [IceMonkey], map_sunkencolumns_dart_paragon_pop [DartMonkey], mermonkey_004_mks7 [Mermonkey], mermonkey_040_mks0 [Mermonkey], mermonkey_400_mks1 [Mermonkey], monkeybuccaneer_040_mks6 [MonkeyBuccaneer], monkeysub_400_mks2 [MonkeySub], monkeyvillage_004_mks3 [MonkeyVillage], sniper_paragon_pop [SniperMonkey], snipermonkey_040_mks5 [SniperMonkey], sub_paragon_pop [MonkeySub], supermonkey_400_mks4 [SuperMonkey]
- `pending/mk_t4` (13): dartmonkey_040_mk [DartMonkey], desperado_004_mk [Desperado], desperado_040_mk [Desperado], gluegunner_040_mk [GlueGunner], gluegunner_400_mk [GlueGunner], mermonkey_004_mk [Mermonkey], mermonkey_040_mk [Mermonkey], mermonkey_400_mk [Mermonkey], monkeybuccaneer_040_mk [MonkeyBuccaneer], monkeysub_400_mk [MonkeySub], monkeyvillage_004_mk [MonkeyVillage], snipermonkey_040_mk [SniperMonkey], supermonkey_400_mk [SuperMonkey]
- `pending/mk_t5` (15): dartlinggunner_050_mk [DartlingGunner], dartmonkey_050_mk [DartMonkey], desperado_005_mk [Desperado], desperado_050_mk [Desperado], gluegunner_050_mk [GlueGunner], gluegunner_500_mk [GlueGunner], icemonkey_500_mk [IceMonkey], mermonkey_005_mk [Mermonkey], mermonkey_050_mk [Mermonkey], mermonkey_500_mk [Mermonkey], monkeybuccaneer_050_mk [MonkeyBuccaneer], monkeysub_050_mk [MonkeySub], monkeyvillage_005_mk [MonkeyVillage], snipermonkey_050_mk [SniperMonkey], supermonkey_500_mk [SuperMonkey]
- `pending/mk_up` (11): bucc_paragon_mk [MonkeyBuccaneer], dart_paragon_mk [DartMonkey], gluegunner_220_mk [GlueGunner], ice_paragon_mk [IceMonkey], mermonkey_022_mk [Mermonkey], mermonkey_202_mk [Mermonkey], mermonkey_220_mk [Mermonkey], monkeybuccaneer_022_mk [MonkeyBuccaneer], monkeybuccaneer_220_mk [MonkeyBuccaneer], sniper_paragon_mk [SniperMonkey], sub_paragon_mk [MonkeySub]
- `pending/paragon` (4): bucc_paragon_r40 [MonkeyBuccaneer], ice_paragon_r40 [IceMonkey], sniper_paragon_r40 [SniperMonkey], sub_paragon_r40 [MonkeySub]
- `pending/paragon_probe` (4): bucc_050_danger_sr [MonkeyBuccaneer], dart_paragon_rotprobe [DartMonkey], sniper_paragon_r40 [SniperMonkey], sub_052_village_sr [MonkeySub]
- `pending/pat` (3): pat_l03_r20 [PatFusty], pat_l10_r40 [PatFusty], pat_l20_r80 [PatFusty]
- `pending/probe_sr` (2): brickell_l16_r80_sr [AdmiralBrickell], etienne_l18_r80_sr [Etienne]
- `pending/rosalia` (3): rosalia_l03_r20 [Rosalia], rosalia_l10_r40 [Rosalia], rosalia_l20_r80 [Rosalia]
- `pending/silas` (1): silas_l20_r80 [Silas(L13+ filter)]
- `pending/sky` (39): sky_000 [Skywarden], sky_000_close [Skywarden], sky_000_last [Skywarden], sky_000_strong [Skywarden], sky_001 [Skywarden], sky_002 [Skywarden], sky_003 [Skywarden], sky_004 [Skywarden], sky_005 [Skywarden], sky_010 [Skywarden], sky_020 [Skywarden], sky_025 [Skywarden], sky_030 [Skywarden], sky_032 [Skywarden], sky_040 [Skywarden], sky_050 [Skywarden], sky_052 [Skywarden], sky_100 [Skywarden], sky_200 [Skywarden], sky_205 [Skywarden], sky_250 [Skywarden], sky_300 [Skywarden], sky_320 [Skywarden], sky_400 [Skywarden], sky_420_close [Skywarden], sky_420_last [Skywarden], sky_420_strong [Skywarden], sky_500 [Skywarden], sky_502 [Skywarden], sky_502_close [Skywarden], sky_502_last [Skywarden], sky_502_strong [Skywarden], sky_520 [Skywarden], sky_chill_pair [Skywarden], sky_galv_dart [Skywarden], sky_ricochet_dart [Skywarden], sky_ricochet_r34 [Skywarden], sky_rod_super [Skywarden], sky_upgrades_r30 [Skywarden]
- `pending/sky_open` (1): sky_205_village_r102 [Skywarden]
- `pending/sniper` (5): sniper_040 [SniperMonkey], sniper_050 [SniperMonkey], sniper_052 [SniperMonkey], sniper_250 [SniperMonkey], sniper_250_village_r102 [SniperMonkey]
- `pending/sub` (9): sub_050 [MonkeySub], sub_052 [MonkeySub], sub_052_village_r102 [MonkeySub], sub_250 [MonkeySub], sub_400 [MonkeySub], sub_420_close [MonkeySub], sub_420_last [MonkeySub], sub_420_strong [MonkeySub], sub_upgrades_r30 [MonkeySub]
- `pending/super` (11): super_400 [SuperMonkey], super_420_close [SuperMonkey], super_420_last [SuperMonkey], super_420_strong [SuperMonkey], super_500 [SuperMonkey], super_502 [SuperMonkey], super_502_close [SuperMonkey], super_502_last [SuperMonkey], super_502_strong [SuperMonkey], super_520 [SuperMonkey], super_upgrades_r30 [SuperMonkey]
- `pending/super_old` (11): super_400 [SuperMonkey], super_420_close [SuperMonkey], super_420_last [SuperMonkey], super_420_strong [SuperMonkey], super_500 [SuperMonkey], super_502 [SuperMonkey], super_502_close [SuperMonkey], super_502_last [SuperMonkey], super_502_strong [SuperMonkey], super_520 [SuperMonkey], super_upgrades_r30 [SuperMonkey]
- `pending/super_probe` (1): super_upgrades_r30 [SuperMonkey]
- `pending/t5_maps` (5): map_cornfield_glue_500_r40 [GlueGunner], map_infernal_super_500_r40 [SuperMonkey], map_luminouscove_mermonkey_500_r40 [Mermonkey], map_mesa_ice_500_r40 [IceMonkey], map_scrapyard_druid_500_r40 [map:Scrapyard]
- `pending/village` (5): village_003 [MonkeyVillage], village_004 [MonkeyVillage], village_005 [MonkeyVillage], village_025 [MonkeyVillage], village_205 [MonkeyVillage]
- `pending/village_old` (5): village_003 [MonkeyVillage], village_004 [MonkeyVillage], village_005 [MonkeyVillage], village_025 [MonkeyVillage], village_205 [MonkeyVillage]
- `pending/village_std` (3): village_003_std [MonkeyVillage], village_004_std [MonkeyVillage], village_005_std [MonkeyVillage]
- `rerec_ice` (4): ice_500 [IceMonkey], ice_502 [IceMonkey], ice_520 [IceMonkey], ice_upgrades_r30 [IceMonkey]
- `rerec_sub` (8): sub_050 [MonkeySub], sub_052 [MonkeySub], sub_250 [MonkeySub], sub_400 [MonkeySub], sub_420_close [MonkeySub], sub_420_last [MonkeySub], sub_420_strong [MonkeySub], sub_upgrades_r30 [MonkeySub]

#### RE-RECORD (MK change): 13

- `pending/lives` (3): ninjamonkey_050_mk [Ninja MK (CheaperDoubles/DeadlyTranquility)], ninjamonkey_400_mk [Ninja MK (CheaperDoubles/DeadlyTranquility)], ninjamonkey_500_mk [Ninja MK (CheaperDoubles/DeadlyTranquility)]
- `pending/mk_combo` (1): combo7_ninja_paragon_mk [Ninja MK (CheaperDoubles/DeadlyTranquility)]
- `pending/mk_sub` (3): combo7_ninja_paragon_pop [Ninja MK (CheaperDoubles/DeadlyTranquility)], ninja_paragon_pop [Ninja MK (CheaperDoubles/DeadlyTranquility)], ninjamonkey_400_mks3 [Ninja MK (CheaperDoubles/DeadlyTranquility)]
- `pending/mk_t4` (1): ninjamonkey_400_mk [Ninja MK (CheaperDoubles/DeadlyTranquility)]
- `pending/mk_t5` (2): ninjamonkey_050_mk [Ninja MK (CheaperDoubles/DeadlyTranquility)], ninjamonkey_500_mk [Ninja MK (CheaperDoubles/DeadlyTranquility)]
- `pending/mk_up` (3): dartling_040_mk [Dartling MK EmergencyUnlock], dartling_400_unlock_mk [Dartling MK EmergencyUnlock], ninja_paragon_mk [Ninja MK (CheaperDoubles/DeadlyTranquility)]

#### CASH ONLY (upgrade price): 79

- `(root)` (5): wizard_003, wizard_004, wizard_005, wizard_025, wizard_205
- `pending/_complex` (5): ability_spike_040, ability_spike_050, late_bucc_500_r98, late_spike_050_r98, late_wizard_005_r98
- `pending/bucc` (9): bucc_200, bucc_205, bucc_300, bucc_400, bucc_500, bucc_502, bucc_502_close, bucc_502_last, bucc_502_strong
- `pending/bucc_old` (9): bucc_200, bucc_205, bucc_300, bucc_400, bucc_500, bucc_502, bucc_502_close, bucc_502_last, bucc_502_strong
- `pending/glue` (1): glue_052
- `pending/lives` (11): map_downstream_bucc_204_r40, map_mesa_wizard_204_r40, map_sunkencolumns_wizard_024_r40, map_tinkerton_wizard_204_r40, monkeybuccaneer_400_mk, monkeybuccaneer_500_mk, spikefactory_040_mk, spikefactory_050_mk, wizard_003, wizardmonkey_004_mk, wizardmonkey_005_mk
- `pending/maptowers` (4): map_downstream_bucc_204_r40, map_mesa_wizard_204_r40, map_sunkencolumns_wizard_024_r40, map_tinkerton_wizard_204_r40
- `pending/mk_ab` (2): spikefactory_040_ab_mk, spikefactory_050_ab_mk
- `pending/mk_maptowers` (1): map_downstream_bucc_204_mk
- `pending/mk_sub` (5): monkeybuccaneer_400_mks7, spike_paragon_pop, spikefactory_040_mks0, wizard_paragon_pop, wizardmonkey_004_mks0
- `pending/mk_t4` (3): monkeybuccaneer_400_mk, spikefactory_040_mk, wizardmonkey_004_mk
- `pending/mk_t5` (3): monkeybuccaneer_500_mk, spikefactory_050_mk, wizardmonkey_005_mk
- `pending/mk_up` (3): monkeybuccaneer_202_mk, spike_paragon_mk, wizard_paragon_mk
- `pending/modes` (1): mode_hard_magiconly_wizard_204
- `pending/paragon` (2): spike_paragon_r40, wizard_paragon_r40
- `pending/spike` (4): spike_040, spike_050, spike_052, spike_250
- `pending/spike_old` (4): spike_040, spike_050, spike_052, spike_250
- `pending/t5_maps` (1): map_spiceislands_bucc_500_r40
- `pending/wizard` (6): wizard_003, wizard_004, wizard_005, wizard_025, wizard_205, wizard_205_village_r102

#### no scenario: 49

- `(root)` (14): boomerang_paragon_r90_t, dart_r1, dart_r1_angles, menu_jukebox, menu_monkeys_magic, menu_stats, silas_l03_rstack, sky_300_wl, sky_320_wf, sky_320_wl, sky_420_strong_ot, sky_fm, sniper_paragon_r40_po, sniper_paragon_r40_rs
- `pending/_desperado_g` (5): desperado_005g, desperado_005h, desperado_025g, desperado_032g, desperado_040g
- `pending/_sanct_check` (9): hero_maps2__map_sanctuary_rosalia_l10_r40, hero_maps__map_sanctuary_geraldo_l10_r40, hero_maps_bm__map_sanctuary_rosalia_l10_r40, lives__map_sanctuary_dart_205_r40, lives__map_sanctuary_ice_204_r40, maps__map_sanctuary_dart_205_r40, maptowers__map_sanctuary_ice_204_r40, mk_maps__map_sanctuary_dart_205_mk, t5_maps__map_sanctuary_dartling_500_r40
- `pending/druid_old` (1): druid_052_prev
- `pending/druid_probe` (3): druid_052w, druid_300b, druid_320w
- `pending/heli_old` (1): heli_050_unseeded
- `pending/maps_old` (3): map_ancientportal_dart_205_r40_spot1, map_erosion_dart_205_r40_spot2, map_muddypuddles_dart_205_r40_spot1
- `pending/maptowers_probe` (1): map_winterpark_beast_204_r40_gy
- `pending/paragon_probe` (4): engineer_502_rotprobe_1258, sniper_paragon_r40_pool, sniper_paragon_r40_tg, sniper_paragon_r40_ti
- `pending/quincy_probe` (3): dart_005_cm, moab_dart_502_r60_cm, quincy_l12_r60_cm
- `pending/rerec` (1): dart_paragon_deg_r40.old
- `pending/super_old` (4): super_032_noAT, super_420_close_unseeded, super_420_last_unseeded, super_420_strong_unseeded

#### VALID (stay valid): 2829

Every recording not named above. Per set (valid / total):

- Entirely valid: `pending/_desperado_q` (2), `pending/_engineer_m` (2), `pending/_sniper_x` (2), `pending/_tack_d` (1), `pending/_test` (4), `pending/ace` (26), `pending/ace_old` (25), `pending/adora` (3), `pending/alch` (35), `pending/beast` (35), `pending/benjamin` (3), `pending/boss` (2), `pending/churchill` (3), `pending/corvus` (2), `pending/druid` (35), `pending/engineer` (34), `pending/engineer_open` (1), `pending/ezili` (3), `pending/farm` (25), `pending/farm_old` (25), `pending/farm_std` (1), `pending/glue_open` (1), `pending/gwen` (5), `pending/heli` (27), `pending/hero_new` (1), `pending/hero_rerec` (1), `pending/jones` (3), `pending/logs` (3), `pending/map_features` (5), `pending/map_features_new` (1), `pending/map_features_suspect` (2), `pending/mapdump` (75), `pending/maps_probe` (6), `pending/merge` (17), `pending/moab` (5), `pending/mortar` (27), `pending/ninja` (35), `pending/obyn` (3), `pending/powers` (14), `pending/probe_bf` (1), `pending/psi` (3), `pending/quincy` (14), `pending/sauda` (3), `pending/tack` (26), `rerec_engineer` (34), `rerec_tack` (25)
- Partly valid: `(root)` (232/272), `pending/_complex` (122/159), `pending/_old_top_hold2` (9/11), `pending/_place` (29/30), `pending/bomb` (34/35), `pending/bucc` (10/36), `pending/bucc_old` (10/33), `pending/combo` (12/17), `pending/combo_open` (2/3), `pending/dartling` (24/27), `pending/desperado` (27/35), `pending/druid_old` (34/35), `pending/druid_probe` (5/8), `pending/geraldo` (18/21), `pending/glue` (11/34), `pending/heli_old` (25/26), `pending/hero_levels` (194/285), `pending/hero_maps` (27/37), `pending/hero_maps10` (7/9), `pending/hero_maps11` (7/9), `pending/hero_maps2` (50/65), `pending/hero_maps3` (6/9), `pending/hero_maps4` (6/9), `pending/hero_maps5` (8/9), `pending/hero_maps6` (7/9), `pending/hero_maps7` (4/6), `pending/hero_maps8` (7/9), `pending/hero_maps9` (6/9), `pending/hero_maps_bm` (6/14), `pending/hero_maps_mk` (4/6), `pending/hero_maps_mk2` (7/9), `pending/ice` (22/26), `pending/lives` (326/400), `pending/maps` (81/82), `pending/maps_old` (1/4), `pending/maptowers` (77/96), `pending/maptowers_probe` (7/8), `pending/mk` (23/25), `pending/mk_ab` (19/25), `pending/mk_combo` (12/19), `pending/mk_hero` (36/52), `pending/mk_maps` (81/82), `pending/mk_maptowers` (22/26), `pending/mk_rr` (2/3), `pending/mk_sub` (65/92), `pending/mk_t4` (57/74), `pending/mk_t5` (55/75), `pending/mk_up` (81/98), `pending/modes` (11/12), `pending/paragon` (6/12), `pending/paragon_probe` (2/10), `pending/quincy_probe` (2/5), `pending/silas` (2/3), `pending/sniper` (30/35), `pending/spike` (25/29), `pending/spike_old` (21/25), `pending/sub` (26/35), `pending/super` (24/35), `pending/super_old` (22/37), `pending/t5_maps` (19/25), `pending/village` (20/25), `pending/village_old` (20/25), `pending/village_std` (1/4), `pending/wizard` (30/36), `rerec_ice` (21/25), `rerec_sub` (24/32)
- Nothing valid: `_probe` (1), `pending/_desperado_g` (5), `pending/_sanct_check` (9), `pending/brickell` (3), `pending/dand` (3), `pending/etienne` (3), `pending/long` (3), `pending/mermonkey` (35), `pending/mermonkey_old` (34), `pending/pat` (3), `pending/probe_sr` (2), `pending/rerec` (1), `pending/rosalia` (3), `pending/sky` (39), `pending/sky_open` (1), `pending/super_probe` (1)

## (c) New content that needs new scenarios

- **Bloonscrapper** (new Support tower, $850, range 36, radius 8, 64 tier models, no paragon). It needs
  adding to TOWERS / the game_data exporter, which still exports 44 towers. Upgrades, with price and
  0-based tier:
  - Path 1: Suckier 350, Heavy Duty Suction 450, Xenofitted Bloonchipper 2500, Super Warp Funnel 9500,
    Omni-scrapper 43210.
  - Path 2: Wider Maw 200, Metal Muncher 500, Scrap Chomper 1200, Scrap Belcher 7200, Molten Maw 50000.
  - Path 3: Long Range Suck 150, Larger Capacity 650, All-Terrain Vac 1100, Red-Activated Grind Engine
    3000, Roving Instrument Of Termination 48000.
  - New model types: BloonscrapperModel, BloonscrapperDisplayBehavior, BloonscrapperAbilityBehavior,
    AddToScrapper, ScrapProjectile, ScrapToCash, HoverMovement, FilterConeAngle (286),
    AbilityShareCooldownWithAbility, and others.
  - Scenarios: a full per-tower set like `glue`/`spike` (about 35: every crosspath tier up to 5,
    abilities, cash from scrap), plus MK and map sets. Pet `TPetBloonscrapperBloonchipper` (Trophy
    Store).
- **Scrapyard Derby** (new map, with the removal-cost-increase mechanic) and the reworked **Scrapyard**:
  map/mapdump/maptowers scenarios for both.
- **New Monkey Knowledge (11)**, each needing an `mk` scenario with its bit (`mk_masks`):
  - Military: Explosive Entry (bit 30), Comortarated Strike (31, an activated ability).
  - Magic: Coral Sharpening (22), Make a Splash (23), The Ocean's Chosen (24).
  - Support: United In Our Differences (22), The Early Bird (23), Philosoraptors (24), Suns Enlighten
    (25, Sun Temple), Laser Beam Sharks (26), Degrees Of Insight (27, UI only: paragon degree
    prediction).
  - New model types for them: ComortaratedStrike(Mod), TheOceansChosenBehavior, TheEarlyBird,
    PhilosoraptorSimulationBehavior, RateMultiplierPerTower, SupportStackingProjectileSize,
    EmissionArcCountBuff, PlacementAreaTypeRangeBuffMod, ShowSunTempleSacrificeStatsMod,
    ShowParagonDegreePredictionMod, IncreaseTowersFireRate/PierceBehavior, FilterInLoneTower,
    FilterInTowerByCount, FilterInTowerHighestTierFirst.
- Changed engine behaviours worth fresh probes, beyond re-recording: Windlash (Skywarden 3xx), Sun Temple
  cash (Super 4xx/5xx), Rosalia's supports and discount zones, Desperado/Buccaneer cash on pop,
  Emergency Unlock toggle, Deadly Tranquility.
- Cosmetic only: 10 Trophy items (avatars 140-143, banners 68-69, holiday pops, Churchill reindeer pet,
  Silas polar bear pet, Bloonchipper pet) and 9 emotes.

## (d) Recorder / MelonLoader / native addresses on 58.0

**Why recording stopped.** It isn't MelonLoader. Steam's console_log shows that each of the three
`steam://rungameid/960090` launches (16:19, 16:22, 16:26) went to `LaunchApp changed task to ShowEula
... waiting for user response`. 58.0 ships a new EULA (`960090_eula_0`), so BloonsTD6.exe never
started. That is why there is no MelonLoader/Latest.log and no "App Running" in content_log after
14:42. **The user has to accept the EULA in Steam once** (an agent must not accept terms). Then:

1. **MelonLoader 0.7.3** (version.dll proxy, still installed) should start. The new GameAssembly hash
   makes it regenerate `MelonLoader/Il2CppAssemblies` (from 2026-10-26, 57.4) with Cpp2IL and
   Il2CppInterop. That takes a few minutes and downloads the Unity 6000.3.28f1 base libraries (needs
   internet). The metadata is still v39 (`global-metadata.dat` header 0x27), the same as 57.4, so
   0.7.3 should cope. If the run fails, update MelonLoader to the latest 0.7.x. Btd6ModHelper/UpdaterPlugin
   in Plugins/Mods may need their 58.0 versions (moving DisabledMods aside avoids that).
2. **SimRecorder**: rebuild with `NO_INSTALL=1 sh tools/mod/build.sh`, then install, against the new
   interop. It uses no fixed native addresses: Harmony patches go by name, and the GameAssembly RVAs it
   prints come from `il2cpp_class_get_method_from_name` at run time. 45 of its 47 patched or nameof'd
   members still exist in 58.0. **WindlashBehavior.StartStage1 and WindlashBehavior.OnDestroy are gone**
   (new: AddWindMutator; `Process` and `Initialise` remain), so those two lines won't compile until
   they are retargeted. Also check the uses of types that were removed: `BonusCashZoneModel` (1
   mention in SimRecorder.cs; the Sun Temple's cash now comes through CashIncreaseModel) and
   `BloonsInRangeAttackSpeedModel`.
3. **MK masks**: add the new bits for "all MK" (see a) and new `mk_masks` for the new MK scenarios.
4. **Native addresses** (research notes, `@0x...` comments: ~1300 in .rs, ~1070 in docs/research,
   methods_live.tsv, the Ghidra project): all of them are 57.4-Steam VAs and stale in 58.0. Nothing reads
   them at run time. The tools re-derive them by name. `tools/il2cpp/decompile.py` notices the new
   GameAssembly stamp, moves ghidra_tmp/ghidra_proj aside and rebuilds (a few minutes). Setup's
   `metadata` step already regenerates methods-all.jsonl, field_offsets.json, types.jsonl and
   setter_schemas.json for 58.0 (it ran cleanly; 1046 of 1048 setter schemas moved address, 32 new, 2
   gone). Re-derive old VERIFIED-DISASM notes by method name only when a change needs it.
5. record.sh needs no change (it still launches Steam's URI; output and Latest.log paths are the
   same).

Effort: half a day for the user's EULA click, ML regeneration, the SimRecorder fix and rebuild, and
one smoke recording. Re-recording (b): about 750 runs (655 + 13 + 79 if cash is checked).
At the current back-to-back pace (~1 run/min plus launch) that is roughly 12-15 h of hands-off
recording, done set by set.

## Rollback facts (for the record; not chosen)

- Steam offers no 57.4 beta branch. The appinfo branches are public (27023642), `no-discord`
  (26258356, 2026-10-27) and `windows-adreno-test` (26256851). Neither is the build the project matched
  (26122510).
- The exact 57.4 depot is still downloadable by an owner: Steam console (`steam://open/console`) `download_depot
  960090 960091 7090788201417300689`. Its manifest is cached in
  `Steam/depotcache/960091_7090788201417300689.manifest`. It downloads to
  `steamapps/content/app_960090/depot_960091`, which works as a separate frozen install (BTD6 env var,
  launching the exe directly, with steam_appid.txt).
- Auto-update: the appmanifest has `AutoUpdateBehavior 2` (High Priority). Steam can only be set to
  "update when launched". A frozen separate copy is the only reliable way to stay on an old build, and NK
  servers may refuse old versions for online features.

## Effort to move to 58.0 (estimate)

1. Setup fixes (decode helper, store menu, version_diff noise keys): 1-2 h. **Urgent**: players on
   58.0 can't set up until they ship.
2. Recorder: EULA (user), ML regeneration, SimRecorder Windlash fix and rebuild: about half a day.
3. Data: re-extract, raise BTD6_VERSION to 58.0, add Bloonscrapper to the exported towers. Numeric
   balance changes then flow through game.json.
4. Behaviour changes needing code (Rosalia supports/discounts/move-speed/sell-value, Sun Temple cash, Windlash,
   Desperado/Bucc cash on pop, Etienne throw marker, Masqued Macaque ability block, MK reworks): 2-4
   days with re-recordings.
5. Re-recording ~750 runs: 12-15 h of recording, overlapping with 4.
6. New content (Bloonscrapper exact, Scrapyard Derby/Scrapyard, 11 MK): about 1-2 weeks, on the
   one-tower-at-a-time workflow.


## Appendix A: every changed tower/hero value (game.json, noise removed)

Format: tiers (or hero levels)  path: 57.4 -> 58.0. Lines with no tier are upgrade prices.

```
== DartMonkey: 10 raw diffs, 1 distinct
   040,041,042,050,051,052,140,150,240,250  .attacks[].weapons[].rate: 0.23868750035762787 -> 0.47737500071525574
== BombShooter: 2 raw diffs, 2 distinct
   paragon.tier  .abilities[].activate[].attacks[].weapons[].projectile.on_exhaust[].projectile.damage: 150000.0 -> 200000.0
   032  .attacks[].weapons[].projectile.on_contact[].projectile.tag_mods[].add: 4.0 -> 3.0
== SniperMonkey: 30 raw diffs, 3 distinct
   040,041,042,050,051,052,140,150,240,250  .abilities[].ammo.shots: 6 -> 24
   040,041,042,050,051,052,140,150,240,250  .attacks[].weapons[].projectile.on_contact[].projectile.pierce: 5.0 -> 3.0
   040,041,042,050,051,052,140,150,240,250  .attacks[].weapons[].projectile.on_contact[].projectile.shinobi_base: 5.0 -> 3.0
== IceMonkey: 40 raw diffs, 4 distinct
   004,005,014,015,024,025,040,041,042,050,051,052,104,105,140,150,204,20  .upgrade_fx: "UpgradeEffect" -> "UpgradeEffectTier5"
   301,302,401,402  .attacks[].weapons[].projectile.effects[].projectile.lifespan: 0.07999999821186066 -> 0.1080000028014183
   500,510,520  .attacks[].weapons[].projectile.effects[].projectile.lifespan: 0.1599999964237213 -> 0.11999999731779099
   501,502  .attacks[].weapons[].projectile.effects[].projectile.lifespan: 0.1599999964237213 -> 0.16200000047683716
== GlueGunner: 133 raw diffs, 10 distinct
   000,010,020,030,040,050,100,110,120,130,140,150,200,210,220,230,240,25  .attacks[].weapons[].projectile.effects[].lifespan: 11.0 -> 9.0
   020,030,040,050,120,130,140,150,220,230,240,250,320,420,500,510,520  .attacks[].weapons[].projectile.on_contact[].projectile.effects[].lifespan: 11.0 -> 9.0
   040,050,140,150,240,250  .abilities[].activate[].attacks[].weapons[].projectile.effects[].lifespan: 11.0 -> 9.0
   400,410,420,500,510,520  .attacks[].weapons[].projectile.effects[].projectile.age_lifespan: 7.699999809265137 -> 6.300000190734863
   400,410,420,500,510,520  .attacks[].weapons[].projectile.effects[].projectile.lifespan: 7.699999809265137 -> 6.300000190734863
   420,500,510,520  .attacks[].weapons[].projectile.on_contact[].projectile.effects[].projectile.age_lifespan: 7.699999809265137 -> 6.300000190734863
   420,500,510,520  .attacks[].weapons[].projectile.on_contact[].projectile.effects[].projectile.lifespan: 7.699999809265137 -> 6.300000190734863
   500,501,502,510,520  .attacks[].weapons[].projectile.effects[].projectile.damage: 15.0 -> 10.0
   500,501,502,510,520  .attacks[].weapons[].projectile.on_contact[].projectile.effects[].projectile.damage: 15.0 -> 10.0
     .upgrades[].cost: 4500 -> 6000
== WizardMonkey: 2 raw diffs, 2 distinct
     .upgrades[].cost: 1500 -> 1300
     .upgrades[].cost: 2800 -> 3000
== SuperMonkey: 20 raw diffs, 2 distinct
   400,401,402,410,420,500,501,502,510,520  .temple.groups[].muts[].cash_zones[len]: 1 -> 0
   400,401,402,410,420,500,501,502,510,520  .temple.groups[].muts[].supports[len]: 0 -> 1
== SpikeFactory: 2 raw diffs, 2 distinct
     .upgrades[].cost: 7000 -> 8000
     .upgrades[].cost: 41000 -> 45000
== MonkeyVillage: 15 raw diffs, 1 distinct
   003,004,005,013,014,015,023,024,025,103,104,105,203,204,205  .supports[].mult: 1.5 -> 0.5
== Desperado: 75 raw diffs, 8 distinct
   004,014,024,104,204  .attacks[].weapons[].projectile.knockback.moabMultiplier: 1.5 -> 1.0
   005,015,025,105,205  .attacks[].weapons[].projectile.knockback.moabMultiplier: 3.0 -> 2.0
   040,041,042,050,051,052,140,150,240,250  .abilities[].activate[].attacks[].weapons[].projectile.effects[len]: 1 -> 2
   040,041,042,050,051,052,140,150,240,250  .abilities[].activate[].attacks[].weapons[].projectile.effects[].damage: 2.0 -> 1.0
   040,041,042,050,051,052,140,150,240,250  .attacks[].weapons[].projectile.effects[len]: 1 -> 2
   040,041,042,050,051,052,140,150,240,250  .attacks[].weapons[].projectile.effects[].damage: 2.0 -> 1.0
   050,051,052,150,250  .abilities[].activate[].attacks[].weapons[].crit_roll[]: 8.0 -> 6.0
   050,051,052,150,250  .attacks[].weapons[].crit_roll[]: 8.0 -> 6.0
== DartlingGunner: 11 raw diffs, 2 distinct
   050,051,052,150,250  .abilities[].activate[].attacks[].weapons[].projectile.on_contact[].projectile.tag_mods[].add: 250.0 -> 200.0
     .upgrades[].cost: 65000 -> 55000
== Skywarden: 842 raw diffs, 76 distinct
   000,010,020,030,040,050,100,110,120,130,140,150,200,210,220,230,240,25  .attacks[].weapons[].projectile.pierce: 4.0 -> 3.0
   000,010,020,030,040,050,100,110,120,130,140,150,200,210,220,230,240,25  .attacks[].weapons[].projectile.shinobi_base: 4.0 -> 3.0
   000,001,002,003,004,005,010,011,012,013,014,015,020,021,022,023,024,02  .stance.range: 1.350000023841858 -> 1.25
   001,002,003,004,011,012,013,014,021,022,023,024,031,032,041,042,051,05  .attacks[].weapons[].projectile.pierce: 6.0 -> 5.0
   001,002,003,004,011,012,013,014,021,022,023,024,031,032,041,042,051,05  .attacks[].weapons[].projectile.shinobi_base: 6.0 -> 5.0
   003,004,005,013,014,015,103,104,105,203,204,205  .attacks[].weapons[].projectile.chill: 2.0 -> 3.0
   003,004,013,014,103,104,203,204  .attacks[].weapons[].projectile.chill_shrapnel.projectile.pierce: 3.0 -> 2.5
   003,004,013,014,103,104,203,204  .attacks[].weapons[].projectile.chill_shrapnel.projectile.shinobi_base: 3.0 -> 2.5
   004,005,014,015,104,105,204,205  .attacks[].weapons[].projectile.state_emits[].projectile.age_random[]: 120 -> 360
   004,005,014,015,104,105,204,205  .attacks[].weapons[].projectile.state_emits[].projectile.age_random[]: 240 -> 480
   004,005,014,015,104,105,204,205  .attacks[].weapons[].projectile.state_emits[].projectile.lifespan: 3.0 -> 7.0
   005,015,105,205  .attacks[].weapons[].projectile.chill_shrapnel.count: 2 -> 10
   005,015,105,205  .attacks[].weapons[].projectile.chill_shrapnel.projectile.damage: 6.0 -> 12.0
   005,015,105,205  .attacks[].weapons[].projectile.chill_shrapnel.projectile.effects[].lifespan: 1.5 -> 3.0
   005,015,105,205  .attacks[].weapons[].projectile.chill_shrapnel.projectile.pierce: 3.0 -> 5.0
   005,015,105,205  .attacks[].weapons[].projectile.chill_shrapnel.projectile.shinobi_base: 3.0 -> 5.0
   005,015,025,105,205  .attacks[].weapons[].projectile.pierce: 6.0 -> 10.0
   005,015,025,105,205  .attacks[].weapons[].projectile.shinobi_base: 6.0 -> 10.0
   005,015,105,205  .attacks[].weapons[].projectile.state_mods[].add: 8.0 -> 12.0
   005,015,105,205  .attacks[].weapons[].projectile.tag_mods[len]: 0 -> 1
   010,011,012,013,014,015,020,021,022,023,024,025,030,031,032,040,041,04  .damage_speed.max_stacks: 20 -> 15
   020,030,040,050,120,130,140,150,220,230,240,250,320,420,520  .attacks[].weapons[].projectile.on_exhaust[].projectile.pierce: 4.0 -> 3.0
   020,030,040,050,120,130,140,150,220,230,240,250,320,420,520  .attacks[].weapons[].projectile.on_exhaust[].projectile.shinobi_base: 4.0 -> 3.0
   021,022,023,024,031,032,041,042,051,052  .attacks[].weapons[].projectile.on_exhaust[].projectile.pierce: 6.0 -> 5.0
   021,022,023,024,031,032,041,042,051,052  .attacks[].weapons[].projectile.on_exhaust[].projectile.shinobi_base: 6.0 -> 5.0
   023,024,025  .attacks[].weapons[].projectile.on_exhaust[].projectile.chill: 2.0 -> 3.0
   023,024  .attacks[].weapons[].projectile.on_exhaust[].projectile.chill_shrapnel.projectile.pierce: 3.0 -> 2.5
   023,024  .attacks[].weapons[].projectile.on_exhaust[].projectile.chill_shrapnel.projectile.shinobi_base: 3.0 -> 2.5
   024,025  .attacks[].weapons[].projectile.on_exhaust[].projectile.state_emits[].projectile.age_random[]: 120 -> 360
   024,025  .attacks[].weapons[].projectile.on_exhaust[].projectile.state_emits[].projectile.age_random[]: 240 -> 480
   024,025  .attacks[].weapons[].projectile.on_exhaust[].projectile.state_emits[].projectile.lifespan: 3.0 -> 7.0
   024  s[].weapons[].projectile.on_exhaust[].projectile.state_emits[].projectile.on_exhaust[].projectile.shinobi_base: 6.0 -> 5.0
   025  .attacks[].weapons[].projectile.on_exhaust[].projectile.chill_shrapnel.count: 2 -> 10
   025  .attacks[].weapons[].projectile.on_exhaust[].projectile.chill_shrapnel.projectile.damage: 6.0 -> 12.0
   025  .attacks[].weapons[].projectile.on_exhaust[].projectile.chill_shrapnel.projectile.effects[].lifespan: 1.5 -> 3.0
   025  .attacks[].weapons[].projectile.on_exhaust[].projectile.chill_shrapnel.projectile.pierce: 3.0 -> 5.0
   025  .attacks[].weapons[].projectile.on_exhaust[].projectile.chill_shrapnel.projectile.shinobi_base: 3.0 -> 5.0
   025  .attacks[].weapons[].projectile.on_exhaust[].projectile.pierce: 6.0 -> 10.0
   025  .attacks[].weapons[].projectile.on_exhaust[].projectile.shinobi_base: 6.0 -> 10.0
   025  s[].weapons[].projectile.on_exhaust[].projectile.state_emits[].projectile.on_exhaust[].projectile.shinobi_base: 6.0 -> 10.0
   025  .attacks[].weapons[].projectile.on_exhaust[].projectile.state_mods[].add: 8.0 -> 12.0
   025  .attacks[].weapons[].projectile.on_exhaust[].projectile.tag_mods[len]: 0 -> 1
   030,031,032,040,041,042,050,051,052,130,140,150,230,240,250  .attacks[].weapons[].projectile.on_exhaust[].projectile.galvanize[]: 2.0 -> 3.0
   030,031,032,040,041,042,050,051,052,130,140,150,230,240,250  .attacks[].weapons[].projectile.on_exhaust[].projectile.galvanize[]: 3.0 -> 2.0
   030,040,050,130,140,150,230,240,250  .attacks[].weapons[].projectile.on_exhaust[].projectile.galvanize_chain.projectile.pierce: 4.0 -> 3.0
   030,040,050,130,140,150,230,240,250  .attacks[].weapons[].projectile.on_exhaust[].projectile.galvanize_chain.projectile.shinobi_base: 4.0 -> 3.0
   031,032,041,042,051,052  .attacks[].weapons[].projectile.on_exhaust[].projectile.galvanize_chain.projectile.pierce: 6.0 -> 5.0
   031,032,041,042,051,052  .attacks[].weapons[].projectile.on_exhaust[].projectile.galvanize_chain.projectile.shinobi_base: 6.0 -> 5.0
   103  .attacks[].weapons[].projectile.pierce: 8.0 -> 7.0
   103  .attacks[].weapons[].projectile.shinobi_base: 8.0 -> 7.0
   203  .attacks[].weapons[].projectile.pierce: 11.0 -> 10.0
   203  .attacks[].weapons[].projectile.shinobi_base: 11.0 -> 10.0
   300,310,400,410,500,510  .attacks[].weapons[].projectile.windlash.arrow.pierce: 4.0 -> 3.0
   300,310,400,410,500,510  .attacks[].weapons[].projectile.windlash.arrow.shinobi_base: 4.0 -> 3.0
   300,301,302,310,400,401,402,410,500,501,502,510  .attacks[].weapons[].projectile.windlash.duration: 2.0 -> 3.0
   300,301,302,310,400,401,402,410,500,501,502,510  .attacks[].weapons[].projectile.windlash.vacuum.exclude_tags[len]: 0 -> 1
   300,301,302,310,400,401,402,410,500,501,502,510  .attacks[].weapons[].projectile.windlash.vacuum.filters[len]: 0 -> 1
   300,310,400,410,500,510  .attacks[].weapons[].projectile.windlash.vacuum.pierce: 4.0 -> 3.0
   300,310,400,410,500,510  .attacks[].weapons[].projectile.windlash.vacuum.shinobi_base: 4.0 -> 3.0
   301,302,401,402,501,502  .attacks[].weapons[].projectile.windlash.arrow.pierce: 6.0 -> 5.0
   301,302,401,402,501,502  .attacks[].weapons[].projectile.windlash.arrow.shinobi_base: 6.0 -> 5.0
   301,302,401,402,501,502  .attacks[].weapons[].projectile.windlash.vacuum.pierce: 6.0 -> 5.0
   301,302,401,402,501,502  .attacks[].weapons[].projectile.windlash.vacuum.shinobi_base: 6.0 -> 5.0
   320,420,520  .attacks[].weapons[].projectile.on_exhaust[].projectile.windlash.arrow.pierce: 4.0 -> 3.0
   320,420,520  .attacks[].weapons[].projectile.on_exhaust[].projectile.windlash.arrow.shinobi_base: 4.0 -> 3.0
   320,420,520  .attacks[].weapons[].projectile.on_exhaust[].projectile.windlash.duration: 2.0 -> 3.0
   320,420,520  .attacks[].weapons[].projectile.on_exhaust[].projectile.windlash.vacuum.exclude_tags[len]: 0 -> 1
   320,420,520  .attacks[].weapons[].projectile.on_exhaust[].projectile.windlash.vacuum.filters[len]: 0 -> 1
   320,420,520  .attacks[].weapons[].projectile.on_exhaust[].projectile.windlash.vacuum.pierce: 4.0 -> 3.0
   320,420,520  .attacks[].weapons[].projectile.on_exhaust[].projectile.windlash.vacuum.shinobi_base: 4.0 -> 3.0
   500,501,502,510  .attacks[].weapons[].projectile.damage: 5.0 -> 3.0
   500,501,502,510  .attacks[].weapons[].projectile.windlash.arrow.damage: 5.0 -> 3.0
   502  .attacks[].weapons[].projectile.state_mods[].add: 5.0 -> 3.0
   502  .attacks[].weapons[].projectile.windlash.arrow.state_mods[].add: 5.0 -> 3.0
   520  .attacks[].weapons[].projectile.on_exhaust[].projectile.damage: 5.0 -> 3.0
   520  .attacks[].weapons[].projectile.on_exhaust[].projectile.windlash.arrow.damage: 5.0 -> 3.0
== MonkeySub: 20 raw diffs, 6 distinct
   050,051,052,150,250  .abilities[].activate[].attacks[].weapons[].projectile.on_exhaust[].projectile.ignore_blockers: true -> false
   050,051,052,150,250  .abilities[].name: "First Strike Capability" -> "Preemp First Strike Capability"
   400,401,402  .attacks[].weapons[].projectile.pierce: 50.0 -> 35.0
   400,401,402  .submerge.attack.weapons[].projectile.pierce: 50.0 -> 35.0
   410,420  .attacks[].weapons[].projectile.pierce: 100.0 -> 85.0
   410,420  .submerge.attack.weapons[].projectile.pierce: 100.0 -> 85.0
== MonkeyBuccaneer: 93 raw diffs, 5 distinct
   040,041,042,140,240,paragon.tier  .abilities[].takedown.increase: false -> true
   040,041,042,050,051,052,140,150,240,250,paragon.tier  .abilities[].takedown.mult: 2.0 -> 1.0
   010,011,012,013,014,015,020,021,022,023,024,025,030,031,032,040,041,04  .attacks[].weapons[].projectile.lifespan: 0.5 -> 0.3499999940395355
     .upgrades[].cost: 425 -> 325
     .upgrades[].cost: 3350 -> 3450
== Mermonkey: 67 raw diffs, 2 distinct
   000,001,002,003,004,005,010,011,012,013,014,015,020,021,022,023,024,02  .water_range: 1.350000023841858 -> 1.2999999523162842
   004,040,400  .upgrade_fx: "UpgradeEffect" -> "UpgradeEffectTier5"
== PatFusty: 36 raw diffs, 10 distinct
   L7,8,9,10  .attacks[].weapons[].alternate.projectile.on_exhaust[].projectile.tag_mods[].add: 2.0 -> 3.0
   L7,8,9,10  .attacks[].weapons[].projectile.on_exhaust[].projectile.tag_mods[].add: 2.0 -> 3.0
   L7,8,9,10  .attacks[].weapons[].projectile.tag_mods[].add: 2.0 -> 3.0
   L11,12,13,14,15  .attacks[].weapons[].alternate.projectile.on_exhaust[].projectile.tag_mods[].add: 2.0 -> 4.0
   L11,12,13,14,15  .attacks[].weapons[].projectile.on_exhaust[].projectile.tag_mods[].add: 2.0 -> 4.0
   L11,12,13,14,15  .attacks[].weapons[].projectile.tag_mods[].add: 2.0 -> 4.0
   L16,17,18  .attacks[].weapons[].projectile.tag_mods[].add: 7.0 -> 8.0
   L19,20  .attacks[].weapons[].alternate.projectile.on_exhaust[].projectile.tag_mods[].add: 8.0 -> 18.0
   L19,20  .attacks[].weapons[].projectile.on_exhaust[].projectile.tag_mods[].add: 8.0 -> 18.0
   L19,20  .attacks[].weapons[].projectile.tag_mods[].add: 7.0 -> 18.0
== AdmiralBrickell: 75 raw diffs, 13 distinct
   L10,11,12  .abilities[].cooldown: 60.0 -> 75.0
   L10,11,12  .abilities[].place_at.projectile.age_lifespan: 120.0 -> 90.0
   L10,11,12  .abilities[].place_at.projectile.lifespan: 120.0 -> 90.0
   L9,10,11  .attacks[].weapons[].projectile.on_exhaust[].projectile.on_contact[].projectile.damage: 7.0 -> 6.0
   L9,10,11  .attacks[].weapons[].projectile.on_exhaust[].projectile.on_contact[].projectile.on_exhaust[].projectile.damage: 7.0 -> 6.0
   L4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .supports[].buff_name: "" -> "BuffIconBrickell"
   L4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .supports[].icon: null -> "BuffIconBrickell"
   L12,13,14,15,16  .attacks[].weapons[].projectile.on_exhaust[].projectile.on_contact[].projectile.damage: 12.0 -> 10.0
   L12,13,14,15,16  .attacks[].weapons[].projectile.on_exhaust[].projectile.on_contact[].projectile.on_exhaust[].projectile.damage: 12.0 -> 10.0
   L13,14,15,16,17  .abilities[].cooldown: 50.0 -> 60.0
   L17,18,19,20  .attacks[].weapons[].projectile.on_exhaust[].projectile.on_contact[].projectile.damage: 22.0 -> 18.0
   L17,18,19,20  .attacks[].weapons[].projectile.on_exhaust[].projectile.on_contact[].projectile.on_exhaust[].projectile.damage: 22.0 -> 18.0
   L18,19,20  .abilities[].cooldown: 40.0 -> 50.0
== Etienne: 26 raw diffs, 3 distinct
   L8,9,10,11,12,13,14,15,16,17,18,19  .attacks[].weapons[].eject[]: 11.0 -> 0.0
   L8,9,10,11,12,13,14,15,16,17,18,19,20  .attacks[].weapons[].eject[]: -3.5999999046325684 -> 0.0
   L20  .attacks[].weapons[].eject[]: 15.899999618530273 -> 0.0
== Rosalia: 515 raw diffs, 50 distinct
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .air.accel: 375.0 -> 475.0
   L1  .air.display: "RosaliaLvl1Grenade" -> "RosaliaLvl1Laser"
   L1,2,3,4,5,6  .air.grounded: true -> false
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .air.rosalia.groupingOffset: 24.0 -> 19.200000762939453
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .air.rosalia.maxSpeed: 84.0 -> 80.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .air.rosalia.movementForceEnd: 165.0 -> 265.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .air.rosalia.movementForceStart: 375.0 -> 475.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .air.rosalia.pursuitDistance: 38.0 -> 30.399999618530273
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .air.rosalia.slowdownRadiusMax: 0.0 -> 20.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .air.slowdown: 0.0 -> 20.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .air.speed: 84.0 -> 80.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .attacks[].range: 40.0 -> 32.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .attacks[].shared_grid_range: 60.0 -> 50.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .attacks[].random_pos.ideal: 24.0 -> 19.200000762939453
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .attacks[].random_pos.max: 60.0 -> 50.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .attacks[].random_position[]: 60.0 -> 50.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .attacks[].range: 60.0 -> 50.0
   L1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .range: 60.0 -> 50.0
   L3,4,5,6,7,8,9,10,11,12,13,14,15  .abilities[].cooldown: 45.0 -> 60.0
   L10,11,12,13,14,15,16,17,18,19,20  .abilities[].activate[].attacks[].weapons[].projectile.kinetic.deploy_r: 30.0 -> 25.0
   L4,5,6,7,8,9,10  .attacks[].weapons[].bir_speed: [0.009999999776482582, 2, 25] -> null
   L6,7,8,9,10,11,12,13,14,15,16  .discount_zones[].bases[len]: 2 -> 6
   L6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .discount_zones[].bases[]: "MonkeyAce" -> "TackShooter"
   L6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .discount_zones[].bases[]: "HeliPilot" -> "MonkeySub"
   L6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .discount_zones[].group: "RosaliaAircraftEffenciency" -> "TinkerTargetDiscount"
   L6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .discount_zones[].tier_cap: 0 -> -1
   L6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .discount_zones[].tier_min: 0 -> -1
   L4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20  .supports[len]: 0 -> 1
   L11,12,13,14,15,16  .attacks[].weapons[].bir_speed: [0.009999999776482582, 2, 40] -> null
   L13,14,15,16,17,18,19,20  .attacks[].weapons[].change_emit.proj.on_exhaust[].projectile.knockback.lifespan: 0.3499999940395355 -> 0.25
   L16,17,18,19,20  .abilities[].cooldown: 30.0 -> 45.0
   L16,17  .abilities[].cooldown: 45.0 -> 30.0
   L17,18,19,20  .attacks[].weapons[].bir_speed: [0.009999999776482582, 2, 60] -> null
   L17,18,19,20  .discount_zones[].bases[len]: 2 -> 8
   L18,19  .abilities[].activate[].attacks[].weapons[].projectile.age_lifespan: 8.199999809265137 -> 8.074999809265137
   L18,19  .abilities[].activate[].attacks[].weapons[].projectile.area_spawn.interval: 15 -> 8
   L18,19  .abilities[].activate[].attacks[].weapons[].projectile.area_spawn.max: 30 -> 60
   L18,19  .abilities[].activate[].attacks[].weapons[].projectile.lifespan: 8.199999809265137 -> 8.074999809265137
   L18,19,20  .abilities[].cooldown: 35.0 -> 30.0
   L18,19  .abilities[].activate[].attacks[].weapons[].projectile.kinetic.explosion.damage: 1500.0 -> 4000.0
   L18,19  .abilities[].activate[].attacks[].weapons[].projectile.kinetic.max_add: 4500 -> 9000
   L18,19  .abilities[].activate[].attacks[].weapons[].projectile.kinetic.max_taken: 6000 -> 12000
   L20  .abilities[].activate[].attacks[].weapons[].projectile.age_lifespan: 8.033334732055664 -> 8.074999809265137
   L20  .abilities[].activate[].attacks[].weapons[].projectile.area_spawn.interval: 5 -> 8
   L20  .abilities[].activate[].attacks[].weapons[].projectile.area_spawn.max: 90 -> 60
   L20  .abilities[].activate[].attacks[].weapons[].projectile.lifespan: 8.033334732055664 -> 8.074999809265137
   L20  .abilities[].activate[].attacks[].weapons[].projectile.kinetic.max_add: 12000 -> 9000
   L20  .abilities[].activate[].attacks[].weapons[].projectile.kinetic.max_taken: 16000 -> 12000
   L20  .discount_zones[len]: 2 -> 1
   L5  .air.display: "RosaliaLvl5Laser" -> "RosaliaLvl5Grenade"
== DanDMonke: 252 raw diffs, 41 distinct
   L9,10,11,12  .abilities[].morph_self.tier.attacks[].weapons[].rate: 1.0 -> 0.8500000238418579
   L10  .abilities[].supports[].radius: 30.0 -> null
   L9,10,11,12,13,14,15,16,17  .attacks[].weapons[].alternate.priority: 1 -> 0
   L3,4,5,6,7,9,10  .attacks[].weapons[].alternate.projectile.pierce: 6.0 -> 5.0
   L3,4,5,6,7,9,10  .attacks[].weapons[].alternate.projectile.shinobi_base: 6.0 -> 5.0
   L8,9,10,11,12,13,14,15,16,17,18,19,20  .attacks[].weapons[].alternates[].interval: 4 -> 5
   L8,9,10,11,12,13,14,15,16,17,18,19,20  .attacks[].weapons[].alternates[].priority: 0 -> 3
   L8,9,10  .attacks[].weapons[].alternates[].projectile.pierce: 6.0 -> 5.0
   L8,9,10  .attacks[].weapons[].alternates[].projectile.shinobi_base: 6.0 -> 5.0
   L8,9,10,11,12,13,14,15,16,17,18,19,20  .attacks[].weapons[].alternates[].priority: 2 -> 4
   L9,10,11,12,13,14,15,16,17  .attacks[].weapons[].alternates[].priority: 1 -> 0
   L2,3,4,5,6,7,8,9,10  .attacks[].weapons[].projectile.pierce: 6.0 -> 5.0
   L2,3,4,5,6,7,8,9,10  .attacks[].weapons[].projectile.shinobi_base: 6.0 -> 5.0
   L11,12,13,14,15  .abilities[].morph_self.tier.abilities[].on_activate[].projectile.on_interval.projectile.damage: 3.0 -> 2.0
   L11,12,13,14,15  .abilities[].on_activate[].projectile.on_interval.projectile.damage: 3.0 -> 2.0
   L11,12,13,14,15,16,17,18,19,20  .abilities[].supports[].radius: 34.5 -> null
   L11,12,13,14  .attacks[].weapons[].alternate.projectile.pierce: 8.0 -> 6.0
   L11,12,13,14  .attacks[].weapons[].alternate.projectile.shinobi_base: 8.0 -> 6.0
   L11,12,13,14  .attacks[].weapons[].alternates[].projectile.pierce: 8.0 -> 6.0
   L11,12,13,14  .attacks[].weapons[].alternates[].projectile.shinobi_base: 8.0 -> 6.0
   L11,12,13,14  .attacks[].weapons[].projectile.pierce: 8.0 -> 6.0
   L11,12,13,14  .attacks[].weapons[].projectile.shinobi_base: 8.0 -> 6.0
   L13,14,15,16,17  .attacks[].weapons[].alternate.emission.over_time[]: 2.0 -> 3.0
   L13,14,15,16,17  .attacks[].weapons[].alternates[].emission.over_time[]: 2.0 -> 3.0
   L15,16,17,18,19,20  .attacks[].weapons[].alternate.projectile.pierce: 10.0 -> 8.0
   L15,16,17,18,19,20  .attacks[].weapons[].alternate.projectile.shinobi_base: 10.0 -> 8.0
   L15,16,17,18,19,20  .attacks[].weapons[].alternates[].projectile.pierce: 10.0 -> 8.0
   L15,16,17,18,19,20  .attacks[].weapons[].alternates[].projectile.shinobi_base: 10.0 -> 8.0
   L15,16,17,18,19,20  .attacks[].weapons[].projectile.pierce: 10.0 -> 8.0
   L15,16,17,18,19,20  .attacks[].weapons[].projectile.shinobi_base: 10.0 -> 8.0
   L17,18,19,20  .abilities[].morph_self.tier.abilities[].cooldown: 60.0 -> 45.0
   L18,19,20  .abilities[].morph_self.tier.attacks[].weapons[].rate: 0.75 -> 0.6499999761581421
   L18,19,20  .attacks[].weapons[].alternate.priority: 0 -> 2
   L18,19,20  .attacks[].weapons[].alternates[].priority: 0 -> 1
   L18,19,20  .attacks[].weapons[].alternates[].priority: 0 -> 2
   L20  .attacks[].weapons[].alternates[].projectile.damage: 20.0 -> 6.0
   L3,4,5,6,7  .attacks[].weapons[].alternate.interval: 4 -> 5
   L3,4,5,6,7  .attacks[].weapons[].alternate.priority: 0 -> 3
   L4,5  .abilities[].morph_self.tier.abilities[].on_activate[].projectile.on_interval.projectile.damage: 2.0 -> 1.0
   L4,5  .abilities[].on_activate[].projectile.on_interval.projectile.damage: 2.0 -> 1.0
   L8  .attacks[].weapons[].alternate.priority: 2 -> 4
```
