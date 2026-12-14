# 58.0 recordings: first differences and leads (2026-12-02)

## Finding 1: compare.sh replays against 57.4 values

`local_extracted/game/game.json` (what `compare.sh`, `cargo test` and the game read) still holds **57.4
values**: Mermonkey `water_range` 1.35 (58.0: 1.30), Skywarden base pierce 4 (58.0: 3), Glue, Bloonscrapper
absent (0 hits). The 58.0 export of the same machine sits in `%TEMP%\x58\local_extracted\game\game.json`
(Dec 1 22:51; Bloonscrapper there, Mermonkey 1.30, Skywarden 3) but lacks two keys that the importers add
afterwards: `map` (7.3 MB, from the recorder dumps) and `grid_offsets`. So every 58.0 recording that touches a
changed tower looked like a mismatch. Counts from `website/regression_last.txt` for sky / druid / bucc /
brickell / dand / etienne / geraldo / glue / scrapper are therefore mostly stale-data artefacts: with the 58.0
tables the whole `pending/sky`, `pending/bucc`, `pending/brickell` (but l11), `pending/dand`, `pending/etienne`,
`pending/geraldo`, `pending/glue`, `pending/hero_levels` (but brickell_l11_r60) sets match, and
pending/scrapper goes from 0/17 to 12/17.

Not changed by this note: `local_extracted` itself (other runs compare against it at the same time). To
promote the 58.0 data see the chunk in HANDOFF; meanwhile use the side tree below.

## Tools (new, tools/rec)

- `hybrid_json.py <fresh game.json> <out>`: fresh export + `map` / `grid_offsets` from local_extracted.
- `tree58.py sync <tree> <game.json>`: a mirror of the workspace code with `local_extracted` hard-linked from
  the repo's (maps, data, ...) and `game/game.json` replaced; `tree58.py run <tree> --set <sets>` /
  `--root [prefix..]` / `<rec..>`: one line per non-matching recording with its first state / bloon / position rt
  (`RRBTD6_OUT=file` keeps the lines, `RRBTD6_JOBS`, Monkey Knowledge `_mk` recordings skipped because
  `game/mk/*.json` are 57.4; `RRBTD6_MK=1` runs them anyway). Builds into `target/check-lite`.
- `first_diffs.py`: the same first-diff lines on the real tree (`--set` = 58.0 recordings only).
- `peek_tower.py <Tower> <a,b,c> <word> [game.json]`: fields whose key contains `word` in one tier;
  `json_keys.py a.json [b.json]`: top-level key sizes.
- Reproduce: `python tools/rec/hybrid_json.py %TEMP%/x58/local_extracted/game/game.json %TEMP%/game58.json`,
  `python tools/rec/tree58.py sync %TEMP%/t58 %TEMP%/game58.json`, `python tools/rec/tree58.py run %TEMP%/t58 --root`
  (362 of 453 58.0 root recordings match, 91 do not; `_mk` ones excluded).
  Re-sync after a game.rs change (it copies the code).

## Result with 58.0 data (first diff rt; "S" state, "B" bloon, "P" position)

Families, biggest first (each is a HANDOFF chunk):

1. **Rosalia** (31): rosalia_l07..l19 and 17 map_*_rosalia_l10_r40: P ~419-489 on the maps, P 447 on l07-l10 (431/432 on
   l11+), S ~425-515; first state diff is a Moab health that the game takes 10 more off, or cash. 58.0 changed Rosalia
   (range 60 -> 50, level 1 laser, `BTD6_58_IMPACT.md`). Probably the base model values are fine and a rule is missing.
2. **Skywarden, root recordings** (17): sky_150 S676, sky_420_last S2463, sky_420_strong S2090, sky_500/501/502 S1034 (cash
   game 25/35 vs clone 38/51), sky_510 S841, sky_520 S827, sky_502_close/_last/_strong S2986-3262, sky_chill_pair S2999,
   sky_ricochet_r34 S81, sky_galv_dart / sky_ricochet_dart P137. Mostly cash a few apart: 58.0 5xx shrapnel count 2 -> 10,
   chill 2 -> 3, shrapnel pierce 3 -> 2.5, max_stacks 20 -> 15 (`BTD6_58_IMPACT.md` line ~103).
3. **DanD (hero)**: map_coveredgarden / darkpath / downstream_dand_l10_r40 S2724-2747 (lives off by one), bloonariusprime S3396
   (cash 4), hero_maps8 coveredgarden_dand pierce 6 vs 5 at S292, hero_maps11 candyfalls_dand pierce S398, hero_maps6
   cornfield_dand S721 (Moab 194 vs 188), hero_maps9 bloonariusprime_dand S1001.
4. **Dartling x5x / 150 / 250** (state only): dartling_050 S511, _051 S510, _052 S1038, _150 S77, _250 S751: game pierce 19, clone 18
   at the first bullets (not Skywarden). Also combo4_dartling_sky S1500 (pierce 2 vs 3).
5. **Mermonkey** (5): mermonkey_004 / _014 / _104 and map_peninsula_mermonkey_204_r40 S938-3271: clone gets no cash 140 and no
   life loss (game 999384 vs clone 1000000), P ~486-599; mermonkey_320 S2649 (cash 264 vs 260); combo5_water S1367, combo4_beast_mermonkey P619.
6. **Ice x5x** (4): ice_050 S1517, ice_052 S879, ice_250 S944 (Moab 1 hp off), ice_paragon_pop S198 (pierce 9999999 vs 9999998).
7. **Village std 003-005** (3): village_00{3,4,5}_std S2578: cash half a unit off (10000131.5 vs 130.5): 58.0 mult 1.5 -> 0.5.
8. **Cash off by a few at one rt**: bomb_032 S1443 (144 vs 143), bucc_140 S784 (701 vs 687), bucc_240 S1074 (812 vs 823),
   desperado_104 S2095, desperado_240 S3592 (2841 vs 2796), super_420_close S232
   (358 vs 521), sub_paragon_r40 S1809 (23), druid_420_last S3493 (1), druid_040 S1837 (lives 1),
   map_glacialtrail_freeze_r1 S24433 (2), map_sanctuary_platforms_r40 S40 / S5884 (Moab 200 vs 184, cash 23).
9. **Brickell**: brickell_l11_r60 S2772 / pending hero_levels (Moab 74 vs 80, P1951).
10. **Pat / Silas / Adora / Etienne on maps**: map_balance_pat S1864 (Ceramic 4 vs 3), map_darkdungeons_pat S630,
    map_cubism_silas S460 (Moab 127 vs 106), map_blons_adora P400, map_cracked / candyfalls / cargo_etienne P1.
11. **Scrapper** (5 of 17): 003 S1895, 004 S32 (Moab 200 vs 192), 005 S32 (175 vs 146), 400 P81, 500 S204 (pierce -2 vs -3).
12. **Older leads still on 58.0 data**: dart_041 / dart_140 S1027 (Moab 67 vs 66), long_imp_r81 S159, long_mixed_r1 S389,
    combo4_quincy S1073, combo5_status S735 (DdtCamo 269 vs 319), map_infernal_super_500_r40 P970, super_401 P222,
    pathdump_* (castlerevenge / enchantedglade P1, springspring P26: no clone model of those maps), bucc_paragon_pop /
    bucc_paragon_mk: no result (the test returns without output).
13. `_mk` recordings (about 100): need `game/mk/*.json` rebuilt from the 58.0 export (`tools/rec/mk_subset.py build <masks>`)
    before their diffs mean anything (done, see below).

## Promotion done (2026-12-02, tools/rec/promote58.py)

`local_extracted/game/game.json` and `game/mk/*.json` are now the 58.0 export (hybrid with `map` / `grid_offsets` /
`overlays`); the 57.4 files are kept as `game.json.bak-57.4` and `mk.bak-57.4/`. `game_version.json` still says 57.4
(not touched: other tooling reads it). `cargo test -j 2 -p btd6-game`: 399 passed; `tools/check.sh` python 19 passed.
Fallout in the replays comes from recordings made on 57.4 (before 2026-12-01) of towers 58.0 changed: heli_000..520
(11-11) now 22/27 in `pending/heli`, the `*_old` sets (farm_old 0/25, heli_old 0/26, druid_old 1/35), dart 67/80,
hero_levels 262/285, mk_up 91/98, mk_t4 68/74, mk_sub 81/92. Those need the re-recording in `btd6-58-recordings.md`, not
a sim fix. Check a diff's recording mtime (`ls -l --time-style=+%m-%d`) before chasing it; only recordings from 12-01 on
are leads.

## Family 4 SOLVED on paper (2026-12-02, [read] run): 58.0 CollideExtraPierceReduction no longer reduces without a tag

Symptom: dartling_050 first state diff rt 511, projectile 4758 (main bullet, pierce 20) game 19 / clone 18. Per hit
the 57.4 recording drops the bullet 20 -> 18 -> 16, the 58.0 recording 20 -> 19 -> 18 (same data value
`pierce_cost` 2.0 in both game.json, = 1 + extraAmount 1 of an untagged CollideExtraPierceReductionModel).

58.0 decompile (research/dumps/decomp/CollideExtraPierceReduction/, `python -I tools/il2cpp/decompile.py`):
- The model gained `string[] bloonTags` (+0x48). `.ctor` and `Clone` (@0x18151b050 / 0x18151ae50) set it to
  `StringExtensions.CommaSeperatedListToStringArray(bloonTag, 1, 1)`, which returns the static EMPTY array for a null/empty
  string (@0x183365aa0). `GameModelLoader.Set_v_CollideExtraPierceReductionModel_Fields` (@0x1811bfb20) does not set it
  (only bloonTag +0x38, extraAmount +0x40, destroyProjectileIfPierceNotEnough +0x44); the sim's cloned model has it.
- `Collide` (@0x180fbbec0): if `bloonTags.Length == 1` -> old rule (bloonTag empty or bloon HasTag(bloonTag) -> pierce -=
  extraAmount); else -> pierce -= extraAmount only if the bloon has ANY tag of `bloonTags` (empty array: never).
  So an untagged model (the Dartling 0-3-x/0-4-x/0-5-x main bullet, Bomb 0-0-2+ main bomb) is now a no-op: cost 1.
- `FilterCollision` (@0x180fbc000): same shape as 57.4 (destroyProjectileIfPierceNotEnough -> true; else the tag test with
  pierce >= extraAmount + 1), plus the list; empty list -> true. Tagged models keep working as built (the clone already
  splits `pierce_tags` on ',').

Check without any code: `python tools/rec/patch_pierce_cost.py local_extracted/game/game.json %TEMP%/game_pc.json`
(25 `pierce_cost` entries: BombShooter-002/012/022/032/042/052/102/202 and DartlingGunner-030..250 tiers with
the cost 2.0 set to 1.0), `tree58.py sync %TEMP%/t_pc %TEMP%/game_pc.json`, `tree58.py run %TEMP%/t_pc --set dartling bomb`
-> 4 of 4 match (dartling_050, _052, _250, bomb_032), `--root dartling` -> dartling_051 / _150 match too. Left:
combo4_dartling_sky (S1500, pierce 2 vs 3: Skywarden chill shrapnel, family 2). dartling_030/032/040 (11-07, 57.4)
will differ until re-recorded.

Port plan (a [research] chunk in HANDOFF): tools/assets/build_game_data.py line ~1647 `out["pierce_cost"] = 1.0` (drop the
untagged extraAmount sum; keep `pierce_tags*`), comment cites the three addresses above; regenerate / patch
local_extracted/game/game.json (patch_pierce_cost.py does exactly this to a copy) and re-run `compare.sh dartling bomb`;
no renderer change. Mods: a mod CollideExtraPierceReductionModel is read through the same builder.

## 2026-12-03: P-ROSAJUMP58 tested, no effect (not committed)

The research lane's port of 58.0 RosaliaMovement.UpdateJump (one jump state, @0x1810b06e0) plus the Trojan
Super additionalCash rule were left uncommitted when the credit ran out. Tested with/without
RRBTD6_NO_ROSAJUMP58 on hero_levels, hero_maps, hero_maps2/3/4/7, rosalia and the root rosalia recordings:
identical counts and the same DIFF list (hero_levels 262/285, root rosalia 7/23). So the Rosalia family's
first diff is not the jump state machine (or the jump path is never reached there): find what runs at the
first diff (`compare.sh --one`) before porting again. Patch kept in patches/2026-12-03-rosajump58-trojansuper.patch.

## Family 7 SOLVED on paper (2026-12-03, [read] run): 58.0 Monkey Town pays an extra per-layer cash, no BloonWorthMutator

Symptom: village_003/004/005_std (Standard, Hard, Dart beside the Village) first state diff rt 2578, cash game 10000131.5
vs clone 130.5. The 58.0 data has Monkey Town `mult` 0.5 (was 1.5); the clone still reads it as the 57.4 mutator
multiplier (`m - 1` added to the DistributeCashModel multiplier), so every pop pays 0.5 instead of 1.5.

58.0 decompile (installed build, `python -I tools/il2cpp/decompile.py 0x18102a000 ...`; the VAs 0x180d05d80 /
0x180d03a30 the clone cites are 57.4):
- `CashIncrease.OnBloonDamaged` @0x18102a000 (+ Initialise @0x181029f70, UpdatedModel @0x18102a170) no longer adds a
  mutator to the bloon. With `d = bloon.damageResult` (+0x188): return when `d.cash` (+0x34) == 0 and
  `model.increase` (+0x38) == 0; else `n = d.nonRegrowLayers` (+0x30), `m = Simulation.GetIncomeMultiplierForRound(
  bloon.spawnRound)` and it calls `Simulation.AddCash(sim, (double)((float)n * m * model.multiplier (+0x3c) +
  model.increase), 0, tower.owner, 1, tower, model.allowDoubleCash (+0x40), 0)` for the buffed tower, then
  `tower.cashEarned (+0x170) += result`. So a hit pays its normal cash (unchanged) PLUS `n x incomeMult x 0.5`
  immediately (AddCash @0x180c00ce0: the Simulation behaviours' cash hooks, cash manager += v, doubled under double
  cash when allowDoubleCash; not staged on the tower). Monkey Town = +$0.5 per layer popped (x round income).
- `DistributeCash.PostDegrade` @0x181321dd0 (57.4 @0x180fea0e0): same maths on `d.cash` (x income x model multiplier +
  additive, x Thrive), stages it on the tower (`func_0x180d1cba0`, appliedCash +0x174); only the DamageResult is
  rewritten in place, so OnBloonDamaged's `d.cash == 0` test sees the post-multiplier value.
- `Tower.GetAppliedCash` @0x180d1fa90 is now just "return appliedCash, reset to 0": the 57.4 factor `max(1, largest
  CashIncrease.increase)` is gone (clone `pay_staged_cash` still has it; Village data has increase 0, so only mods
  with increase > 1 differ). `Simulation.UpdateStagedCash` @0x180c0ecd0 unchanged (sum, one AddSharedCash).
