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