- `ChimpsModModel.Mutate` @0x181475160: a loop at ~line 832 now sets a model's +0x3c to 0 (57.4 set it to 1.0 and
  +0x38 to 0); +0x3c / +0x38 are CashIncreaseModel multiplier / increase, so CHIMPS pays no Monkey Town cash. (Model type
  of that loop not resolved; consistent with the CHIMPS recording village_003, 12-02, matching with no town pay.)

Check without any code: a copy of game.json with every MonkeyTownBuff `mult` 0.5 -> 1.5 (scratch script, 15 entries,
all Village 003-005 tiers), `tree58.py sync` then `run --set village_std village` -> 8 of 8 match (village_003/004/005_std
and the 5 CHIMPS village recordings). Both formulas agree there because every popped layer pays $1 (raw cash == n).
They differ for layers with additionalCash (Moab-class etc.: old `raw x 1.5`, new `raw + n x 0.5`), for Thrive (old:
the whole pay x thrive, new: the extra is not) and for stacked Villages. No recording tells them apart yet; new
scenarios `village_003_std_r40` / `village_005_std_r40` (round 40, Bomb 0-3-2 beside the Village, Standard) are in
tools/mod/scenarios for the next batch.

Port plan ([research] chunk in HANDOFF; game.rs, behind `RRBTD6_NO_TOWN58`):
1. `hit_cash_for` (~20750) stops feeding the mutator: `hit_cash` stays (1.0, 0.0) for every owner, and a new field
   `hit_town: (f32, f32)` = (multiplier, increase) of the owner's CashIncrease (0 / 0 in CHIMPS, none without a village)
   is set at the same sites (6371, 6953, 7388, 15212, 21527, 31928, 34960, 35398).
2. `pay_hit` (~18349): after the normal `pay_pop`, when `v != 0 || increase != 0` (v = the post-Thrive hit cash; the early
   `raw == 0 && worth == 0` return must not skip a nonzero `increase`): `extra = (hit_layers as f32 * inc * mult + add)`,
   `self.earn(extra as f64)` at once (not `pay_pop`), and add the result to the owner's cash-earned stat. `inc` is the
   same income multiplier already in `hit_acc.2`; `hit_layers` is the DamageResult.nonRegrowLayers already kept.
3. `buffs.cash_mult` / `cash_add` (~20391) become the per-behaviour (mult, add); with k stacked Village behaviours the
   extra is paid k times (check with combo_2village_ninja / a 2-Village scenario before trusting that); drop the `max(1,
   increase)` factor in `pay_staged_cash` (~18427).
4. Verify: `compare.sh village village_std` (8/8 today with data 1.5; must stay 8/8 with data 0.5), then the new r40
   recordings; comments citing 0x180d05d80 / 0x180d03a30 move to the 58.0 addresses above.

## 2026-12-03: Family 4 PORTED (untagged CollideExtraPierceReduction cost 1)

`build_game_data.py` now writes `pierce_cost` 1.0 (comment cites @0x180fbbec0 / 0x18151b050 / 0x18151ae50);
`extract_all.py` game_data step 23 so installs rebuild. Local data: game.json already carried it; the 10
`local_extracted/game/mk/*.json` were patched with `tools/rec/patch_pierce_cost.py` (25 entries each).
Do NOT rebuild them with `mk_subset.py build --force` here: local_extracted/decoded is not the 58.0 root (the
rebuild dropped the Bloonscrapper and shifted every id); the 58.0 mk files come from `promote58.py --mk`.
Result: `compare.sh --root dartling bomb`: dartling 6/6, bomb 1/1 (dartling_050_mk58 matches again). Sets dartling
24/27 and bomb 33/35 differ only on 57.4 recordings (dartling_030/032/040, bomb_002/052, mk dartling_040,
dartlinggunner_040_mk, bomb_002_mk, lives/maptowers map_mesa_bomb_052_r40; all dated before 2026-12-01: stale until
re-recorded). combo4_dartling_sky is family 2. Other sets' counts (lives 379, mk_up 88, mk_sub 80 ...) moved on
non-dartling/bomb names only (the patch touches only those 25 entries); not investigated here.

## 2026-12-03: sweep A, update58 `map_*` scenarios (56 in 58-mac-diffs.txt), re-run here on the current tree

All 56 are 58.0 recordings (top-level `map_*.rec`, dated 2026-12-02). `python tools/rec/first_diffs.py <names>` on this machine
(promoted 58.0 data + Family 4 pierce_cost; the tree also held another run's uncommitted game.rs/data.rs edits): **31 of 56 now
MATCH** (all sub_paragon, Pat, every Mermonkey except peninsula, all Ice, Sky, Desperado, Bucc, Glue, candyfalls/quad/cornfield
DanD, sunkencolumns dart_paragon, cargo/candyfalls/encrypted/resort Etienne, the `_mk` variants but the Rosalia ones). The Mac
list predates the data promotion. 25 still differ, in 4 families:

1. **Rosalia on maps (19 names: blons, blons_mk, bloodypuddles, chutes, cargo, cornfield, coveredgarden, ravine, bazaar,
   bazaar_mk, candyfalls, cracked, sanctuary, scrapyard, underground, carved, bloonariusprime, skates, resort).**
   First state diff rt 716-1621, cash only (game minus clone: +15, +9, -9, -1, -9, +11, +9, +11, +10, +9, +11, +9, +9, +1, +10,
   +9, +1, +11: a burst of ~10 layers popped by one side only). The FIRST difference is a projectile position, 2-3 frames
   before the first bloon/state diff (ravine P730 vs B733, chutes P875 vs B939, skates P913 vs B917, blons P1609 vs B1611): the
   same projectile (3 coinciding copies + 1) is 1.4-2.8 units off after flying identically before (ravine game (46.29,-51.57)
   clone (46.61,-49.92); chutes (-109.15,-94.02) vs (-108.64,-96.86); skates (-95.12,-42.67) vs (-94.85,-41.23)); weapon 0 throw
   counts then drift (ravine 51 vs 50, #18 game 1625 / clone 1683). Tower position is not reported as differing. Suspected rule:
   the in-flight path of Rosalia's projectile (homing / re-target after its target dies, or the 58.0 flight values 84->80 /
   375->475 reaching the projectile), NOT the jump state (P-ROSAJUMP58 had no effect) and not data (promoted). Next:
   `RRBTD6_GREP` at the first position-diff rt on `map_ravine_rosalia_l10_r40` to print that projectile's model and target in the
   clone, then read the game's mover for it.
2. **Same symptom without Rosalia: `map_infernal_super_500_r40`** (Super 5-0-0 plus two spawned [0,0,0] Supers): only position
   frames differ (36), first at rt 970, one projectile (game (-106.81,-93.69) vs clone (-107.04,-94.90)); bloons, state and
   throws equal. Same 1-3 unit in-flight offset as family 1, so the cause may be a shared projectile-flight rule rather than a
   hero one: fix family 1 first and re-run this one.
3. **DanD: the game keeps one life more** (coveredgarden S2724 lives game 999299 / clone 999298; darkpath S2737 999337/999336;
   downstream S2747 999382/999381; bloons, positions, throws equal until then). These are 58.0 recordings, so the "extra shield
   point" lead in open-issues.md (dand_l10_mk, Simulation extraShield +0x278) is alive on 58.0: DanD L10 maps lose one life less
   than the clone at one leak (candyfalls/quad/cornfield DanD match; they may never leak). Belongs to the existing [research]
   extraShield chunk.
4. **Two singletons**: `map_bloonariusprime_dand_l10_r40` (B3293: a White at path 174.30 in the game, 126.53 in the clone, 48
   units apart; position@3294; state@3396 cash +4: a child placed differently, maybe a Bloonarius spawn or a push, unread) and
   `map_peninsula_mermonkey_204_r40` (the clone's second tower, a Mermonkey 0-0-0 spawned by the 2-0-4, throws at rt 486 from
   (48,56); the game's first throw of tower 1 is at 1201 and tower 0's #5 at 1194 vs clone 686; Moab path 313.36 vs 312.84 at
   487; later cash game +140 and a life lost that the clone never loses, S938). The same 204 on bloodypuddles matches, so it is
   peninsula-specific: placement / target eligibility of the spawned tower, unread.

Nothing here was traced into the decompile (read lane sweep, no code). Order for the research lane: family 1 (19 of 25), then
the extraShield chunk (family 3), then 4.

## 2026-12-03: sweep B, update58 mermonkey / alchemist / druid (83 names in 58-mac-diffs.txt)

Only 29 of the 83 exist in this checkout (dated 2026-12-01 14:42 or later): the 28 mermonkey recordings and `alchemist_001`.
The 24 alchemist and 24 druid `pending/update58/*.rec` (alchemist_010 ... 420, druid_042/140/240/302/401/402/410,
druid_paragon_*) and the top-level `druid_*` / `map_*` Mermonkey leftovers are Mac-only here: they cannot be replayed on this
machine, so they are not analysed (run the sweep on the Mac or after the recordings are copied). Method: a scratch script
(tools/_scratch/sweepb.py, not committed) ran `compare.sh --one` per file; the local `pending/druid` set (re-recorded on 58.0)
gives only druid_040 (S1837 lives 999384 vs 999385) and druid_420_last (S3493 cash 1), both already in family 8 above.

Result: 20 of 29 MATCH (mermonkey 000_mk, 022_mk, 200_mk58, 202_mk, 220_mk, 005_mk, 040, 040_mk, 040_mks0, 041, 042, 050, 050_mk,
051, 052, 140, 150, 240, 250, 400_mk, 400_mks1, 500_mk), 7 differ, in 3 families:

1. **Mermonkey 0-0-4 Trance Totem fires one throw early in the clone (5 names: mermonkey_004, _004_mks7, _014, _104, _004_mk;
   map_peninsula_mermonkey_204_r40 is the same symptom).** All four plain ones have an identical first diff: position@598 (the
   clone has a `proj` (-2.8,3.0) the game does not), bloon@599 (a Moab 423.41 in the game vs 422.89 in the clone: the clone's
   Moab is one frame behind, i.e. tranced / pulled off its track), state@3271 (cash +140, lives 999384 vs 1000000: the game
   loses a life and the clone never does). The totem (`tower 1`, Mermonkey [0,0,0], spawned by TranceTotemSpawner) throws 5 times
   in the clone and 2 in the game (#1 at 598 in the clone, 3599 in the game); the main tower's weapon 0 throws 30 vs 20 (#4
   game 981, clone 886). So the game's totem does NOT reach the Moab at 598 where the clone's does: its range or cooldown is
   smaller in 58.0. Read so far (58.0 decompile, `research/dumps/decomp`): TranceTotemSpawner Process @0x1810e0c70, CreateSubtower
   @0x1810dfe60, SyncMutators @0x1810e1090, MermonkeyTrance Process/Initialise, TranceBloon Collide/Process are all the same as the
   57.4 bodies (only field offsets +8 and an inverted branch in Collide): no rule change there. Data: Mermonkey changed only
   `water_range` 1.35 -> 1.30 (+ the `UpgradeEffectTier5` fx on 004/040/400, ApplyModModel on all tiers); the clone gives
   the totem its Mermonkey's `range_m` (compute_buffs, game.rs ~20197, comment "MOAB 66.5 away, 32 x 1.35 x 1.075" is the 57.4
   number: 58.0 should reach 32 x 1.30 x 1.075 = 44.7 + the targeting extra). SyncMutators copies every parent mutator except
   those whose model flags (+0x51 / +0x55, and the entry's +0x1e) say not to; which mutators carry those flags (is the
   PlacementAreaTypeRangeBuff copied to the totem? is the totem itself on water?) is UNREAD. Next ([research] chunk): at rt 598 on
   mermonkey_004 print the totem's range, its distance to the Moab and its cooldown; try the totem without the water multiplier
   (HYPOTHESIS, RRBTD6_NO_<NAME> switch); keep it only if mermonkey_004/014/104/004_mk/peninsula all reach MATCH and the
   mermonkey, mk_t4, mk_up sets do not drop. mermonkey_005_mk and map_bloodypuddles_mermonkey_204 (the totem works there)
   match, so the cause is something the water maps differ in, not the totem as such.
   TRIED 2026-12-07 (58.1 data, reverted): the totem without its parent's range_m (PlacementAreaTypeRangeBuff) changes
   nothing that matters (mermonkey_004 still: totem 2 vs 5 throws, clone #1 at 598, game 3599). Not the range. The game's
   totem barely throws all game: look at what stops it (targeting filter / camo / 'canTarget' on water, or the spawn
   placement), not its range.
   SOLVED 2026-12-09 (P-ATTACKCANTMOAB): not range. The totem's AttackModel_AttackTrance_ has FilterWithTags [Bad, Zomg, Bfb]
   inclusive. In 58.0 / 58.1 FilterWithTags.CantTargetMoab (@0x180f4bf30) is `inclusive ? any "Moabs"/"Purple"/MOAB-type tag :
   none`, so Attack.cantTargetMoab is set. Targetting.QuickTargetCheck (58.2 @0x18131b7a0, first in Attack.GetVisibleTargets
   @0x1810d0ea0) then returns no target while PathManager.onlyHasMoabs (Path.Process @0x1812af4b0: every bloon on the path has
   BloonModel.isMoab), so the totem never throws at the lone round 40 MOAB. With that rule mermonkey_004, _004_mk, _004_mks7,
   combo4_beast_mermonkey(_mk) and combo5_water(_mk) all MATCH, nothing newly differs except psi_l20_r80 (57.4: Psi's inclusive
   [Golden, Bad, Boss, Frontier] fires at a lone Bfb). 58.2 changed FilterWithTags.CantTargetMoab (VERIFIED-DISASM @0x180f326b0)
   to `inclusive ? named : !named && !typed` (named = "Moabs"/"Purple", typed = BloonType.IsMoab), i.e. back to Psi's 57.4
   behaviour: in 58.2 the totem targets a lone MOAB again. Ported for 58.2: data `cant_moab` per attack (build_game_data.py,
   tools/rec/patch_attack_cant_moab.py for built data), `attack_no_moab`, no +40 segment reach with it, and QuickTargetCheck
   onlyHasMoabs; RRBTD6_NO_ATTACKCANTMOAB. Neutral on 28 sets (mermonkey ice dartling bucc psi hero_levels mk_* lives maptowers
   combo paragon hero_maps* coop). The 58.0 totem recordings stay DIFF until re-recorded on 58.2. Re-record mermonkey_004 and
   mermonkey_004_mk with the same seed to confirm the totem throws at the MOAB at rt 598 as the clone does. mermonkey_014/104 and
   peninsula_204 are not in the pending sets here: re-check them once they are.
2. **mermonkey_320** (Mermonkey 3-2-0, a 58.0 recording, one tower): bloon@2555 (the clone has 7 bloons in a row at 1381-1401
   where the game has 4 of them about 1 unit behind: a one-frame shift of a bunch, spacing 6.675 in the clone), cash 264 vs 260
   at 2649, then weapon 0 throw #25 game 3435 / clone 3473. The first throws equal until #24. Probably the same water-range /
   target-eligibility issue as family 1 (target choice or trance at 2555): re-check after family 1.
   SOLVED 2026-12-09 (P-FREEZEDUP, VERIFIED-DECOMP): not targeting. At rt 2527 a hit pops Ceramic 981 and freezes
   what it made; the game's children carry two "Ice: MermonkeyFreeze" mutators (":30" new, ":28" copied) and are held
   to 2557, the clone dropped the second one (`Some(_) => {}`) and let them go at 2555. Freeze.Collide (58.2
   @0x180fe4020) calls Bloon.AddMutatorForNumLayers (@0x1812ee900) with FreezeModel.cascadeMutators (+0x62), which
   Bloon.AddMutator (@0x1812eec30) passes on as Mutable.AddMutator's refresh switch: without it (MermonkeyFreeze,
   IceShardFreeze, Sheriff, 11 of the Ice:Regular:Freeze and 17 of the Silas freezes) a second TimedMutator.
   Data field `freeze_cascade` (build_game_data.py; tools/rec/patch_freeze_refresh.py for built data; None = the old
   rule). RRBTD6_NO_FREEZEDUP. Newly match: mermonkey_320 and 14 Silas hero_levels (silas_l04..l19); 0 newly differ
   on mermonkey ice icemonkey silas sheriff mk_* lives maptowers paragon combo hero_levels hero_maps coop. The MOAB-only
   P-MOABFREEZEDUP hypothesis is likely a special case of it (not removed).
3. **alchemist_001** (Alchemist 0-0-1 with a Dart 2-0-5, 58.0): a single frame, S1620 a projectile at (-145.94,-22.9) has pierce
   15 in the game and 1.0 in the clone; at P1623 the clone still shows that projectile, the game does not. Alchemist and Druid
   are unchanged in 58.0 (BTD6_58_IMPACT line 120): suspect the Dart 2-0-5 / the 0-0-1 brew pierce on one projectile. Singleton, no rule
   known; do not chase before families 1-2.
`mermonkey_004_mk` also shows pierce 19 vs 20 at S3163 (-141.0,53.3) after the same 598 diff: the 58.0 Coral Sharpening
(PiercePercentageSupportModel moved to the MK) is the thing to check once the totem is right.

## 2026-12-03: sweep C, update58 dartling / bucc / rosalia / sky / gluegunner / desperado / dart (read lane, no code)

Method: every name of those towers in 58-mac-diffs.txt that is a top-level or `pending/*` file dated 2026-12-01 14:42 or later
(`stat`), `map_*` left to sweep A, run one by one with `compare.sh --one` (scratch scripts in tools/_scratch, not committed;
tree = promoted 58.0 data + Family 4 + the other runs' uncommitted game.rs edits). 135 paths = 70 distinct names (each recording
also sits in its `pending/<set>` copy). Mac-only here, NOT analysed: dartling_031/041/042/130/140/230/240/401/402/410/420/501,
bucc_101-104/201/203/301/302, desperado_103/302 (not in this checkout). **44 names differ, 26+ MATCH** (all gluegunner incl. _mk /
_mks, dartling_050/051/052/150/250 + _mk58 + dartlinggunner_050_mk, dartmonkey_040/050_mk, dart_040_mk58, dart_paragon_totem0-2,
bucc_020_mk58, monkeybuccaneer_022/040/050/220 _mk, 040_ab_mk, 040_mks6, rosalia_l03_mk, combo4_dartling_sky_mk). Family 4
(Dartling x5x) is therefore SOLVED on 58.0; Glue is clean. The 44, in families:

1. **Rosalia solo (16: hero_levels rosalia_l07-09, l11-l19, rosalia_l10_r40, l20_r80, rosalia_l10_mk, l20_mk).**
   Same family as sweep A family 1 (maps), now without a map: first diff P 726-1753 then S: l10_mk P726 S730 (cash 532 vs 521),
   l07 S1256 (553/543), l08 S995 (game 543 < clone 553), l09 S1651, l11 S1634 (55.5 / 37.5), l12 S1635 (543/514), l13 S1632,
   l14 S977, l15 S1054 Moab 188 vs 192, l16/l17 S1634 Zomg 682 vs 722 (the clone's Zomg is 40 hp HIGHER there), l18, l19, l20_r80
   S1680 Bfb 654 vs 714, rosalia_l10_r40 P753 S1648 (cash 1). The earliest diff is always a position (P) a few frames before the
   state one: one projectile-flight rule, as sweep A says; rosalia_l10_mk (P726) is the smallest test.
2. **Skywarden (17: sky_150, 205_village_r102, 420_last, 420_strong, 500, 501, 502, 502_last/close/strong, 510, 520, chill_pair,
   200_mk58, galv_dart, ricochet_dart, combo4_dartling_sky).** Not one family:
   a. **5-0-0 / 5-0-1 / 5-0-2 (sky_500/501/502 S1034; 510 S841; 520 S827; 502_close/_last/_strong S2955-3262):** first BLOON diff
      15 frames before the cash: sky_500 rt 1019 a Ceramic at path 662.06 in the game, 642.30 in the clone (the game's is 19.8
      FURTHER along; position -75.71 vs -77.01), cash game 25 / clone 38 at 1034. sky_510 (Ceramic, rt 825) and sky_520 (796:
      646.15 vs 629.83) have the same sign. So the clone pushes the Ceramic back ~17-20 more than the game (or the game pushes it
      less): the 58.0 5xx Windlash push, not the shrapnel (that would not move a Ceramic). Weapon 0 throws 146 vs 151 (#35 game
      1516 / clone 1084). Next: print the push at 1010-1019 with RRBTD6_GREP, then compare 58.0 Windlash (`WindlashBehavior.Process`
      @0x181372ee0, ported) with the 5xx model (BTD6_58_IMPACT line 103-108: 5-x-x arrow damage 5 -> 3, Windlash duration 2 -> 3).
   b. **sky_420_last S2463 (cash 323/319), sky_420_strong S2090 (204/202, pierce at (-78.59,-6.61) game 2 / clone 3):** 4-2-0,
      cash 2-4 off and a pierce 1 off: the 58.0 chill shrapnel pierce 3 -> 2.5 / max_stacks 15 (IMPACT line 103-104).
   c. **sky_150 S676:** pierce at (-112.82,-30.9) game 48 vs clone 49 and a Pink 174.37 alive only in the clone (cash 730/725):
      one pierce hit off at a base-pierce change (4 -> 3, 6 -> 5).
   d. **sky_chill_pair S2999 (cash 209/207); sky_205_village_r102 S799 (Zomg 5929 vs 5930, 1 hp):** 1-2 off, same group as b.
   e. **sky_galv_dart / sky_ricochet_dart (P137, 12 position frames, nothing else):** the clone has a `proj` at (-121.05,-22.9)
      (the dart tower's y) that the game does not. 58.0 `GalvanizedBehavior.OnBloonDamaged` (@0x181326900) returns while
      `emitCooldown > 0` and sets it to (int)(model+0x4c x 60) on an emission; Process (@0x181326d20) counts it down. The clone
      has this (game.rs ~7043, `galv_ready` keyed by the bloon id). Suspect the key: a popped galvanized bloon's children get new
      ids in the clone, so their cooldown starts at 0; in the game `Mutable.CopyMutatorsFrom` (@0x180f545d0) re-adds the mutator to
      the child (is that a fresh behaviour with emitCooldown 0, or a copy?). First print who emits at rt 130-137 in the clone
      (parent or child id, the hit's projectile) before touching the key. Not decompiled further.
   f. **sky_200_mk58 (P197, 234 position frames, nothing else):** the GAME has a `proj` (-68.17, 63.73) the clone lacks; Skywarden
      2-0-0 with a Monkey Knowledge set, no pop or cash differs. Unread.
   g. **combo4_dartling_sky S1500 (pierce 2 vs 3 at (-69.52,-12.10), bloon P1394):** chill shrapnel, as b.
3. **Desperado (4: desperado_004_mk S1162 cash 122/100, _004_mks5 S2109 1334/1323, _104 S2095 954/943, _240 S3592 2841/2796).**
   The game pays MORE in all four (+22, +11, +11, +45); bloons and positions are equal until the cash line. 004_mk / mks5 / 104
   all have the 0-0-4 Vagrant zone: this is the P-VAGRANTZONE lead (current-notes.md ~line 138, queued [research] chunk), which
   was solved from the same mks5 diff (rt 2109 = the clone's throw one frame late). Expect 104 and 004_mk to move with it; 240
   (Desperado 2-4-0, no Vagrant) is a separate cash-only diff, unread.
4. **Buccaneer (5):**
   a. **monkeybuccaneer_050_ab_mk (0-5-0 ZOMG Takedown + Monkey Knowledge), S404 cash game +762 / clone +381 (3197 state frames
      differ afterwards; bloons, positions, throws equal): the 0-5-0 pays TWICE the plain worth for the hooked MOAB, the 0-4-0
      (monkeybuccaneer_040_ab_mk, MATCH) once.** Decompile: 58.0 `MoabTakedown.Collide` (@0x180ff61e0, dumped with
      `tools/il2cpp/decompile.py MoabTakedown::Collide`) no longer has 57.4's block (@0x180cccc50 lines 88-103) `if
      (model+0x38 /*increaseMoabBloonWorth*/) bloon.AddMutator(model.get_bloonWorthMutator())`, and
      `MoabTakedownModel.get_bloonWorthMutator` is gone (methods_of.py lists .ctor / Clone / IsEqualAfterReferenceCheck only).
      BTD6_58_IMPACT: takedown `mult` 2 -> 1 on all 11 models, `increase` false -> true on the six 0-4-x / paragon models, and
      "Cash-on-pop restructured (GiveCashOnPop added on 5 models)" for Buccaneer: the five models that ALREADY had `increase`
      (050/051/052/150/250) are exactly the ZOMG-Takedown ones. Reading: in 58.0 the extra is a `GiveCashOnPop` behaviour
      (PreDegrade @0x181327e50: cash = layerCash x GetIncomeMultiplierForRound(spawn round) x cashMultiplier(+0x3c) + flat(+0x38),
      AddCash to the tower's account, nothing when both are 0) given to the bloon by the x-5-x hook, cashMultiplier 1.0
      (762 = 381 + 381); the 0-4-x hooks pay the one plain worth. Not proven: where it is attached (the hook projectile's
      AddBehaviorToBloon is 58.0 model data this checkout lacks: `local_extracted/game_model/sim_model.bytes` is 2026-10-21,
      `decoded/` is 57.4) and whether CHIMPS strips it (bucc_050_danger_r102, CHIMPS, DDTs 19.05 each, MATCHES with plain pay).
      PORTED 2026-12-07 (game.rs hooks_step, Hook.give_cash = hooks > 1; 58.1 decoded data has exactly 5 GiveCashOnPopModel
      "MoabTakeDownCash", cashMultiplier 1, flat 0): monkeybuccaneer_050_ab_mk MATCH, nothing newly differs in bucc mk_ab mk_up.
      PORT PLAN (P-TAKEDOWN58, RRBTD6_NO_TAKEDOWN58): in game.rs `hooks_step` cash (~23326-23335) replace `cash * h.mult + h.add`
      / `plain` by: always pay `cash`; if the takedown has a GiveCashOnPop (new `give_cash` {mult, flat} on `data::Takedown`,
      filled in build_game_data.py ~2506 from the hook projectile's AddBehaviorToBloonModel -> GiveCashOnPopModel once a 58.0
      model dump exists; until then default mult 1.0 for `increase && hooks > 1`, the ZOMG ones, tagged HYPOTHESIS) pay
      `cash x income_mult x mult + flat` once more. Verify: monkeybuccaneer_050_ab_mk MATCH, then `compare.sh bucc mk_ab mk_up`
      and `--root bucc` against RRBTD6_BASELINE (bucc_050 / 052 / 250 and the 040s must not move; bucc_050_danger_r102 = CHIMPS guard).
   b. **bucc_140 S784 (cash 701/687, game +14) and bucc_240 S1074 (812/823, clone +11):** both with a P a few frames earlier
      (778 / 1068) and different throw times (bucc_140 weapon 0 #6 game 864 / clone 854, weapon 1 #0 793 / 1281): the 58.0
      projectile lifespan 0.5 -> 0.35 or the Double Shot cost change around the grape-shot / cannon timing; 1xx and 2xx only (040,
      050, 220 match). Unread.
   c. **bucc_paragon_mk / bucc_paragon_pop:** no bloon / position / list frame differs, only the weapon list (the known one-frame
      plane, current-notes.md ~line 136). Nothing to chase.
5. **Dart (2: dart_041, dart_140, both S1027 Moab 67 vs 66, 40 position frames from P279 where a projectile is 0.07 off,
   (-107.28,-29.02) vs (-107.21,-29.08)):** Super Monkey Fan Club (x-4-x) subtower shots; dart_040_mk58 MATCHES, so the Fan Club
   is right and the diff needs the extra (Long Range Darts / Sharp Shots) on its shots. Same as item 12 above: unread.

Order for the research lane: 4a (a concrete port plan, 1 recording), then 3 (P-VAGRANTZONE: 3 recordings), then 2a (8
recordings), then 1 (shared with sweep A).

## 2026-12-03: sweep D, 58.0 sets lives / maptowers / hero_levels / mk_sub / mk_hero / mk_t5 / mk_t4 / hero_maps2 / mk_combo / mk_up (read lane, no code)

Method: every name of those sets in 58-mac-diffs.txt (only files dated 2026-12-01 14:42+, all were), de-duplicated by file
name (lives, mk_t4, mk_t5, mk_hero, maptowers hold copies of the same recordings), `compare.sh --one` each with the scratch
script tools/_scratch/swd.py (not committed; tree = promoted 58.0 data + Family 4 + town58 + the other runs' uncommitted
game.rs edits). **93 distinct names: 57 MATCH now (the Mac list predates the promotion), 36 differ**, in 9 groups; nothing
new needs the real game:

1. **Rosalia (19 names, = sweep A/C family 1).** hero_levels rosalia_l07-09, l11-l19 (12), hero_maps2 ravine / sanctuary /
   scrapyard / resort `_rosalia_l10_r40` (4), lives rosalia_l10_mk (P726 S739 cash 532/543), rosalia_l20_r80 (S1680 Bfb 654/714),
   mk_hero rosalia_l20_mk (S1638 cash game +46). First diff always a projectile position 2-12 frames before the first bloon /
   cash one; rosalia_l16 = l17 (S1634 Zomg 682/722). rosalia_l03_mk and Pat parkpath MATCH. Nothing new: the research chunk
   "Rosalia map family" covers all 19.
2. **Mermonkey 0-0-4 Trance Totem (6 names):** lives mermonkey_004 (P598 B599, game cash +140 and a life lost at S3271 that the
   clone never gets), mermonkey_004_mk (S3163), mk_sub mermonkey_004_mks7, lives/maptowers map_peninsula_mermonkey_204_r40
   (P486), mk_combo combo5_water_mk (P740, pierce 19 vs 20 at (-140.999, 53.286), the same spot as mermonkey_004_mk) and
   combo4_beast_mermonkey_mk (P619, pierce game 14 / clone 13 at (-133.03, -18.73)). = sweep B family 1 (the P-TOTEM chunk); add
   these names to its verify list. mermonkey_005/040/050/400/500_mk, mermonkey_022/202/220_mk, mks0/mks1 MATCH.
3. **Desperado 0-0-4 Vagrant (2 names):** lives/mk_t4 desperado_004_mk (S1162 cash 122/100, P2086) and mk_sub desperado_004_mks5
   (S2109 1334/1323). = sweep C item 3 (P-VAGRANTZONE chunk); verify desperado_004_mk with it.
4. **DanD lives off by one (2 names):** hero_maps2 map_downstream_dand_l10_r40 (S2747 lives game 999382 / clone 999381) and
   map_darkpath_dand_l10_r40 (S2737, 999337 / 999336). Bloons, positions, weapons all equal for all 3600 frames; only a leak
   costs 1 more in the clone: the leak-damage / shield family of open-issues.md (extraShield, GetModifiedTotalLeakDamage), not a
   new one. map_darkdungeons_dand, dand_l03/l10/l20_mk, lives dand_l10_mk MATCH.
5. **Brickell level 11 (1 name):** hero_levels brickell_l11_r60 (P1951, S2772 Moab 74/80). Already analysed in heroes.md
   (~line 27 and ~1012): the mine thrown at 1951 leaves from the throw marker (3.55, 14.97) in the game, the clone's
   `ChurchillBaseRotation` stays at -71.36 so it picks (-6.2, -4.6): the base turns to the mine attack's aim 0.5 a frame from
   1906. 58.0 data only changed L9-12 mine damage / cooldown / lifespan, so the diff is the 57.4 one, still open; the open
   question there is who calls TransformBehavior.UpdatePositionFromParent (@0x181371d20) and when, i.e. a new [read] chunk.
   brickell_l10_mk and brickell_l20_mk MATCH.
6. **Ice (3 names), a state-only family:**
   a. lives/mk_t5 icemonkey_050_mk (S1013, Moab 174 vs 173 and a projectile pierce game [999] vs clone [300, 998] at
      (-112.8, -34.9), i.e. the clone has an extra 300-pierce projectile there; 708 bloon frames differ from 2892 only).
   b. mk_sub ice_paragon_pop (S198, pierce game 9999999 / clone 9999998 at (-131.1, -11.0); the clone spends one pierce more
      of an effectively infinite projectile; bloons differ from 229).
   c. mk_combo combo5_status_mk (S952 Zomg 3884 game / 3934 clone, 813 state frames differ, bloon and position frames all
      equal; the old combo5_status S735 DdtCamo 269/319 is the same 50). Ice 2-0-5 + Glue 0-2-5 + Village: a DoT beat as in
      current-notes.md "alchemist_400_mks2 ... Same family as combo5_status_mk" (P-DOTEXPIRYTICK plan, parked on a 57.4
      recording: this 58.0 diff is the reason to revive it, test it first on combo5_status_mk).
   Ice x5x non-MK roots and the map Ice recordings MATCH, so (a) and (b) need the MK variants' extra (pierce / freeze knowledge
   on the ring projectile) read first.
   d. 2026-12-09, pending/ice ice_050 (S1517), ice_052 (S879), ice_250 (S944): the same shape as (a). The clone's Absolute Zero
      pulse (MultiEmission secondary, ProjectileModel_GlobalProjectile: radius 9999999, pierce 999, filters FilterOveridingMutatedTarget /
      FilterBloonIfDamageType / FilterFrozenBloons; MultiEmission.Emit 58.2 @0x180f378f0 = BaseEmit primary, then BaseEmit secondary
      with flag 1) hits the MOAB, and the game's does not. ice_250 rt 943: a lone Permafrosted MOAB 66 from the tower, pulse 556 stays
      999. The game's pulses did hit it 8-40 away (rt 82 / 728 / 836, while it also had Ice:Regular:Arctic). The ice set was 26/26
      until 12-03 16:20 (57.4 recordings) and 23/26 since the 58.0 re-records (auto-regress f031ce0d), so this is a 58.0 change.
      RULED OUT (scratch fits over P/B/BM records): a fixed pulse radius (ice_050 / ice_250 bounds contradict), "only Arctic-mutated
      bloons". Late pulses in ice_050 / ice_250 use 0 pierce with 30-50 bloons present (13-23 of them frozen), so whether a pulse
      collides at all varies. Read next: the 58.2 projectile collision for a speed-0 / huge-radius projectile (CollisionChecker.Process,
      the BaseEmit flag-1 path, and FilterFrozenBloons = BloonModel.bloonProperties & 0x10 @0x180f2fa00, which reads the model flag, not
      the freeze effect the clone's `frozen()` uses).
      2026-12-09 FIT (P-PULSELINK, HYPOTHESIS, not decomp-backed): pierce use per pulse (999 - pierce over the next 3 frames) shows
      the game's pulse hits a MOAB exactly when the radius-40 (0-5-2: 47) primary blast reaches it (MOABs 57-61 away hit, 66 / 73
      missed) and never hits small bloons (the primary freezes them first). game.rs now emits the secondary with the linked
      primary's radius: ice_050 / ice_052 / ice_250 / icemonkey_050_mk newly match, 0 newly differ on ice icemonkey mk_t4 mk_t5
      mk_up mk_sub mk_combo mk_maps mk_maptowers lives maptowers paragon combo (RRBTD6_NO_PULSELINK to compare). Decomp read so
      far does NOT give it: LinkProjectileRadiusToTowerRange.OnRangeChanged (@0x181062fa0) re-radii Weapon / MultiEmission /
      CreateProjectileOnTowerDestroy projectiles only when the model _name equals the linked one (String.op_Equality
      @0x182fe9c90; the pulse is ProjectileModel_GlobalProjectile, the link BaseProjectile); Emission.BaseEmit only transforms the
      model through EmissionBehaviors (none here) and the ArtifactManager; MultiEmission Initialise / UpdatedModel only store the
      model. RULED OUT: a BloonGrid cell cap (the CollisionGrid ctor @0x182abfcf0 builds the whole (2w+1)(2h+1) offsets table,
      the query radius clamps at 99999 / world width + 104). Still to read: Projectile.Initialise's radius source for a
      MultiEmission secondary and CollisionChecker.Process's per-projectile radius (Projectile+0x150) writers.
      2026-12-09 RESOLVED, P-PULSELINK REMOVED: the 58.2 re-records of ice_050 / ice_052 / ice_250 (pending/ice; the Dec 2
      ones moved to pending_574/ice) and _complex/ability_ice_050, late_ice_050_r98 all match with the pulse at its own
      9999999 radius and differ with the link. The Dec 2 recordings were the older build (same state as the 58.2
      ability_ice_050 at rt 3194, ids included; at 3195 the 58.2 pulse freezes Greens 50-73 away, Dec 2 not).
7. **sub_paragon_mk (mk_up, S1809 cash game 9569250 / clone 9569227, +23):** same rt and cash as sub_paragon_r40 (item 8 of
   the first list), so one lead for two recordings. Position first differs at 1764: the game has a `proj` at (-149.69, 73.9)
   (on the Black / Zebra pair, which sit at (-145, 73.9)) where the clone has one at (-21.03, 3.9) = at the tower (spawned 1780
   elapsed); the clone pops the pair at 1764 and the game's pair survives to ~1809 (the game pops them 45 frames later and
   pays 23). The shot is a Sub Paragon projectile spawned at the tower in the clone but at the target in the game: unread.
   maptowers map_lotusisland_sub_paragon_040 / _quincy / _subs MATCH.
8. **snipermonkey_040_mk (lives/mk_t4):** only 2 position frames (3255-3256), one `proj` 0.94 off ((-16.60, 119.19) vs
   (-16.59, 118.25)), no state, bloon or list difference: ignore.
9. **bucc_paragon_pop (mk_sub):** the test prints nothing (known, weapon-list plane only, sweep C 4c).

MATCH here: all of mk_t4 / mk_t5 / mk_hero (but the Rosalia), mk_up (but sub_paragon_mk), mk_sub (but 4 items above),
maptowers (but peninsula), and the gluegunner / snipermonkey / dartmonkey / dartlinggunner / bucc / super / etienne / pat
`_mk` recordings and the Ice / Sky / Desperado / Sub paragon map ones. Order for the research lane: Rosalia (19 + 31 recordings), Trance Totem (5
+ 6), P-DOTEXPIRYTICK on combo5_status_mk (1), the DanD leak family (3 + 2), then 6a/6b and sub paragon.

## 58.1 code diff (2026-12-07): the sim methods research/dumps/update/code-diff-58.0-58.1.txt flags
58.1 decompiles (live build) in research/dumps/decomp/<Class>/<Method>@<58.1 va>.c, compared with addresses/labels
normalised against the 58.0 (or, where only that exists, 57.4) decompile. The CALLS lists are label artifacts
(identical-code-folded stubs named differently per build, e.g. Corvus's delegate ctor now "OnDiscordAuthException").
- TowerManager.GetFreeUpgrade @0x180e3d4c0: identical to 58.0 @0x180e34520. No change.
- Pickup.Process @0x180ff8940: same as 57.4 @0x180ccf400 (UpdateInputCursorLocation not inlined again) = 58.0 flow. No change.
- GyrfalconPattern.IsBloonValid @0x1810fa9e0: same as 57.4 @0x180dc5620 but model offsets +8. No change.
- CorvusManager.OnBloonDegrade @0x1812dee20: same as 57.4 @0x180f9a050. No change.
- ChimpsModModel.Mutate @0x181483230: same stores as 58.0 @0x181475160 (blocks reordered); its +0xa0 -> +0xa8 store is
  BloonscrapperModel.cashMultiplier := 0 (the model gained 2 fields). No change (clone has no ScrapToCash ability yet).
- VigilanteMutator.Mutate @0x1815bdd30: same as 57.x, model offsets +8. No change.
- Bloonscrapper.HasRoom @0x18102f7b0 / ScrapperBloonBehavior.PostDegrade @0x181305da0: same as 58.0, offsets only.
- REAL CHANGE: BloonscrapperModel gained scrapToCashOnRoundEnd (+0x45) / scrapToCashValue (+0x48) and Bloonscrapper got
  OnRoundComplete @0x18102feb0 (new in 58.1): scrap x value -> cash (x cashMultiplier) at the round's end, scrap 0.
  58.1 data: all 64 tiers flagged, value 1 on the scrap-mode tiers. PORTED (game.rs round end,
  RRBTD6_NO_SCRAPROUNDCASH; data.rs Scrapper.round_cash/_value, build_game_data.py). No recording covers it yet
  (pending/scrapper are one round): wants a 0-3-0 recording that crosses a round end.

## 58.1 re-records alch_032 / alch_205 / alch_502 (2026-12-07): Acid Pool's always-pool count (P-ACIDINDEX)

- Not a 58.x change. 58.1 AcidPoolEmission.OnEmit @0x180f3f8d0, AcidPool.Process @0x180fa8fa0 / Initialise
  @0x180fa8e80 decompile the same as 57.x (@0x180c364f0 / @0x180c80c40 / @0x180c80b20), model offsets +8 only;
  Alchemist tier data identical to research/snapshots/57.4 (only flight_boost_mult added).
- OnEmit's two GetBehavior slots (tools/il2cpp/type_usage.py): 0x185702740 = GetBehavior<AcidPoolEmission>,
  0x1857025e8 = GetBehavior<AcidPool>. So the potion copies the weapon emission's currentIndex into its own
  exhaust emission, and the splash's alwaysMakePool = (potion index + 1) % 5 == 0.
- The clone counted potions and splashes on one tower counter: the same while every potion splashes (57.x), but in
  alch_205 the rt 102 potion made no splash, so the rt 207 splash (count 4) pooled; game pools splashes 3, 8, 13, ...
  (potions 4, 9, 14). Fix in game.rs emit_inner (Projectile.acid_index -> Exhaust.acid_index -> emit_acid),
  RRBTD6_NO_ACIDINDEX = old count. alch 32/35 -> 35/35; the 96 other recordings with an Alchemist (combo, lives,
  mk_*, long, maptowers, t5_maps, _complex, _place, root alchemist_/combo*/long*/rt_*) identical before/after.

## 58.1 re-records desperado_032 / bucc_upgrades_r30 (2026-12-07): two old clone rules, not 58.x changes

- desperado_032 rt 924 (list order only): LineProjectileEmission.Emit (58.1 @0x180f4db70, same as 57.4 @0x180c42910)
  orders GetInLine's bloons by the closure <>c__DisplayClass20_0.<Emit>b__0 (@0x180f58af0) =
  Vector2.Distance(bloon, closure+0x10), and closure+0x10 is param_3 (the emit point), set before emitFromTarget
  moves the line start onto the Target. The clone sorted from the line start: the 0-3-x rifle line from Ceramic 2
  met Ceramic 4 (nearer the tower) second instead of first, so the second children were listed 2's first.
  P-LINESORTFROM (game.rs line emission, RRBTD6_NO_LINESORTFROM).
- bucc_upgrades_r30 rt 1924 (third Flagship plane a frame late): SubTowerFilter.FilterEmission (58.1 @0x180fbbdf0,
  unchanged) counts createdProjectiles whose RootObject.isDestroyed is unset. The spawn object was re-held by carrier
  dart 1544, destroyed on a Lead (destroyProjectileIfImmune) in that frame's CollisionChecker, which is first in the
  process list (Simulation.Simulate @0x180c0c130), so before the tower acts. The clone's proj_objs_start (for shots
  that end in their own Process after an older tower) kept it. P-COLLIDEFREE: a shot the collision pass destroys
  (pierce <= 0, or a blocker) leaves proj_objs_start (RRBTD6_NO_COLLIDEFREE).

## 58.1 re-records engineer_400 / 420_close / 420_last / 420_strong (2026-12-07): map area points in f32 (P-AREAF32)

- Not a 58.x change. First difference: a Sentry Expert SentryCrushing ball (ProjectileBlockerCollisionRebound,
  58.1 @0x180ffa650, same as 57.4 @0x180cefc20) bouncing off a Monkey Meadow tree blocker 1-2 ulp off in y
  (engineer_400 rt 191: game -86.49783, clone -86.49785). The bounce code matched; the edge did not.
- Area points: PolygonArea.<BuildPolygons>b__0 (@0x18183c9d0) = Vector3.ToSimulationSpace(Transform.TransformPoint(p),
  tilt) in f32: sim.y = (-z) - y / 1.7320509f. export_map.py summed the transforms and y / tan 60 in double, so a
  raised point (tree blockers, y 100) was up to 1 ulp off once read as f32. The 58.1 recording header
  (`# area 0 ... 7 -169.8,89.76498`) has the f32 value (double: 89.76497).
- Fix: tools/assets/export_map.py area_point_f32 (RRBTD6_NO_AREAF32 = old double path; a rotated transform level
  still rotates in double, then rounds). Every map's area points moved by <= 3e-5;
  local_extracted/maps/*/map.json patched (points / holes only, the later steps' keys kept) and the embedded
  Tutorial map in game/game.json and game/mk/*.json.
- Regression (side tree with the old data vs after, RRBTD6_BASELINE): all pending sets newly match 24 (engineer 4xx
  x4, dart / dartling / engineer 4xx-5xx _mk, dart_paragon x6, mermonkey_040/050/052/250, logs_dart_400/502,
  moab_dart_502_r60, late_dart_500_r98), newly differ none; root recordings newly match 37 (dart 3xx-5xx x16,
  dart_paragon x8, mermonkey x10, boomerang_paragon_r98, mix_dart_boomerang x2; root dart 43 -> 67/80, boomerang
  100/100), newly differ only 3 recordings that landed mid-run (map_mesa_jones / midnightmansion_obyn /
  mushroomgrotto_obyn l10_r40: differ on the old data too).
- Open: hosted data must be republished (`sh tools/publish_data.sh`) and setup's map export re-run (rounds_maps step
  bump) for installs; export_coop_areas.py still writes co-op areas in double rounded to 4 places.

## hero_maps* / lives 58.1 sweep (2026-12-08): curved track points 1 ulp off (P-SPLINEEVAL, P-PATHF32)

- Biggest shared cause, not a 58.x change: of 192 differing NEW (58.1) hero_maps*/lives recordings, 107 differed
  only in positions, a bloon 1 ulp off at its first frame on the map (same value in every recording of a map, old
  57.x recordings of those maps too). Since export_map.py built paths itself (2026-12-01, no recorder dumps), the
  CurvedLineNodes points were 1 ulp off on ~40% of points: 35500 of 90105 points vs the 87 recorder dumps
  (research/dumps/recordings/<Map>.map).
- CubicSpline.EvalSpline 58.1 @0x1812611f0 machine code (Ghidra's C re-associates it) is
  (t b + u a) x (u t) + (u y0 + y1 t); export_map.spline_fit_eval used ((t b + u a) u) t + u y0 + y1 t.
  Fixed (RRBTD6_NO_SPLINEEVAL); path node positions now Transform.position in f32 level by level like the areas
  (world_f32, RRBTD6_NO_PATHF32; quietstreet 589 -> 418, spillway 1180 -> 998 differing points). Ascent 1179 -> 0.
  All dumps: 35500 -> 4060 differing points.
- Left: spillway / quietstreet (rotated transform levels: rotation still double), polyphemus / underground /
  encrypted (one path of two differs wholesale: path name or mirror mismatch with the dump), rake / haunted /
  floodedvalley (dump is another path), chutes (count). Not verified against recordings.
- local_extracted/maps/*/map.json: 52 maps patched (paths points / points_z, path, path_length only; the later
  steps' keys kept); game.json's Tutorial unchanged. Hosted data must be republished (`sh tools/publish_data.sh`)
  and the rounds_maps step bumped for installs.
- Regression (RRBTD6_BASELINE, every pending set + 23 root prefixes): 2497 -> 2801 / 3571, newly differ none.
  hero_maps 12 -> 27/37, hero_maps2 21 -> 42/65, lives 270 -> 347/400, maps 32 -> 68/82, maptowers 75/96,
  mk_maps 24 -> 43/82, t5_maps 22/25.
- Still open in the NEW hero_maps*/lives list (from the pre-fix first diffs; re-group after this fix): MOAB leak
  timing (game 999384 lives / clone not, or the reverse; Silas, Corvus, Psi on many maps), pierce at the first
  hit (lives_psi_l20 2000 vs 199/1999, lives_silas_l20 60 vs 30, cargo_silas 44 vs 9999998/45, cargo_gwen 40 vs 39),
  Moab spawn distances (skulltweak 20.849998 vs 20.86, patspond 145.45 vs 145.46: likely spillway-like point ulps).

## hero_maps* / lives 58.1 sweep, part 2 (2026-12-08): map logic missing on 44 maps (area ids)

- Biggest remaining cause among the NEW (58.1) hero_maps*/lives diffs after P-SPLINEEVAL (52 differ): MOAB at rt 30
  on the wrong path / distance (Workshop, Cargo: MoabOnlySplitter's moab path MoabRamp / PathSpecial is inactive at
  load and opened by the map logic's "AfterRound 39 / MOAB spawn" Path event; lives/map_workshop_dart_205_r40 rt 30
  game MOAB on MoabRamp at 30.25, clone on PathStart at 44.81). Not a 58.x change: since export_map.py built
  map.json itself (2026-12-01) its areas carried no "id", and export_map_mechanics.write_spawner gives areas their
  ids only when names line up in scene order (they repeat and Map.areas order differs), else it writes
  `"logic": null`. 54 local maps had no logic (old 57.x recordings of those maps broke the same way).
- Fix: export_map.py writes each area's Area component path id ("id", as paths have theirs), so write_spawner's
  id branch builds the logic. Local data: ids added to 44 maps' map.json (export_map.py re-run to scratch, areas
  identical but for the id), then export_map_mechanics.py on them: logic now on bazaar cargo cornfield coveredgarden
  darkpath firingrange haunted highfinance mesa quad rake scrapyardderby spapits sunkencolumns workshop (the rest
  have no events). Hosted data must be republished; the rounds_maps / map_mechanics steps re-run for installs.
- Regression (RRBTD6_BASELINE, 24 map sets + root map_*): sets 864 -> 880, root map 39 -> 41 (cargo x10,
  coveredgarden x4, mk/maps/maptowers ones). Newly differs: root + maptowers_probe map_coveredgarden_quincy_l01_r40_az
  (57.x probe, 300 frames): its "AC" line records Quincy (hero, placed first) on no area at z 0 and the Dart on
  WindowLowerLeft at z 200 (newer recordings' "# placedarea" show Ezili the same: area -1, z 0 on the window);
  the clone now has the windows and gives Quincy z 200, so his arrow flies over HedgeTopBlocking (game: gone at
  rt 221). It matched only because the clone had no windows at all. OPEN: why CreateTowerAt leaves a hero on no
  area (InputManager.CreateTowerAt @0x180f81ab0, the IsHero branch before Map.GetAreaAtPoint).
- Also seen: terrain_z skips areas[0] as "the base land", but logic_create_area inserts height-200 windows before
  the base area (area_insert_index), so the first window is skipped instead. Not changed (no recording yet).
- Workshop recordings now go to rt 341-417 (MOAB leak / belt timing); remaining NEW groups unchanged: Silas MOAB
  speed (spiceislands / spillway / streambed / sulfursprings / frozenover, MOAB 0.4 further in the game from
  rt ~440-590), first-hit pierce (lives_psi_l20, lives_silas_l20, cargo_silas), Moab spawn ulps (skulltweak,
  patspond), shipcapture / adorastemple rt 30 MOAB distance (AlternateBloonSplitter / multi-path splitter).
- FIXED 2026-12-08 (same day): map_coveredgarden_quincy_l01_r40_az. Not a hero rule: InputManager.CreateTowerAt (58.1
  @0x1812c6880) has no hero branch (Map.GetAreaAtPoint @0x18129cc90, first area holding the point, base area included),
  so areaPlacedOn -1 at z 0 is the recorder's forced CreateTower; old probes have no "# forced" line, so the harness
  reads the first AC/AZ probe line's "id:z:area" list (P-PROBEFORCED, RRBTD6_NO_PROBEFORCED). terrain_z skips the base
  area by id, not index (P-BASESKIPID); with it a tower keeps the z Map.DestroyArea gave it (Tower::z_area; CreateArea
  moves no towers: lives/map_coveredgarden_dart_205_r40 rt 3245, darts from 0 after round 42 remakes the window).
  Regression vs pre-56850c01: sets 864 -> 881, root map 39 -> 42, newly differ none. tower_on_area still skips
  areas[0] by index (same pattern; no recording).

## 58.1 Silas / Psi sweep (2026-12-08): cantHitMoab from every filter (P-CANTHITMOAB)
- Cause of "Silas MOAB speed" (spiceislands / spillway / streambed / sulfursprings / frozenover) and "first-hit
  pierce" (lives_silas_l20, lives_psi_l20, cargo_silas): Ice Walls (radius 3, FilterWithTags ["Bad"] inclusive) hit
  MOAB-class bloons and bloons in neighbouring cells in the clone. 58.1 decompiles: CollisionChecker.Process
  @0x181276b00 queries the BloonGrid with pad 0 when Projectile.cantHitMoab (+0x1a2), else 40 (DAT_1844051a4);
  CollisionState init @0x182acccf0 takes ((int)((pad + 5 + radius) / 10) * 2 + 1)^2 entries of
  orderedNeighborOffsets (MoveNext @0x182accf30 walks them; bloon radius / MOAB circles as before), so a radius-3 wall
  sees only its own cell. cantHitMoab = Projectile.CalcCantTargetMoab @0x180fb3de0 (unless onlyHitMoab): any
  behaviour's CantTargetMoab; FilterOutTag @0x180f4a9e0 tag "Moabs"; FilterWithTag @0x180f4bc20 moabTag ? inclusive :
  false; FilterWithTags @0x180f4bf30 any tag "Moabs" / "Purple" / BloonType.IsMoab (.cctor @0x1814c06e0: Moab, Bfb,
  Zomg, Ddt, Bad) -> inclusive ? found : !found; FilterMoab (ICF @0x180f49880) flip. The clone used margin 0 only for
  an excluded "Moabs" tag. Now build_game_data.py exports `cant_moab` and the margin follows it.
- HYPOTHESIS (recording-only): such a shot never hits MOAB-class (silas_l20_r80 rt 618 ZOMG in a wall's cell, cargo
  rt 449); the reader isn't found (MoveNext's circle test alone doesn't explain it: without the filter those regress).
  57.4 recordings (silas_l19, hero_maps_bm cargo) show walls hitting MOABs: a 58.x change, not found in the 58.0 diff.
- Switch RRBTD6_NO_CANTHITMOAB. Data: local game.json + mk/*.json patched with `cant_moab` (keyed by filters /
  exclude / require tags); hosted data needs republishing.
- Sets silas psi gwen dand geraldo druid engineer glue* heli ice* mortar mermonkey sky scrapper hero_levels hero_maps*
  lives mk* combo* paragon t5_maps map maps maptowers vs RRBTD6_NO_CANTHITMOAB: newly match 21 (Silas hero_levels
  l04-l19, 6 hero_maps Silas maps); newly differ 7, all 57.4 (dated <= 2026-11-30): silas/silas_l20_r80,
  psi/psi_l20_r80, hero_maps_bm/map_cargo_silas_l10_r40, lives + mk_hero silas_l10_mk, mk_hero psi_l20_mk /
  silas_l20_mk (re-record them).
- Left: lives/psi_l20_r80 now has every bloon frame right; only Psi projectile records differ from rt 862 (clone 3
  shots at (-149.94, -22.9) / 54 throws, game none). hero_maps cargo_silas: 1 position frame. spillway_silas rt 1918
  cash 1 off. Item 3 (shipcapture / adorastemple rt 30 MOAB distance, skulltweak / patspond spawn ulps) not looked at.

## 58.x diff sweep (2026-12-08): path ends from the game's tables, not the flat outline (P-PATHENDSQUICK, P-PREPNOLEAK, LeakPoint)
- Grouped the 273 differing 58.x recordings (first differences). Biggest shared cause: since export_map.py builds
  map.json itself (2026-12-01) paths carry no dumped spawn / leak, and `Game::path_ends` fell back to crossing the
  FLAT points every 0.01. The game (Path.InitEntryExits 58.1 @0x1812b3af0, IsPointOnMap @0x1812b45c0) scans
  pointInfos (CalcPointInfo: 3D point distances, already built by complete_map_path) and uses (float)i x 0.01.
  On raised tracks the 3D path is longer: KartsNDarts leak 1136.82 vs flat 1103.48 (dump), Quarry 1281 vs 1272.94,
  WaterPark 896.71 vs 864.61, LuminousCove, AdorasTemple, ShipCapture spawn 46.99 vs 46.54, Workshop 71.07 vs
  71.06: MOABs leaked early (game cash 10000000 / lives 1000000 vs clone +140 / -616), rt 30 MOAB distances.
  Fix in path_ends (RRBTD6_NO_PATHENDSQUICK).
- PreGamePrep's paths required a dumped leakDist (P-PREPEND filter), so every MK recording's rt-1 spike piles
  fell back to the flat track ends (mk_maps 39, mk_maptowers 16 at rt 1). GetTrackEndPoints @0x181293b00 has no
  such test: a path without one is kept (RRBTD6_NO_PREPNOLEAK).
- LeakPoint: Path.get_Def (58.1 @0x18181fd50) sets PathModel.leakPoint from the first LeakPoint component in the
  path's children; CalcPointInfo (@0x1812b2060) gives leakDist the running length at the point equal to it
  (DarkDungeons x5, MidnightMansion x3, DarkCastle PathMerge2). export_map.py writes `leak_at` (point index;
  RRBTD6_NO_LEAKPOINT), the clone uses dists[leak_at] (RRBTD6_NO_LEAKAT). Values equal the dumps (374.61084,
  323.0065, ...). local_extracted maps darkcastle / darkdungeons / midnightmansion patched (leak_at only);
  hosted data needs republishing. No recording changed with it (darkdungeons ones differ for another reason).
  SpawnPoint (same pattern, spawnPoint) not seen in the paths checked; not exported.
- Result over the 2363 58.x pending recordings: 273 -> 183 differing, newly differ none (newly match 90: mk_maps 31,
  mk_maptowers 14, lives 17, hero_maps* 23, ...).
- Left (183), grouped: Rosalia projectiles (~30, known family); darkdungeons / midnightmansion lives (game leaks a
  Black at 346.69 that the clone keeps, rt 867: not the leak distance); balance / bloonariusprime hero_maps
  (projectile / bloon positions, Psi / Corvus / Benjamin); spillway 1-ulp bloon y (rotated transform levels,
  998/1959 dump points still off); coveredgarden / cargo_silas 1-ulp projectile; Ice 050/052/250 pierce
  999 vs 300/998; farm 005/025/205 lives at rt 1837; heli 050/052/250; ninja 050/052/250/520; scrapper 003-005
  rt 1-7; mermonkey 004 / 320; bucc / ninja / ice paragons; mk_maps workshop / balance / coveredgarden / cargo /
  spillway / darkdungeons / midnightmansion; peninsula mermonkey (48, 56) proj; sanctuary platforms; polyphemus
  eye/water; glacialtrail freeze.

## Rosalia cluster (2026-12-08): four rules (P-UNTILLEAKCALC, P-ROSASPAWN refuted, P-BOOSTENDSTAY, P-ROSARANGE)
- **untilLeak lost since 2026-12-01.** export_map.py's map.json carries no dumped `until_leak`, so a path with an
  exit router counted only its own length in leak_dist / seg_until_leak (First across chained paths: Ravine,
  Sanctuary, Balance, AncientPortal, Workshop, ...). Path.get_MaxDistUntilLeak (@0x180f70b10): totalPathLength +
  the router's Splitter.get_MaxDistUntilLeak (@0x180f62fe0: max of its paths', recursive), else leakDist. Now
  computed in Game::path_until_leaks (last pointInfo distance + max of exits); equals every recorder dump that
  resolves by name (Ravine Path1 317.1406 = 54.52 + 262.62, Sanctuary PathEntranceL 391.48 = 232.39 + 159.09).
  RRBTD6_NO_UNTILLEAKCALC. map_ravine_rosalia rt 670: First is Black 1225 just routed onto Path2-split2.
- **P-ROSASPAWN refuted, now off** (RRBTD6_ROSASPAWN turns it on): the "turn toward the new Black the frame it
  appears" was the 58.0 home destination (no target): ravine rt 630 toward (-48, 60); lives/rosalia_l10_mk rt 682
  toward (-112.8, -30.9), rotation unchanged both times.
- **58.x Flight Boost end: no jump home.** FlightBoostAbility.Deactivate (58.0 @0x1811609a0) / Process
  (@0x181160cb0) no longer TogglePursuit(false); she keeps pursuing unboosted (the mutator goes before her move
  that frame: rt 1600 speed 42.39 = cap 80 x 0.53). The 58.2 RosaliaMovement.Process (@0x1810b68e0) jumps her
  home only when AirUnit.IsGrounded (@0x18100d1f0, groundedAreaId != -1) on a blocking area (not modelled; not
  seen). RRBTD6_NO_BOOSTENDSTAY.
- **Pursuit range.** GetBloonTarget (58.2 @0x1810b3ff0) uses 99999 only while RosaliaMovementModel.isGlobal
  (+0xc0), set by the boost's AirUnitMutator.Mutate (@0x1815cb250); the models have it false, so unboosted it is
  towerModel.range (50) from the tower's Position; the leader counts only with its frame-start segment in range
  (+2). lives/rosalia_l10_mk rt 1629: she drops Black 3308 (segment 39, 55.7 from her placement) for 3468.
  RRBTD6_NO_ROSARANGE. (A towerModel.range changed by range buffs is not applied: the clone reads tier.range.)
- rosalia_l10_mk, hero_levels rosalia_l12_r60 and map_ravine_rosalia_l10_r40 now MATCH.
- Left (3): rosalia/rosalia_l10_r40 (only 5 position frames: a game projectile at (-50.8, 29.997) at rt 753 the
  clone lacks; bloons / state equal); hero_levels/rosalia_l18_r80 (projectile 0.003 off at rt 1456, cash 0.6 at
  1915, MOAB popped one frame apart); hero_maps4/map_bloonariusprime_rosalia_l10_r40 (clone throws at rt 1253,
  game at 1306: two clone projectiles at (-107.4, -80.8) / (-111.0, -80.4)). Also: 2 map_logic unit tests fail
  (area_active_and_price_buffs, selling_takes_the_cash...), not touched by this change.

## 2026-12-09: DarkDungeons / MidnightMansion leaks, CHIMPS farm lives, Grand Sabotage range (P-BONUSLIVESMODE, P-ZONERANGELIFE)
- **DarkDungeons / MidnightMansion "game leaks a Black at 346.69": already fixed.** All 14 recordings (hero_maps2/6/8,
  lives, maps, maptowers, mk_maps, mk_maptowers) MATCH on the current tree. With RRBTD6_NO_LEAKAT the old symptom comes
  back exactly (lives/map_darkdungeons_dart_205_r40 rt 867, Black 346.68936 kept), so it was the LeakPoint `leak_at` rule
  (the 12-08 note "no recording changed" was a run before the Mac had the patched map.json). Hosted data still needs
  republishing for it.
- **farm_005 / 025 / 205 (CHIMPS) rt 1837, clone +15 lives.** The x-x-5 farm's BonusLivesPerRoundModel is the
  SimulationBehaviors one (livesRestored 15, maxLivesAboveStartingLives 1.25). Its OnRoundEnd (58.2 @0x181245de0)
  returns when GameModel.gameMode is "Impoppable" or "Clicks" (literals 0x18575e710 / 0x1856fad70), then when
  Simulation.hasTakenLeakDamage (+0x268, set at the end of TakeDamage @0x180bfbe40); else health = min(health +
  livesRestored, startingHealth (+0x188) + maxLivesAboveStartingLives) (addss, not x). Clone: no bonus lives in CHIMPS /
  Impoppable (RRBTD6_NO_BONUSLIVESMODE). OPEN: the hasTakenLeakDamage test breaks lives/bananafarm_005_mk (rt 1837: the
  game adds 15 the frame a MOAB leaks; the leak's TakeDamage seems to come after OnRoundEnd there), and the cap's
  additive form is not applied (the recorder's 1e6 lives_max cap stays); not applied until a recording separates them.
- **ninja_050 / 052 / 250 (Grand Saboteur).** Grand Sabotage's ActivateRangeSupportZone (Initialise 58.2 @0x1811423c0)
  makes a RangeMutator; 58.x RangeMutator.Mutate (@0x1811533e0; 57.4 @0x180d79db0 had no call) runs
  ApplyToChildProjectiles (@0x181152e20): each non-fixedRange attack's weapons' TravelStraits (paired by name with the
  unmutated model) get set_Lifespan(L x mult + L) if mult > 0, then set_Lifespan(additive / speedFrames x 1/60 + L)
  (constant 0x1843efca0 = 1/60). ninja_050 rt 209: the 0.62 s shuriken under +10 lives 39 frames, not 37. Clone:
  Buff.zone_life_* on every weapon's own shot of a tower-model attack (RRBTD6_NO_ZONERANGELIFE). Sub-projectile
  TravelStraits not stretched (none seen). Only users: Grand Sabotage, MonkeyBoostPro's TheWatcher zone.
- Result over psets (124 sets, Mac): DIFF 492 -> 486, newly match ninja_050 / 052 / 250 and farm_005 / 025 / 205,
  newly differ none; farm 22 -> 25/25, ninja 31 -> 34/35.
- Left in this list: ninja_520 (rt 255, the game has ~8 projectiles at (-114.68, -19.75) the clone lacks: Grandmaster
  Ninja, not looked at); heli 050 / 052 / 250 (rt 199-238, a Special Poperations projectile ~0.1 off, then heli_250
  pops differ at rt 218; not looked at).

## 2026-12-09: wind-carried targets (P-WINDCELL, P-WINDLATE): ninja_520, heli 050 / 052 / 250
- **ninja_520 rt 255** (not a Grandmaster rule): the clone threw the 8 shurikens at Blue 25, the game at Yellow 1359
  (clone 4), both Distraction-carried, off-track, in the Ninja's grid cell. The clone ordered the off-track pick by the
  frame-before filing (cell_pos -111.05, cell 9 for 1359), the game by where it is now (-112.72, cell 8, first by list
  order), as P-TRANCECELL already has for tranced bloons. HYPOTHESIS P-WINDCELL: the tower search's off-track order
  takes a wind-carried bloon in its current cell, ties by Path.bloonsList (RRBTD6_NO_WINDCELL). Same fix for
  heli_050 rt 238 (the Marine's pick among Downdraft-carried bloons). The collision pass keeps the old filing (the
  2026-11 helipilot_040_mk try that filed carried bloons by b.pos everywhere lost heli / druid).
- **heli_052 rt 199 / heli_250 rt 217**: the Marine (made at 120) retargets a Downdraft-carried Ceramic; the game aims
  -5.05 (its spot as the frame began, -93.97), the clone shot at its moved spot (-95.27, -11.48) since the bloon (older
  than the Marine) was moved in process_bloons_before. 58.2 Bloon.Process (@0x1812ed2f0) returns before the track move
  while offTrackCount > 0: the carried move is MoveWithWind.Process, in the behaviour's own place (its attaching).
  HYPOTHESIS P-WINDLATE: a carried bloon whose wind began at or after an Attack's stamp isn't moved early for it
  (`wind_since`, RRBTD6_NO_WINDLATE). INFERRED: wind_since (first attach) rather than the newest re-attach.
- Result over psets (Mac): DIFF 486 -> 459, newly differ none; mine: ninja_520, heli_050 / 052 / 250 (ninja 35/35,
  heli 27/27). The other 23 (Silas sets, mermonkey_004) match with both flags off too: someone else's data/code since
  the baseline.

## 2026-12-09: 58.2 root batch (bucc spike sniper druid ice mermonkey sub engineer; not ninja, which is 11-01 data)

Root `--root` counts before this pass: bucc 45/67, spike 32/47, sniper 42/56, druid 33/46, ice 57/63, mermonkey 78/84,
sub 54/60, engineer 41/46. Groups by first difference (49 are new 12-09 paragon recordings, 27 are 12-08 tier ones):
- SOLVED P-ACTIVATEROUNDEND (VERIFIED-DISASM): spike_140 / 150 / 240, Spike Storm one volley too many after the round
  ends. ActivateAttack.OnRoundEnd (58.2 @0x18112a920) = RemoveProcess (@0x18112ad30); ActivateAttackModel.endOnRoundEnd
  (+0x3b) is set on Spike Storm (and the one-shot Tsar Bomba). Data field `end_on_round_end`
  (tools/rec/patch_activate_round_end.py for built data). Also newly match: map_geared/infernal_engineer_204_r40,
  spike_paragon_r40; 0 newly differ on 21 pending sets.
- Open, paragon totem0-2 (all towers): the first difference is the same for totem 0, 1, 2 and differs by tower (spike: Geraldo
  L20 LightningProj's on_contact Explosion at rt 123 missing in the clone, 6 position frames only; bucc: a paragon
  Projectile at 121 only in the game; sub AirburstSplit 124, druid 82, ice ShardSpawner 268, sniper Shrapnel 716).
- Open, paragon inv1-6 / auto: bucc rt 96 (a clone-only projectile at (-34.7, 20.6)), sniper rt 238 (bloon positions),
  spike rt 662 (a projectile 0.04 off).
  bucc (2026-12-09 look): the rt-96 shot is the 4th throw of a plane the clone keeps. The 5-0-0's plane spawner
  fired at 59 and its plane (tower 808, Attack + Attack Radial, rates 11 / 108) appears at 62, after the Paragon
  (61). The game fires it at 63 / 74 / 85 and removes it after rt 89 (its 88 damage folds into the Paragon's TD
  at 89); the Paragon's own planes come from its spawner at 182 / 257 / 347 (969, 1099, 1309). The clone keeps
  808 for 175 throws and its spawner throws at 181 / 256. bucc_paragon_pop is the same family: a plane 606 at
  the 60 merge lives one frame (only its W lines), so the throw report's tower indexes shift (bloons and
  positions exact). Open: what destroys a pre-Paragon plane and when (62 -> 89 here, the same frame in _pop).
  Look at the Paragon upgrade's sub-tower handling (Tower.UpgradeToParagon / TowerCreateTowerModel's parent
  checks) and the clone's plane-model STAND-IN after `sync_pets` in the upgrade code.
- DONE 2026-12-09, bucc_101-104 / 201 / 203 / 301 / 302 (P-LOSOFFSIGN): the second throw's Target was the MOAB's
  front collision circle in the clone, its centre in the game: the clone's segment line of sight from the
  CheckFromOffset point had additionalRotation's sign flipped (GetPathSegmentsInRange 58.2 @0x1810cfba0:
  Vector2.Rotate(offset, additionalRotation + get_Rotation(point - tower)), Rotate clockwise), so for the
  Buccaneer (-90, the only tower with a non-zero additionalRotation and an eject) it looked from the far side of
  the boat, behind LogBlocksL. Root bucc 45 -> 53/67. RRBTD6_NO_LOSOFFSIGN.
- DONE 2026-12-09, bucc_140 / 240 (P-ALTLINK): FireAlternateWeapon.EmissionStarted (58.2 @0x180f9c600, decompiled
  2026-12-09) arms the secondary (FireWhenAlternateWeaponIsReady.fireWeapon) only once it holds it; its first
  emission only finds and keeps it. Every bucc recording's FA lines show no look at a main's first fire; with the
  1-4-0's 58-frame Cannon and the 68-frame shared look the clone's looks ran one throw early (488/604/720 vs
  546/662/778). WeaponState.alt_linked. Root bucc 53 -> 55/67 (left: the 12 paragon ones). RRBTD6_NO_ALTLINK.
- spike_042 (2026-12-09): fixed by P-ROUNDSETTRACK (master d5535eb2, below: Spike Storm's onlyTargetPathsWithBloons
  lists made at the round set and again at their first Process). This branch's P-ABILROUNDSET (b8a69106, the same
  OnRoundSet shuffle for ability lists only, TrackSet.round_set) was dropped in the merge for it.
- Singles: druid_041/042/140/240/302/401/402/410, ice_051/150, mermonkey_024, sub_031, sniper_015, engineer_302/402.
## 2026-12-09: lg_* mixed-tower recordings (P-PTRZERO, P-GYRSTARTMAP, P-SUBABILITYINIT)
- lg_* = 10 random towers at random spots, ability_auto, no cursor (IN lines all inactive). 8/93 matched.
- **P-PTRZERO (VERIFIED-DECOMP):** TargetPointer.GetTarget returns RotateToPointer.lastPointerPos; Initialise (58.2
  @0x18110b0a0) sets it to SMath.Vector2's first static (`zero`), Process (@0x18110b270) updates it only from an
  active on-map cursor. So with no cursor a Dartling's Target is (0, 0), not the clone's forward point: lg_32's 4-0-2
  growing line is |(0,0) - start| long (cut by the blocker at 66.82), lg_70's 13.206 = |(12, 5.51)|. Clone: per-tower
  `last_ptr` ([0,0], set while a pointer is seen) is the Target; the turn still follows the forward point.
  RRBTD6_NO_PTRZERO. lg_32 matches; lg_01/42/48 move on.
- **P-GYRSTARTMAP (VERIFIED-DECOMP):** GyrfalconPattern.SetInitialPosition (58.2 @0x1810f8480) puts handler y - 30
  through Map.GetPointWithinMap(p, 0): lg_78 / lg_14, a handler at y -106 starts its bird at -116. RRBTD6_NO_GYRSTARTMAP.
- **P-SUBABILITYINIT:** a sub-tower's abilities get Ability.Initialise's cooldownFrames x 0.33 when it is made
  (sync_abilities in spawn_sub): lg_60's T-Rex (made rt 1) stomps first at 793, not 2 (the harness's ability_auto
  found no cooldown entry yet). RRBTD6_NO_SUBABILITYINIT. lg_60 matches.
- Refuted: no turning at all while the cursor is inactive (tower-turning branch): lg_56's 2-4-0 darts do drift
  (game x 84.14371; no-turn gives 84.0). Its remaining 0.003 diff is the drift's size: open.
  (2026-12-10: superseded by P-PTRHOLDTURN, the tower does not turn; lg_56's W rot is 0 all 9000 frames, so
  its dart drift is something else.)
- Left, by first difference (other owners): Bloonscrapper x-x-4/5 rt 1-7 shots missing in the clone (lg_00, 29, 36,
  39, 50, 68, 80, 88, 91, 92, 93: bosses session); lg_40 rt 16, a Sniper 2-5-0's shrapnel under a Skywarden-110
  (+3 range_life) lives 16 frames in the clone, 14 in the game (data 0.2 s = 12; sniper is the challenges session's);
  Druid lg_44 / lg_80 weapon throws (challenges). Mine not yet looked at: Desperado (lg_14 rt 429 weapon 1),
  rt 1-5 small projectile offsets (lg_17, 18, 22, 24, 35, 72, 84, 26, 65).
- helipilot_040_mk_bf (coordinator's newly-differ): MATCHES on master d77303b7 in ~/rrbtd6-regress-tower2, with and
  without NO_WINDCELL / NO_WINDLATE; the mac_regress run there re-sent 90 data files, so likely stale data in the
  other folder.
- **P-VISUNPLACED (2026-12-09, VERIFIED-DECOMP):** Attack.GetVisibleTargets / GetVisibleTarget (58.2 @0x1810d0ea0 /
  @0x1810d0b30) walk the attack's visiblePathSegments, so `unplaced` bloons (an instant shot's pop children) aren't
  counted by Standoff / BloonDistanceRateBonus. lg_14 rt 384: the Desperado rifle pops a MOAB; the game's Standoff
  counts 3 (2 Leads + the MOAB's own Ceramic) for a 45-frame cooldown, the clone counted 6 (58). lg_14 first diff
  429 -> 456 (a projectile 0.16 off near (47, 59), not looked at); psets unchanged (2778), none dropped.
- rt 1-5 small offsets (lg_10, 17, 22, 24, 65, 72, 84): all next to an Engineer (challenges session's tower).
  Sentries (Spawner RandomPosition [8, 60] for x-4-x): the game's landing spot isn't any adjacent pair of the
  clone's synced draws, so the synced stream is out of step before rt 1 (the recordings log RES draws only during
  setup; can't line it up). lg_72's 0-4-0 Cleansing Foam (TargetType Point, 3.34 long) moves 2.68 in its first frame
  in the game (samples[16] of 29), 2.02 in the clone: arrive time differs. Both left to the Engineer owner.

## 58.2 big batch: hr_* / md_* (2026-12-09)

- 58.2 game data has none of import_paths.py's dumped path tables (no `dists`/`quick`/`reverse_paths` on any of
  91 maps): forward paths are built by `complete_map_path` (exact), Reverse now too (ReverseAllPoints @0x181817400
  + CalcPointInfo). md_reverse_cargo/quad/ravine still differ; md_reverse_tutorial down to projectiles at rt 1117.
- md_* ask for Hard Reverse / Apopalypse / Deflation: compare_recording composes them (difficulty + pairing delta).
  md cargo/quad (all modes) differ from rt 2 on projectile positions: not mode-related, open.
- Supports' FilterTowerByPlaceableAreaModel was dropped by build_game_data (Brickell's +1 pierce is water-only):
  exporter fixed; local game.json patched; hosted data needs publish_data.sh.
- hr_*_team remaining diffs differ per hero (Corvus, Psi, Silas, Benjamin, Quincy, Rosalia...): no common cause found.
- md_*_cargo / P-SPIRITALL (2026-12-09): FIXED. The Wall of Fire's point and offset were right (TargetTrackOrDefault:
  the segment nearest the tower, + NextDouble x 4 - 2 per axis); the clone drew the wrong values because the
  Druid 0-5-2's SpiritOfTheForest.GeneratePositions (58.2 @0x1810c5270) walks PathManager.paths (+0x58), every path
  incl. hidden + inactive: on Cargo 86 draw pairs (PathStandard 43 + PathSpecial 43), the clone 43. Now
  `spirit_segs` (map path order; in Reverse an inactive path reversed too, P-SPIRITREV, md_reverse_cargo needs it).
  RRBTD6_NO_SPIRITALL / RRBTD6_NO_SPIRITREV. md 9 -> 11/24 (apopalypse_cargo, reverse_cargo), update58 838 -> 840;
  druid (root + pending), _canary582, _complex, lives, maptowers, mk_sub/t5/up, paragon unchanged, 0 newly differ.
  Note: in-frame synced draws are `R d` lines; `RES` lines are pre-frame (map/tower setup) only.
  The other md_*_cargo/quad still differ later (next cause not traced).
- hr_*_team lead (2026-12-09, not fixed): the team scenario is hero + SuperMonkey-500 (made at tier: temple_created
  presets every set at 40001) + Bomb 4-2-0 + Village 3-2-0 on Tutorial. hr_sauda_l5_team first diff rt 624: the
  True Sun God's Military planes (TruePlaneSpawner sub-towers 1196/1222, at the temple) drop bombs whose contact
  makes BombExplosion 33 / Impact 33 / DoT 8 in the game; the clone has 30 / 5 there. The planes do take the
  temple's TrueTemplePierce (+3, PierceSupport) and the bomb's buffed spec has its child at 33 when it lands, so the
  3 is lost after: either the child spends it in its own frame (the game records 33 at creation) or Impact / DoT
  are made by a path pierce_all doesn't walk (the DoT isn't in the exported projectile tree). Next: dump the
  clone's children over rt 624-625 and read the game's bomb child models (the plane's alternate projectile).
  P-PIERCEALL is now VERIFIED-DECOMP (PierceSupport.MutatorTower.Mutate 58.2 @0x1810a2fc0, GetDescendants).

Etienne eject (2026-12-09): hero_new/etienne_l10_r40 and etienne_l20_r80 (recorded 2026-11-23) differ from
rt 1 since the 58.1/58.2 data: Etienne levels 8+ `attacks[1].weapons[0].eject` is (0, 11, -3.6) in the 58.0-era
game_580/game.json and (0, 0, 0) in today's export; the Nov 23 game ejects at +11 / z -3.6 (P at y -17.82), the
Dec 2 re-records (etienne/, lives/, _canary582/) at the tower spot and match. No code change (Dec 7 code + 58.x
data differs too; Dec 7 code + game_580 data matches both): the hero_new pair are stale pre-58 recordings.

- P-AREASORT (2026-12-09, Engineer leads): Map.CreateMap (58.2 @0x1812933d0, inlined in Map.Initialise) sorts
  map.areas by AreaModel.height descending, ties by oo ascending (<CreateMap>b__37_1 @0x1812a2ba0); the recordings'
  `# area` lines (lg_10, Ravine) list exactly that order, ties included. The clone kept the export order (76/79 maps
  not height-sorted), so GetAreaAtPoint / GetTerrainHeight took Land 22 before PathEdge 26: lg_72's Cleansing Foam
  spread target timed to z 22, not 26 (first step 2.02 vs 2.68). Now sorted (base area stays first, searched last).
  RRBTD6_NO_AREASORT. psets: map_shipcapture/sunkencolumns_engineer_204_r40 newly match, 0 newly differ; root lg/bucc/
  spike/sniper/druid/ice/mermonkey/sub/engineer unchanged in counts; lg_72 first diff rt 2 -> 5, lg_10 rt 1-5 -> 1390.
- P-SEGZ (2026-12-09): PathSegment..ctor (@0x180f6d050) pointHeight (+0x34) = DistanceToPointInfo(centre).point.z + 2,
  what ToVector3 gives a track Target; the clone used 2 everywhere. Now from the track's quick_z (segment nearest the
  point). lg_84 rt 2: WaterPark's Cleansing Foam timed to z 56.3 (track 54.3) matches exactly; first diff -> rt 5.
  psets / root unchanged (no newly differ). RRBTD6_NO_SEGZ.
- lg after P-AREASORT / P-SEGZ: lg_65 rt 5 is a Dartling-100 dart's heading (-4.38 vs +0.46: no-cursor Dartling aim,
  not Engineer); lg_17 rt 7 an Alchemist-203 potion from z 57 on SunkenColumns (step 7.14 vs 2.76, arrive timing);
  lg_22 rt 17 a z-252 projectile; lg_24 rt 1125. No Sentry landing difference left in the first frames of these.
- Ice pulse: P-PULSELINK removed (2026-12-09). All 58.2 ice recordings (ice_050/052/250 re-recorded, ability_ice_050,
  late_ice_050_r98) have the global pulse: MultiEmission.Emit (@0x180f378f0) emits the secondary model as is and
  OnRangeChanged (@0x181062fa0) only re-radii a same-_name one. The Dec 2 ice_0x0 were an older build.
- P-BANKNOFIND (2026-12-09, lg_72 rt 5): Weapon.Process (@0x180f52080) calls Attack.FindTarget only when
  AttackModel.fireWithoutTarget (+0x5d) is false; Monkey Banks (x-3-x+, SendToBank) have it set, so their
  RandomPositionBasic never draws. The clone's 6 draws at rt 2 took the Mortar's spread draws (shell 3.3 off).
  lg_72 first diff rt 5 -> 1503 (bank throw count, #24 game 4683 / clone 4820, not looked at).

## 2026-12-09: rt_* random mixes, frame-1 synced draws (P-HEROLEVELRANDPOS, P-DRONEPROCESS, P-ONESHUFFLE)

rt is 21 -> 23/650. Method: the recordings cut to 3 frames (RRBTD6_RNG_LOG on the clone), with draws
lined up by value (the RES buffer is capped near 390 lines, so counts can't be compared). The
frame-1 start now lines up in all 446 runs it can be checked in (402 before). The frame-1 draw count
now matches in 589/650 (557 before the Gwendolin fix).
- P-HEROLEVELRANDPOS (VERIFIED-DECOMP): a hero levelled up at setup gets its new model, and
  RandomPosition.UpdatedModel (@0x180dd3b90) runs CalculatePossibleOffsets again, a second
  buffer + shuffle. Evidence: brickell_l07_r40 has 230 `RES m 230` setup draws, and the clone was
  230 behind in every rt Brickell 7+ recording (21 recordings). The harness's hero_levels loop
  calls random_pos_init.
- P-DRONEPROCESS (VERIFIED-DECOMP): DroneSupport.Process (@0x180d1f650) spawns the drones, so
  DroneIdle.Initialise's idle draw comes in the parent's first Process, inside frame 1 in tower
  order, not at placement (23 Etienne recordings were +1..+4 off). Implementation:
  DroneIdleState.idle_pending / Game.drone_idle_pending, drawn in towers_phase.
- P-ONESHUFFLE (HYPOTHESIS): the second start shuffle of a TargetTrackOrDefault list (obyn_l20_r80)
  happens only when the tower also has an onlyTargetPathsWithBloons track attack (the Totem) and is
  there before the round is set. Gwendolin's Cocktail of Fire list is shuffled once (gwen_l20_r80:
  one 11-point shuffle; rt_0142: one 3-point shuffle); 35 of the 36 rt Gwendolin recordings were off.
- Still off in frame 1 (not looked at): SpikeFactory-042 (4/4: the game draws 204..1528 more,
  rt_0284 tower 1), SpikeFactory-402, WizardMonkey-200/220, Alchemist-230/201 (the acid pool on
  KartsNDarts lists 20 points, the game 18: two lanes), Skywarden-100, NinjaMonkey-520,
  DartlingGunner-032. Later first diffs by class (from the earlier survey): state 96, bloon 62,
  clone-only projectiles 48. Single-tower sets don't all match either (alch 22/38, scrapper 13/17).

## 2026-12-09 (2): rt_* families, frame 1 (P-ROUNDSETTRACK, P-CLOSESTFIRST, live drone draw)

Tool: RRBTD6_RNG_LOG now tags each draw with the tower whose turn it is (`t<k>:<TowerName>`); cut a
recording at rt 4 (`awk '/^F /{if ($3>=4) exit} {print}'`) and compare the game's `R` lines with the
clone's draws per tower (the stream is shared, so counts and shuffle sizes, not values, tell usage).
- P-ROUNDSETTRACK (VERIFIED-DECOMP, replaces P-ONESHUFFLE and the "made twice" rule of
  supplied_track_point): TargetTrack.Initialise (@0x180e07c50) with onlyTargetPathsWithBloons
  subscribes OnRoundSet (@0x180db23b0 = GeneratePoints) and sets generatePoints, so a tower there when
  the round is set has the list made at the round set (start of frame 1, before any tower's Process,
  tower order, the attack's own range: no support mutators yet) and again at its first Process.
  Covers Obyn's Totem, Silas's Ice Wall, Spike Storm (SpikeFactory x-4-2 / x-5-2, ability attacks).
  Evidence: all 4 rt SpikeFactory-042 runs and spike_042 (58.2, now matches 3600 frames): Spike
  Storm's four lists at the frame's start and again after the tower's first throw; rt_0344: the Totem's
  list right after them; rt_0185: Silas's Ice Wall lists 20 points at the round set, 21 in its turn
  (a Monkey Village's range by then). Not at the early round end for ability attacks (spike_052 rt
  133: no Spike Storm lists, only the round start's). Obyn's Brambles (TargetTrackOrDefault) list is
  made once, as Gwendolin's: the "second shuffle" P-ONESHUFFLE modelled was the Totem's round-set list.
  RRBTD6_NO_ROUNDSETTRACK.
- Wizard 2-2-0 Wall of Fire, rt_0417 (open): ready at rt 1 under Jungle Drums (lastEmission 1,
  rateFrames 332), the game throws but draws nothing; the clone finds a closest track point and draws
  its two offsets. <GetTrackTargets>d__12 (@0x180e0bc60) yields a default Target with no draws when
  locationFound is false, so the game likely sees no in-range segment there (AnotherBrick's walls?
  the village's range mutator remaking the attack's segments that frame?). Tried "no point in the
  attack's first Process": wrong, update58 md_*_ravine / md_*_cargo (a 0-2-5 at rt 1) aim at a real
  point at once. Also: with no point the game still throws at the default Target; the clone doesn't.
- P-DRONEPROCESS for live placement: place_at_inner defers the drone's DroneIdle draw to the
  tower's first turn as the replay does (DroneSupport.Process @0x180d1f650).
Still open from the list: Alchemist-013 acid pool on KartsNDarts (rt_0058: the game shuffles 18
points, the clone 20; no range support nearby, look at Los / cant_moab margin / lanes); Engineer
0-4-1's Cleansing Foam (TargetSelectedPoint, start on track) throws at rt 1 in the clone, not in the
game (rt_0017, but that run is Geared and differs from rt 1 by the map anyway); Alchemist-401
(rt_0235: 16 draws vs the game's 14 in its turn); a x1.25 projectile pierce at rt 4 in rt_0284
(-12,71: 1248.75 vs 999, a Dartling 5-0-0) and rt_0417 ((140,-24): 7.5 vs 6); Wizard 0-5-0
Phoenix, Bloonscrapper first shot not looked at.

## 2026-12-09 (3): rt_* frame 4, Etienne's UAV (P-CAMOMODEL); acid pool lead

- P-CAMOMODEL (VERIFIED-DECOMP rule, recording-placed): TrackTargetSupplier.UpdatedModel
  (@0x180e09ed0) sets generatePoints, so any model change remakes a supplier's list at its next
  Process. A camo mutator going on is one: Etienne's UAV (made at frame 2) puts its global camo support
  on every tower at rt 4, and the game reshuffles both Spike Factories' main lists then (rt_0046:
  S27 / S20 after the mortars' draws; rt_0058: S4 for the SpikeFactory-010). Spike Storm's ability
  lists don't remake (as for the start-of-round buff). The signature in track_supply_refresh_one now
  hashes Buffs.camo for non-ability lists. rt_0046 RNG counts now match to frame 170 (first position
  difference rt 18 -> 90: a MonkeySub-400 missile 0.008 off, not this family). 1280 recordings
  (rt + spike/ninja/engineer/etienne/update58 selections): 0 newly differ, 0 newly match.
  RRBTD6_NO_CAMOMODEL. Also seen, not modelled: Etienne's drones have range 66 (his Range support)
  for frames 1-3 and 60 from rt 4 (rt_0046, rt_0058, etienne_l10_r40): the UAV's model change runs
  SyncMutators and strips his own support (cf. P-SYNCFROM); the clone has 60 from the start.
- Alchemist-013 acid pool, rt_0058 (open): the clone's 20 points (DBGE prints `DBGACID`) are 10
  pairs on KartsNDarts' two lanes inside the RemovableTyresRight infield, distances 26.9 .. 45.69 from
  the tower (44, 62). The game's 18 fit dropping exactly the two farthest (42.93, 45.69) and keeping
  42.33: a reach of about 42.5 (range 40.5 + 2 = 45 x 0.9?) when the list is made, though ATR shows
  45 at frame 3. rt_0000 / rt_0576 (Alchemist-003 / -004 on KartsNDarts, away from the tyres) match.
  Areas there are not blockers (isBlocker false, height 0).
- P-PETNOTMADE (HYPOTHESIS, recordings): BeastHandlerLeash.ProcessLeashedTower makes the pet tower in
  the handler's Process, so an Alchemist whose turn comes before the handler's in the pet's first
  frame (sub age < 2) enumerates TowerManager without it in TargetFriendly's MutatedOrder (one
  NextDouble per tower). rt_0107: Alchemist before the handler 8 draws, after it 10; rt_0154: 11.
  ~15 rt Alchemist runs now pass frame 1. RRBTD6_NO_PETNOTMADE.
- P-THROUGHWALLNOLOC (HYPOTHESIS, recordings): a TargetTrackOrDefault useClosestTrack attack with
  attackThroughWalls (Wizard Wall of Fire with Guided Magic) never finds closestPoint: the first wall
  at rt 30 draws nothing in all ~25 rt Wizard 1+/2+ middle runs, while 0-2-x .. 0-5-x draw two; the
  wall lands where the clone already put it (rt_0029 (52.62, -19.98)). Mechanism not traced
  (<GetVisibleInRangePathSegments>d__34 takes GetPathSegmentsInRangeFast when Attack+0xa4 is set).
  RRBTD6_NO_THROUGHWALLNOLOC.
- Both with P-CAMOMODEL: 2424 recordings (rt, update58, canaries, alch, beast, wizard, spike/ninja/
  engineer selections) 0 newly differ, newly match rt_0244, rt_0292, update58/lg_56; rt 26/650.
- Castle Revenge acid pool (rt_0143, Alchemist-103, attackThroughWalls): the game shuffles 13 points,
  the clone 52 (none behind walls matter: through walls; none invulnerable). 15 overlapping paths
  there: maybe only some paths' segments count (round's paths?). Open.

## 2026-12-09 (4): root sniper, Retaliation (P-TURBOBLOCK, P-TURBOROUNDTIME)
- sniper_015 (Cargo, Elite Defender): Retaliation from a lost life at rt 392, the recorder's forced Activate(true)
  at 400. VERIFIED-DECOMP 58.2: Ability.IsReady (@0x181126900) checks get_IsActive even when forced; Turbo.IsActive
  (@0x1811a16b0) is true while the tower carries its mutator unless TurboModel.dontBlockActivation (+0x40; set only
  on DanD's Transform Ability). So the forced activation leaves it (the clone renewed it, its 7 s ending at 819 for
  812). P-TURBOBLOCK in ability_active; data: Turbo.dont_block (build_game_data `dont_block`; local game.json,
  game_mk.json(.zst), game_mk_all.json patched on the PC and the Mac: 36 DanD blocks; hosted data needs republishing).
- Then it ended a frame early: Turbo.Activate (@0x1811a13c0) adds a timed mutator of lifespanFrames, one off per
  Mutable.RemoveExpiredMutators (@0x181277070, which skips a mutator flagged +0x1d unless its argument is set);
  its caller is virtual, not traced. The game's ends at rt 812 = F 813 with the round clock held at F 485:
  HYPOTHESIS P-TURBOROUNDTIME, counted on roundTime (ActiveTurbo.counted), as ability attacks' lifespans are.
  sniper_015 MATCH. RRBTD6_NO_TURBOBLOCK / RRBTD6_NO_TURBOROUNDTIME.
- sniper_040_mk58 rt 3255 (P-INSTANTLEAKED): a bounced bullet's Instant follows Green 367 (newer than the shot, so its
  spot before moving) as it leaks. Bloon.Leaked (@0x1812f2f80) ends in RootObject.Destroy (@0x181280ca0: isDestroyed
  at once), so the shot, processed before the bloon, still saw it valid: it moves to the leaking bloon's pre-move spot
  (Game.leaked_now), then bounces at 3257. MATCH. RRBTD6_NO_INSTANTLEAKED.
- DONE (P-BOUNTYCANUSE: CHIMPS zeroes the bounty's cash, so CashPerTowerInRange.CanUseAbility @0x181155bd0 is false and OnRoundEndSim @0x1811276f0 never activates it: no +1 life; not a leak/round-end order) druid_041 / 042 / 140 / 240 (Jungle's Bounty, Tutorial r40): rt 1837 a MOAB (137 hp) leaks as round 40 ends;
  game 1e6 -> 999384, the clone 999385. Clone: TakeDamage 616 at 1e6, then the round end's Jungle's Bounty
  BonusLivesOnAbility +1 (@0x18114c6a0: set_Health(health + amount)) goes in. Game numbers fit the round end running
  BEFORE the leak's damage: the +1 clamped at MaxHealth 1e6 (set_Health @0x180bfeb90; the recorder sets MaxHealth and
  MaxSoftcapHealth 1e6), then -616; bananafarm_005_mk's same frame (1e6 -> 999424 = +40 first, uncapped, then -616)
  agrees. But Bloon.Leaked (@0x1812f2f80) calls TakeDamage (@0x180bfbe40, immediate) before BloonManager.BloonLeak,
  so the round end must come before the MOAB's own Process: find what ends the round (RoundManager / Simulate order)
  with that MOAB still out. Not changed.

## 2026-12-09 (4): rt_* acid pool lists, Skywarden range filter (P-ACIDIDLE, P-HIGHESTTIER)

- P-ACIDIDLE (HYPOTHESIS, recordings; PathManager.GetPathSegmentsInRange @0x180f6ba10 takes a path
  when !isHidden || isActive): the acid pool's list counts the dormant paths' segments too, as the
  TrackTargetSupplier lists do (visible_points). rt_0018 / rt_0601: the game shuffles 21 / 19, the
  active path's 9 and the dormant one's. RRBTD6_NO_ACIDIDLE.
- P-HIGHESTTIER (VERIFIED-DECOMP FilterHighestTowerTier.FilterTowerModel @0x180e16b40): a support's
  FilterHighestTowerTierModel: for a tower whose baseId is in forTowerIds (any, with none listed), a
  hero passes unless applyFilterToHeroLevel, else minTier <= TowerModel.tier <= maxTier. The data
  build dropped it: the Skywarden's +3 RangeSupport reached every tower (maxTier 2 .. 5 by the
  Skywarden's tier); Rosalia 17-20's Dartling supports carry [4, 5, Dartling] too. rt_0079: the
  Alchemist 0-0-3 by a Skywarden 1-1-0 keeps range 45 in the game. New `highest_tier` support field
  (build_game_data.py; game_data step 26). RRBTD6_NO_HIGHESTTIER.
- Not a rule: the acid list is remade on a range change (alch_052's transformation +27 range at 121
  shuffles anew); rt_0079 / rt_0667's frame-2 remake was the Skywarden support above.
- Both: 2537 recordings (rt, update58, canaries, alch, beast, wizard, sky, rosalia, selections) 0
  newly differ, newly match rt_0649, update58/lg_40, lg_84; rosalia hero sets (37) unchanged. rt 27/650.
- Castle Revenge track lists: settled by P-PATHHIERARCHY, section (5). rt_0058 (KartsNDarts, one
  path): 18 vs 20, unexplained.
- DONE (2026-12-09, P-INTVGRID, RRBTD6_NO_INTVGRID): Ball Lightning's carried targets (CreateProjectileOnInterval ->
  BloonManager.GetTarget @0x18130ada0 -> Targetting.GetTargets @0x18131ac50, ignoreLineOfSight) come from
  CollisionGrid.GetInRange (@0x182abfc50: range, margin 40, override -1; init @0x182ac0640; MoveNext @0x182ac0880):
  own cell, bucket box inside the query box, or Position within range + bloon radius (+ MOAB circles) = `grid_hit`.
  Replaces P-CELLCIRCLE there. druid_401 rt 2406 (carried Blue 1413 53.9 away was bolted early) now to rt 3392
  (7 position frames: bolt / bloon label swap at one spot); druid_410, druid_420_strong newly match; newly differ none
  (druid root + pending druid mk_t4 mk_t5 mk_up update58 lives combo mk_combo). druid_302 still differs (other cause).

## 2026-12-09 (5): Castle Revenge's inactive path group (P-PATHHIERARCHY)

- VERIFIED-DECOMP MapLoader.GatherMapPaths @0x18180ff20: the MapModel's paths are
  currentMap.GetComponentsInChildren<Path>() (no includeInactive: false), each Path.get_Def. Castle
  Revenge keeps its old layout (Path1-4, PathMoabTop / Bottom and their PathSpawner) under an
  inactive "Paths" object, all active themselves; export_map.py checked only each path's own
  GameObject, so the clone had 15 paths, the game 9, and every track-point list by the castle
  counted the overlapping old paths too (rt_0143 acid 52 vs 13). export_map.py now skips a path
  with an inactive ancestor (rounds_maps step 7, which drops the old castlerevenge map.json once; map_mechanics 17 adds its logic again; RRBTD6_NO_PATHHIERARCHY at export). Only Castle
  Revenge has one (every map's mechanics.json scanned). rt_0143, rt_0279, rt_0342, rt_0564, rt_0675
  match through rt 60, rt_0542 / rt_0678 move from frame 1 to 49 / 60. 2542 recordings: 0 newly differ, mp_castlerevenge_mortar (both copies) newly matches; rt 27/650 (the Castle Revenge rt runs differ later).
## 2026-12-10: Dartling gap recordings, cursor inactive (P-PTRHOLDTURN)
- DONE **P-PTRHOLDTURN (VERIFIED-DECOMP):** RotateToPointer.Process (58.2 @0x18110b270) returns before turning while the
  InputManager cursor is inactive (+0x78) / ignored (+0x79) / off-map and positionOverride is unset, also for the
  tower-turning (rotateTower) branch. The clone kept turning that branch toward its forward point (eject-z drift
  toward 0): gaps_abil/dartling_050_a0_moab, cursor active rt 1..68, game holds 76.378136, the clone drifted to 0 and
  its rt-124 shot left on the round-40 MOAB. Held, the tower keeps its rotation (0 from placement, game_rot Some(0)).
  RRBTD6_NO_PTRHOLDTURN. All 10 dartling_040_a0_* / dartling_050_a0_* gap recordings match.
- DONE P-PIRANHAWATER (beast_300_up2) and P-SCRAPSELLPROJ (scrapper *_sold); OPEN: BeastHandlerUpgradeLock's lost-beast tier cap and requiredCount contribution rule (@0x181029ea0) not modelled.
## 2026-12-10: Alchemist potion retimed onto a bloon the collision pass destroys (P-ARRIVENOW)
- DONE **P-ARRIVENOW (VERIFIED-DECOMP):** the CollisionChecker runs first in the process list (Simulation.Simulate
  58.2 @0x180bf99d0), so a bloon popped in the pass is gone before an older ArriveAtTarget shot's own Process:
  OnBloonDestroyEvent (@0x180facb50) -> SetTarget (@0x180fad7e0) retimes it to the bloon's spot, and
  ArriveAtTarget.Process (@0x180face00) then finds perc >= 1 and, with expireOnArrival, expires that frame. The clone
  re-placed the already-moved potion but expired it a frame later (gaps_stack/wizardmonkey_stimulant rt 172: potion
  741's Green 698 popped by the newer bolt 750, AcidSplash 769 the same frame). RRBTD6_NO_ARRIVENOW. Newly match:
  gaps_stack wizardmonkey_stimulant / tackshooter_stimulant / supermonkey_drumsbrew, alchemist_200_t17 / 300_t17 /
  300_t42, root alchemist 15 (23 -> 38/39); 0 newly differ.
