# Real BTD6 58.0 mods through tools/assets/official_mods.py

## 2026-12-02 checkpoint

The real-mod set (41 packages from the Content Browser, kept private in research/realmods) against
the 58.0 data: **22 of 41 import**. The three large ones (Double Projectiles Every Upgrade, Hypersonic
Towers, pigeon td 6: 1,763 / 3,345 / 2,798 edits) import under the 4 MiB mod.json cap.

Remaining refusals (a mod can have more than one):

- Bundles rooted on a TowerFamilyModel (new towers): modifier rules on the family, patch targets with
  no guid. Blocks 8. RustTD6 can express a new tower as `Edit::Tower{id, base}` + Sets on
  `/towers/<id>` and `/tower_tiers/<id>` (renderer/src/mod_content.rs). Exact conversion still needs
  the clone's guids and renames. Decomp to read: TowerFamilySources.Build / Realize / Ensure / Resolve
  (0x180631460, 0x180631a40, 0x180631660, 0x180632330), TowerFamilyModel.ExtractFrom / Rescope /
  ScopedName (0x1813c6be0, 0x1813c7730, 0x1813c7c40), ModGuidScope.get_DeriveMask (0x180568ac0) and
  the `<>c__DisplayClass36_0.<Derive>b__0` lambda (0x180587100). Derive XORs a mask into the guid of
  every model in the clone. build_game_data.py only emits its PLAYABLE towers.
- Round sets RustTD6 doesn't have: Mastery, Endurance, Accelerated, Rogue, or a mod's own set made
  from DefaultRoundSet. Blocks 6 (TLE, TLF, VUY, HGV, VUA, plus GSP's round part, which now imports).
  - VUA ("the F r e e dart monkey") imported before round sets were handled. It is now refused
    because it also patches Endurance/Mastery; its other edits are fine.
  - DefaultRoundSet / AlternateRoundSet import exactly (docs/dev/OFFICIAL_MODS.md, "Round sets").
  - Export status (checked 2026-12-02): `export_rounds.py` already writes every RoundSet asset to
    `local_extracted/data/round_sets.json` (incl. MasteryModeRoundSet, EnduranceRoundSet,
    AcceleratedRoundSet, RogueRoundSet + Rogue*Set variants). `build_game_data.py` (~line 4322) only
    emits DefaultRoundSet (rounds) and AlternateRoundSet (round_sets) into the game data, and
    `RUSTTD6_ROUND_SETS` in official_mods.py maps only those two. So the four missing sets are
    extracted but not emitted/mapped: see the follow-up chunks in HANDOFF's queue.
- Content Set roots outside towers/tower_tiers/bloons/modes/start/rounds/round_sets/freeplay:
  `heroes` (UEV, HGE), `power_towers` (CRY) and `power_projectiles` (AMT). Blocks 4. DONE 2026-12-02:
  the roots are now in `validate` (renderer/src/mod_content.rs) and SET_ROOTS (importer). compile()
  deserializes into GameData, so the values are type-checked. Not yet run against a full setup tree
  (the four packages' own remaining refusals, if any, show on the next real import).
- Types build_game_data.py doesn't read: ApplyModModel (VXM). Blocks 1.
  ApplyModModel analysis (2026-12-02, credit run): unlike DamageStateModel it can't just be read through.
  VXM ("3.5X money") does two things: Set `multiplier` 3.5 on KnowledgeModel MoMonkeyMoney's mutatorMods,
  and Adds a `knowledge.link` seed (`mods`, values.knowledge = MoMonkeyMoney) to every Hero / Primary /
  Military / Magic / Support tower (cascade AllDescendants). RustTD6 has no per-tower knowledge: Monkey
  Knowledge is baked at extraction (apply_mk.py all-minus-none dump -> game_mk.json; mk_mutate.py), so
  there is no field for a link to land in, and the KnowledgeModel Set has no target either. Supporting
  VXM needs a mod-visible knowledge model (per-tower link list + mutatorMods the sim applies, all in
  the sim and export), which is a feature, not an importer flag. Left refused; split in HANDOFF.
  DamageStateModel (GSP) is read (bloon `damageDisplayStates` -> `damage_models`, display only), so
  2026-12-02 it was added to READ_THROUGH_FIELDS in official_mods.py and its removal is no longer
  refused. Not run against a real GSP import (check its remaining refusals on the next one).

## TowerFamily clone rules (decompiled 2026-12-02, credit run; files under research/dumps/decomp/)

Research only, no code. Decomp: TowerFamilySources/{Build,Realize,Ensure,Resolve}, TowerFamilyModel/{Rescope,ScopedName},
ModGuidScope/{Derive,get_DeriveMask}, `<>c__DisplayClass36_0.<Derive>b__0`, ModelGuid/{MaskedWith,get_IsBase,ModFromDigest}.

- **Build / Ensure** (same body; Ensure first looks in `_byFamilyId[familyId]` and returns the cached clone, and
  stores a new one there): scope = `PackageGuids.Unowned(...).For("TowerFamilyModel", familyId)`; clone the base
  game's `GameModel.GetTowerFamily(familyId)` (deep copy, call at 0x181c343c0); `TowerFamilyModel.Rescope(clone,
  familyId)`; `ModGuidScope.Derive(scope, clone)`. Resolve = the `_byFamilyId` lookup only (null for empty id).
  Realize = clone the family, then run the mod's rules on it with `PackageApplier.ApplyInOrder` +
  `ApplyDeferredRemoves` (a `RuleSkipReasons` collects skips); returns the clone.
- **Rescope(family, familyId)** (no-op when familyId is empty): rename map old id -> `familyId + "_" + old`
  (String.Concat(familyId, "_", old); literal 0x1856ff378 = `_`) for `baseId` (+0x30), each tower in `towers`
  (+0x40, id at +0x20) and each upgrade in `upgrades` (+0x48, id at +0x20). Then `ModelUtils.RewriteStrings(family,
  map)` rewrites string fields over the whole family. Each upgrade's `LocsKey` is saved before the rewrite and
  written back to the upgrade's field +0x58 afterwards, so loc keys keep their ORIGINAL text.
- **ScopedName(a, b)**: `a + "_" + b`; an empty `a` gives `b`, an empty `b` gives `a`, both empty gives `""`.
- **Derive(scope, clone)**: only if the scope identity is a mod (identity+0x30 != 0) and clone != null: mask =
  `scope.DeriveMask`, applied to every model of the clone by `ModelGraph.EachModel` -> the Derive lambda.
- **DeriveMask** (cached on the identity; non-mod identity -> mask 0): `digest = Sha256Of("derive|" +
  Identity.Counted)` (literal 0x1856e4388 = `derive|`); `ModelGuid.ModFromDigest(digest)`: lo = first 8 bytes as a
  uint64 | 0x8000000000000000 (mod marker), hi = bytes 8..15 as a uint64 (byte order from helper 0x181390a70, not
  read; LE assumed).
- **Derive lambda** (per model): `guid = NodeGuids.GuidOf(m)`, `link = NodeGuids.LinkOf(m)`. `ModelGuid.IsBase`
  is true only for a non-zero guid without the mod bit. If guid IsBase: `newGuid = guid XOR mask` (MaskedWith: lo^lo,
  hi^hi), `SetGuid`, and `ModGuidLedger.Claim(newGuid, {package, family, origGuid})`. If link IsBase: the same XOR,
  `SetLink`, no claim. Zero or already-mod guids stay as they are.

Importer rules: a family clone's ids are `familyId + "_" + baseId/towerId/upgradeId` (loc keys unchanged); every
base model guid and link in the clone = original XOR mask. A mod's patch targets then carry guid = base guid XOR
mask, so mapping back is the same XOR. Open (not decompiled): `Identity.Counted` (the identity string),
`FUN_181390a70`'s byte order, which string fields `RewriteStrings` covers.

## 2026-12-02 mods-lane run: TowerFamily and real import blocked

- TowerFamily importer: not implemented. The mask needs `Identity.Counted` (the identity string hashed with
  `derive|`) and the byte order of `FUN_181390a70`, both still undecompiled; guessing would give wrong guids.
  Next step is a [read] chunk for those two, then the importer.
- Real re-import of UEV/HGE/CRY/AMT/VUA/TLE: `check()` on all six reports no refusals (UEV/HGE/VUA have 0
  operations, CRY 74, AMT 70, TLE 745). The full `official_mods.py import` can't run in this checkout:
  `local_extracted/game_model/sim_guids.bytes` is missing (needs a 58.0 setup run), so importer gaps past `check()` are unseen.

## 2026-12-02 second mods-lane run: TowerFamily still blocked
- Re-read `ModGuidScope.get_DeriveMask` (@0x180568ac0) and `ModelGuid.ModFromDigest` (@0x1813a6f70): mask =
  `ModFromDigest(Sha256Of("derive|" + Identity.Counted(scope.identity)))`, cached per scope; unowned scope (flag
  0x30 == 0) gives mask 0. `ModFromDigest` needs >= 16 digest bytes and calls `FUN_181390a70` once on bytes 0..7 and
  once on 8..15 (lo gets `| 0x8000...`).
- Still not in research/dumps/decomp: `Identity.Counted`, `FUN_181390a70`, `HashUtils.Sha256Of`. They need a new
  Ghidra decompile session (no ready tool in the repo), so the importer stays unimplemented. Next step: decompile
  those three, then write the importer.

## 2026-12-02 third mods-lane run: both open [mods] chunks still blocked
- TowerFamily importer: `Identity.Counted`, `FUN_181390a70`, `HashUtils.Sha256Of` are still not under research/dumps/decomp,
  so the guid mask can't be computed; not implemented (a [read] chunk for those three decompiles must come first).
- Real import of UEV/HGE/CRY/AMT/VUA/TLE: `local_extracted/game_model/` holds only `sim_model.bytes`; `sim_guids.bytes`
  is still missing (needs a 58.0 setup run), so the import can't run here.

## 2026-12-02 importer robustness run (all 41 files in research/realmods through check())

Tool: `python tools/assets/mod_refusals.py research/realmods [--ops]` (reasons grouped, `--ops` shows the selector
of each guid-less op). Result: 33 packages importable by `check()`, 8 refused (ASB, BGD, GBT, HKF, SBP, SVM, VVU, XMC;
no unreadable file, no crash). Every refusal is a new-tower package:
- `modifier rules on a TowerFamilyModel (editor) aren't supported yet` (8 packages): the TowerFamily importer, blocked
  above on `Identity.Counted` / byte order.
- 32 operations with selector `{"isSingleton": true}`, type and rootType `TowerFamilyModel`, path `displayName`: they
  edit the family model itself. Before, each printed as "operation <id>: its target has no guid" (32 lines); now
  `check()` gives one reason per model type ("operations on the TowerFamilyModel itself ... aren't supported yet").
  Only a RoundSetModel singleton root is resolved (`_apply_ops`).
- Nothing else is an importer-side gap; the rest needs the family importer. Test added in test_official_mods.py.

## 2026-12-02 fourth mods-lane run: refusal messages in the Mods screens

- TowerFamily importer and the real six-mod import: both still blocked (`Identity.Counted`, `FUN_181390a70`,
  `HashUtils.Sha256Of` not under research/dumps/decomp; `local_extracted/game_model/sim_guids.bytes` missing). Not touched.
- Mod Manager / Content Browser reasons (renderer/src/mod_browser.rs): `plain_reason` now words a TowerFamilyModel reason as
  "adds or changes a whole new tower ... can't import yet", maps "no such field" / "isn't a shipped node guid" to "changes
  something this version's data doesn't have", and any "ported" wording (seed builders) to the Mod Editor feature line. New
  `plain_reasons` lists each plain reason once and at most 8, then "...and N more." (big mods had one line per operation).
  Test: `mod_manager_lists_btd6_mods_apart_...`; `cargo test -j 2 --bin btd6-game mod_browser` 24 pass.

## 2026-12-02 fifth mods-lane run: TowerFamily guid mask RESOLVED (decompiler works: `python tools/il2cpp/decompile.py <VA|Type::Method>`)

The earlier runs said "no ready tool"; `tools/il2cpp/decompile.py` does it (files land in research/dumps/decomp/).
- `Identity.Counted(s)` @0x1805622f0 = `UTF8.GetByteCount(s).ToString(Invariant) + ":" + s` (literal 0x1856ca988 = `:`).
- `FUN_181390a70` @0x181390a70 reads 8 bytes as a uint64 and byte-swaps it: **big-endian** (not LE), for both halves.
- `DeriveMask` reads `identity+0x28` = **RootKey** and `identity+0x30` = **IsModRoot** (Identity fields: PackageId 0x10,
  RootType 0x18, RootId 0x20, RootKey 0x28, IsModRoot 0x30, `_mask` 0x68/0x70, `_hasMask` 0x78). So the mask is
  `ModFromDigest(SHA256(UTF8("derive|" + Counted(RootKey))))`, RootKey = `ModGuidScope.RootKeyOf(rootType, rootId)`
  (@0x180567ab0: `TowerFamilyModel/<familyId>` or `RoundSetModel/<id>`, else the root type; an empty id gives the type).
  **The mask depends on the root key only, not on the package id**, and `IsModRootOf` (@0x180566ad0) is true for every
  TowerFamilyModel root, so a family scope's mask is never 0 (the old "flag 0x30 == 0 gives 0" note meant a non-mod root).
  Assumed, not read (the Identity ctor @0x1805623b0 decompiles badly): ctor sets IsModRoot from `IsModRootOf`.
  `Sha256Of` @0x180690e40 = SHA256 of the UTF-8 bytes.
- Code: `counted`, `derive_mask`, `mask_guid`, `scoped_name`, `family_rename_map` in tools/assets/official_mods.py;
  tests `FamilyGuidTests` in tools/tests/test_official_mods.py (they check the formula, not a value from the game: no
  recorded family guid is available here to compare; with sim_guids.bytes + a real family mod, check that a mod's patch
  guids equal base guid XOR mask).
- Still open for the importer: building the family clone from the decoded base family (deep copy, ids renamed, every
  base model guid/link XOR mask, loc keys unchanged), which string fields `ModelUtils.RewriteStrings` covers, and the
  Realize rules path. `local_extracted/game_model/sim_guids.bytes` is still missing, so none of it can run here.

## 2026-12-02 sixth mods-lane run: the real import runs (58.0 data is in `C:\Users\Admin\Desktop\rrbtd6_58\local_extracted`)

This checkout still has no `sim_guids.bytes`, but the sibling folder `rrbtd6_58` has a full 58.0 extraction (decoded,
game_model, data). Run the importer against it without touching this tree's data:
`python tools/assets/official_mods.py import <...>/rrbtd6_58/local_extracted --mods target/mods_real --source research/realmods`
(~minutes; it makes and removes temp folders under that root), then `python tools/assets/import_report.py target/mods_real [name]`.
- Result over all 41 files: 30 imported, 11 skipped. UEV 260 edits, HGE 94, CRY 1876, AMT 1344, VUA 511, GSP 286, TLF 1.
- Importer gap fixed: Remove of a RoundModel / BloonGroupModel of a round set was refused ("game data doesn't read it") although
  `round_set_content` reads the shorter list back; `remove_where` now lets ROUND_TYPES through (as Add already did). GSP and TLF
  import now; test `RoundTests.test_remove_group_and_round`.
- Still skipped: 8 new-tower packages (TowerFamilyModel, see above), VXM (ApplyModModel, needs the knowledge model), HGV (a
  new round set made from DefaultRoundSet, RustTD6 can't play it), TLE: one group's end is 714.0000610351562 frames; that f32
  has no f32 seconds t with f32(f32(scale*t)*60) == it (60*t skips that value near 714), so it's a true limit, not a bug.

## 2026-12-02 seventh mods-lane run: what a family package really contains (measured on the 8 real family mods)

Checked against `rrbtd6_58/local_extracted/game_model/sim_guids.bytes` (229,957 shipped guids). No code changed.
- **The guid mask is NOT needed to read a package.** All 185 guid-carrying patch targets of the 8 family mods (ASB, BGD x6
  families, GBT, HKF, SBP, SVM x17, VVU, XMC) carry the plain BASE shipped guid (185/185 in sim_guids; XOR-ing the mask
  gives a non-shipped value every time). So `mask_guid` only describes the clone inside the game. Same for every rule
  `authoredOnGuid` (514/514 shipped) and every rule segment guid (672 shipped; the other 475 are `mod_<hex>` ids of nodes
  that an earlier Add rule of the same bundle created).
- Selector `equals` is always `<rootId>_<base name>` (185/185), so a clone tower is `<rootId>_<sourceId>` (bundle.sourceId =
  the base family, e.g. DartMonkey, Quincy) and an upgrade `<rootId>_<upgrade name>`. `member` is only `RootTower`
  (the tower itself) or `upgrades`.
- Bundle ops (`patches`): UpgradeModel `cost` Set (153), TowerFamilyModel `displayName` Set (32, the singleton with no guid
  that check() refuses), TowerModel `portrait` Set (sprite guid). Everything that changes the tower is in `modifiers`
  (`rootType TowerFamilyModel`, name `editor`): 514 rules, all `entityType Tower`, filters `ids [<rootId>_<sourceId>]`,
  `minTiers [0,0,0]`, cascade AllDescendants (512). Ops: Set display (63), Add behaviors (56), Logic range (32), Inc
  cost/rate/radius/pierce/damage/range/..., Retype emission (10): the same op kinds the GameModel rule path already handles.
- Consequence for the importer: no guid arithmetic at all. A family package = (1) a content tower `<rootId>_<sourceId>` and
  its tier towers copied from the base family's towers under the renamed ids (`family_rename_map`), (2) its `modifiers`
  rules run on that clone only (ids filter + cascade over its tiers), resolving base guids inside the clone's own subtree
  (the base tower and the clone share every guid, so the guid index must be per tower, not global), (3) the bundle ops
  (upgrade cost, portrait, displayName) as plain Sets on the clone. Missing and open: portrait/display asset guids of
  the mod's own sprites/prefabs (new art can't come from the shipped data), whether the clone's tiers are listed in the
  placement menu, and how `RustTD6` shows a second Dart Monkey (an `Edit::Tower{id, base}` exists in mod_content.rs).

Split into [mods] chunks in HANDOFF: (a) per-tower guid scope + rules on a cloned tower, (b) bundle ops + menu entry.

## 2026-12-02 eighth mods-lane run: TowerFamily importer written (7 of the 8 family mods import)

Code in tools/assets/official_mods.py (`clone_family`, `enter_scope`, `family_roots/part`, `family_singleton_set`,
`family_edits`, `apply_packages`), `EXTRA_TOWERS` in build_game_data.py, tests `FamilyGuidTests`.
- `clone_family` deep-copies the source family's towers + the upgrades they name under `<rootId>_<id>` with masked
  guids; `enter_scope` makes the BASE guids resolve to the copy while that bundle's patches/rules run, then restores.
  `RRBTD6_EXTRA_TOWERS` (env, set by the importer) makes build_game_data export the copy like a PLAYABLE tower.
- Output: a `tower` edit (`Edit::Tower{id, base}`: clones the source tower, tiers and shop entry, model stays the
  source's) + plain `set`/`copy` edits of the copy's difference from its source (`family_edits`; the copy is taken
  out of the compiled data first, otherwise `diff` replaced the whole `/tower_tiers` = 41 MB). Replaying the edits
  over the base data reproduces the clone exactly (checked on GBT: towers and 64 tiers equal).
- The family model's own `displayName` Set (singleton, no guid) is accepted by `check()` and stored in
  `model.family_ops`; it is NOT used yet (RustTD6's shop entries carry no name).
- Real run (`../rrbtd6_58/local_extracted`): 161 (VVU) to 11,462 (SVM) edits; mod.json 17 KB to 2.2 MB ("Prodigies"
  has 17 families). Imported: ASB, SBP, VVU, XMC, BGD, SVM, GBT. Skipped: HKF (family of the hero Quincy: `Edit::Tower`
  refuses hero bases and heroes are not in `towers` as PLAYABLE copies).
- NOT verified in the game: the copies' tier tables still name `<rootId>_<source>-xyz` ids; whether the sim / shop /
  upgrade UI accept a second Dart Monkey id was not run (needs a launch). Open: portrait (sprite guid of the mod's
  own art), the shop display name, hero families, mod-own sprites/prefabs.

## 2026-12-02 [read] run: Identity.Counted / guid byte order / RewriteStrings coverage

- `Identity.Counted` and the big-endian `FUN_181390a70` were already resolved (fifth mods-lane run above); this run read the
  rest: **which strings `ModelUtils.RewriteStrings(root, map)` rewrites** (decompiles in research/dumps/decomp/ModelUtils/
  RewriteStrings@1813bccd0 (entry), @1813bc620 (walk), StringFields@1813bce00, GraphWalkFields@1813bc300 and the lambdas
  `__c/_StringFields_b__7_0@1813ca0c0`, `_GraphWalkFields_b__9_0@1813c9e10`).
- Entry: null root or null map -> nothing; else a fresh `HashSet<object>` with `ModelUtils.ReferenceComparer` (reference
  identity) as the visited set, then the walk. `map` is an `IReadOnlyDictionary<string,string>`.
- Walk(o): type = o.GetType(); skip if `IsPrimitive` or `IsEnum`; skip if o is a `string`; skip if already visited
  (`visited.Add(o)` false). Otherwise, in this order:
  1. o is a `string[]`: every non-null element that is a KEY of map is replaced in place (exact whole-string match).
  2. else o is a (non-generic) `IEnumerable` (List, arrays of models, Dictionary...): Walk(each element). Elements that are
     strings are skipped, so a `List<string>` is NOT rewritten (only `string[]` and string fields are); a Dictionary is
     walked as boxed `KeyValuePair` structs, whose key/value string fields are set on a boxed copy, so the dictionary's own
     keys/values stay unchanged.
  3. else (a model object): for each field of `StringFields(type)`: `v = f.GetValue(o)`; if v is a key of map,
     `f.SetValue(o, map[v])`. Then for each field of `GraphWalkFields(type)`: Walk(f.GetValue(o)).
- `StringFields(type)` (cached per type): walk the type and its base types up to but excluding `object`; at each level
  `GetFields(Instance | Public | NonPublic | DeclaredOnly)` (0x36) keeping fields whose `FieldType == typeof(string)`.
  So **every** instance string field counts, private ones too (ids, names, `LocsKey`, icon/prefab names, ...).
- `GraphWalkFields(type)` (cached per type): `GetFields(Instance | Public | NonPublic)` (0x34, includes inherited), dropping
  fields whose type is primitive, an enum, or `string`, and the field named exactly **`childDependants`** (back-reference,
  would walk the whole graph). Value-type struct fields (Vector3 etc.) stay in the list but hold no mapped strings.
- Matching is **exact on the whole string, never a substring**: only a string equal to one of the map's keys is renamed
  (`baseId`, each tower id, each upgrade id, as listed in Rescope above). A string that merely contains an id stays.
  `Rescope` then writes each upgrade's saved `LocsKey` back, so the loc keys keep the original text.
- Importer consequence (no code change): a family clone = deep copy of the base family with a rename of every string field,
  at any depth, whose value is exactly a base id / tower id / upgrade id (TowerModel `name`, `baseId`, `upgrades[]` names,
  behaviours that name a tower or upgrade) and string[] elements equal to them; `List<string>` members are not renamed.
  `family_rename_map` (official_mods.py:698) already builds the map; the importer only has to reproduce "exact key match,
  everywhere in the clone, except the upgrades' `LocsKey` and `childDependants`".
- Tool: `tools/il2cpp/methods_of.py "~Substring"` now matches a substring of the type name, so compiler lambda classes
  (`<>c::<Method>b__N_0`) can be listed (`python tools/il2cpp/methods_of.py "~c"`, then grep the method name).

## 2026-12-02 [mods] run: the imported mods now load in the Rust game (end-to-end check)

- New ignored test `modding::content::tests::imported_official_mods_compile_and_their_towers_play` (renderer/src/mod_content.rs):
  `RRBTD6_REAL_MODS=<abs dir of imported mods> cargo test -j 2 --bin btd6-game imported_official_mods -- --ignored` parses each
  `mod.json` with `Manifest::parse`, `compile`s it over local_extracted/game/game.json (58.0), checks each added tower is in the shop
  and steps 120 frames. All 37 mods of a full import (`official_mods.py import ../rrbtd6_58/local_extracted --mods target/mods_real
  --source research/realmods`, ~10 min; the test ~5 min) pass now; before this run none of the big ones could load.
- Gap 1 (Rust): `Manifest::parse` capped `content` at 256 edits while the manifest cap had been raised to 4 MiB for converted mods
  (GBT 625 edits, UEV 260, CRY 1876, SVM 11,462). Now `MAX_CONTENT_EDITS` = 100,000 in modding.rs (the 4 MiB cap bounds it anyway).
- Gap 2 (exporter): APG ("swag's fighter plane") ends with a paragon RandomEmission count of -14; the Rust data field is a u32.
  RandomEmission.Emit @0x180c4a7a0 loops `i < count` (int at +0x34), so a negative count means no shots; build_game_data.py clamps to 0.
- Not run: placing a family copy and firing it in play (done in the next section); Parallel / RandomArc negative counts (decompile not read; read in the "negative counts" section at the end).

## 2026-12-02 [mods] run: family copies placed and fired against bloons

- New ignored test `imported_official_mods_towers_fire_at_bloons` (renderer/src/mod_content.rs, same `RRBTD6_REAL_MODS=<abs dir>`
  setup, ~2 min; `RRBTD6_TRACE=1` prints each tower): every added tower of the 37 imported mods (31 towers in 3 mods) is placed on the
  track (water towers unchecked via `place_at(.., false)`, no water on the test map), 30 Red + 10 Lead are spawned, 1200 frames run.
  Result: all 31 place; 26 fire / pop / change bloon health. Silent 5: MonkeyVillage (support) and BananaFarm (economy); the Pets
  mod's SniperMonkey copy (the mod itself sets its range to 1.0); Prodigies' MonkeyBuccaneer / MonkeySub copies (the plain
  MonkeyBuccaneer is silent in the same setup: no water). So no importer or data gap found for family copies.
- Setup trap (not a mod bug): `debug_spawn("Red", 40, 1500.0)` puts bloons past the end of the track (shorter than 1500); a
  Sniper shot then panics in the instant-hit collision pass (`game.rs` ~6105, a stale grid candidate index 47 of 37 bloons). Real
  play never leaves bloons beyond the end; spread them within the track (300 used).

## 2026-12-02 [mods] run: zero / negative emission counts

- Decompile (research/dumps/decomp): every emission loops a signed int, so `count <= 0` makes no shots. ParallelEmission.Emit
  @0x180c67930 returns when `*(int*)(model+0x38) <= i`; ArcEmission.Emit @0x180c37400 and RandomArcEmission.Emit @0x180c49d20
  loop `i < model+0x44` (SliceSize; RandomArc still draws its two doubles first); AdoraEmission.Emit @0x180c36640 `i < +0x30`;
  EmissionWithOffsets.Emit @0x180c3d170 `i < +0x38` (projectileCount). RandomEmission was done in the run above.
- build_game_data.py now clamps all of those to `max(0, n)` (the Rust field is u32; Adora's old `or 1` turned 0 into 1).
- Sim (`game.rs` emit, `let n = em.count`): it used `count.dmax(1)`, so a clamped 0 still threw one shot (the earlier
  RandomEmission clamp for APG's -14 did not silence it). Safe for vanilla: `python tools/assets/emission_zero_count.py` finds
  no emission with count 0 among 7,200 (Single 5,550, Arc 747, Random 203, RandomArc 183, Parallel 89, ...). `serde(default)`
  for a missing count is 1. `cargo test -j 2 --bin btd6-game mod` and the official_mods test pass; `compare.sh --root dart`
  is 67/80 with and without the change (the 13 diffs predate it).
- Not done: a mod whose edit sets count to 0 through the Rust mod editor (mod_content.rs) still takes the same path, now silent
  as in the game.

## 2026-12-02 [mods] run: HGV (a round set made from DefaultRoundSet), analysis only, no code

- HGV ("troll rounds") is one patch bundle `rootType RoundSetModel, rootId mod_rs_<hex>, sourceId DefaultRoundSet`: Adds / Sets
  on the clone's groups; manifest `usableInChallenges: true`. `round_roots` (official_mods.py ~5028) refuses it on purpose
  ("makes the round set ... which RustTD6 can't play").
- How RustTD6 picks a round set today: only `Mode.round_set` (build_game_data.py ~4164, from the mode's RoundSetModModel
  `roundsetName`), looked up in `GameData.round_sets` at game.rs ~8123 (`d.rounds = round_sets.remove(name)`). Nothing else
  selects one: the Rust `Challenge` (game/challenge.rs) and the challenge editor have no round-set field, and a mod manifest
  can't name a set to use. Offering a mod-made set therefore needs a selection path first; emitting it as
  `round_sets.<rootId>` alone would be dead data.
- What the game does (decompile): `DailyChallengeModel.PreApplyDC @0x1810a1250` (and GetModList @0x18109ebf0) turns the
  challenge's `roundSets` list (+0x68, names) into RoundSetModModels in the mod list, so a challenge picks sets by name;
  `RoundSetModModel.Mutate @0x18112ddf0` looks the name up first in a mod-provided table (`FUN_1826d5570`), then
  `GameData.MergeableRoundSetByName`. `GameModel.CreateModded @0x181067e80` calls `SetRoundSet(model, param_6, 0)` and the
  load path (`_LoadGameEnumerator.d__7.MoveNext` @0x18052c760) passes 0, so a plain match doesn't pick a mod's set: it is
  chosen through a challenge. Not decompiled: the table Mutate reads (who fills it from a mod's RoundSetModel),
  `RoundSetSources`, `GameModel.SetRoundSet`.
- Verdict: not contained. Needs (1) `Challenge.round_sets` applied in `apply_mode` like PreApplyDC (small, decompile-backed),
  (2) the importer emitting a mod-made set under its name and the Rust mod manifest carrying it, (3) a UI to choose it in the
  challenge editor (owner-visible; the real editor's round-set screen isn't read). HGV stays refused until then.

## 2026-12-02 [mods] run: Challenge.round_sets (step 1 of the HGV verdict above)

- `rrbtd6_coop::Challenge.round_sets: Vec<String>` (serde default, so older settings still parse; `valid()` caps 16 names of
  <= 64 alnum/`_`). `game/challenge.rs::apply_mode` sets `mode.round_set` to the last name, which `Game::new` then looks up in
  `GameData.round_sets` (unknown name: the mode's rounds stay). Decompile: `PreApplyDC @0x1810a1250` adds the list (+0x68) as
  RoundSetModModels only inside its startRules branch (the editor always has start rules). "Last name wins" is a HYPOTHESIS
  (`GameModel.SetRoundSet` and the mod-set table of `RoundSetModModel.Mutate` aren't decompiled).
- Test: `game::challenge::tests::challenge_round_sets_pick_the_round_set`. No UI, importer or manifest change: steps (2) and
  (3) of the verdict remain; HGV stays refused.

## 2026-12-02 [mods] run: RoundSet edit (step 2a) and the plan for 2b

- `Edit::RoundSet{id, base}` (renderer/src/mod_content.rs): copies `round_sets[base]` (`DefaultRoundSet` = the plain `rounds`
  list) to `round_sets[id]`; id must be a new identifier (not `DefaultRoundSet`), duplicates / unknown base are errors, at most
  256 sets after compile. A plain `set` is strict (path must exist), which is why a new key needs its own edit. Later `set`
  edits at `/round_sets/<id>/<round>/<group>/<field>` change the copy only. Test `round_set_clones_are_independent_copies`.
- HGV's shape (measured): one bundle `rootId mod_rs_..., sourceId DefaultRoundSet`, one target (RoundSetModel, selector =
  singleton + the source set's guid), 173 ops on `groups` (Add 27 / Remove 7) and the group fields end / bloon / start / count,
  each with `segments` [rounds(guid, whereIndex), groups(guid, whereKey name)]. The importer (2b) should take the clone path:
  `_apply_ops` line ~805 finds the node by `by_guid` (that would hit the SHIPPED set), so for a clone bundle map the selector
  guid of the source root to the clone root and let `match_element` (compares each list element's `guid_of`) walk the clone's
  copied elements; the clone must NOT register `by_guid` entries. Output: `round_set_content` of the clone -> `round_sets.<rootId>`
  in `modded`; `diff` against the base would replace `/round_sets` wholesale, so emit `{"op":"round_set"}` + Sets of the
  clone's difference from its source (as `family_edits` does for towers) instead.

## 2026-12-02 [mods] run: HGV step 2b, importer clones the source round set

- `Importer.round_roots` returns `(shipped names, [(rootId, sourceId)] clones, refusals)`. A RoundSetModel patch bundle whose
  `sourceId` is a shipped set RustTD6 has (`RUSTTD6_ROUND_SETS`) and whose `rootId` is a new identifier (Rust `identifier`
  rules, not a shipped name) is a clone; two different sources for one rootId, a modifier bundle or an unknown source stay refused.
- `clone_round_set(model, rid, src)` copies the source's RoundSetModel / RoundModel / BloonGroupModel records (new ids and arrays,
  `guid_of` / `link_of` / `round_groups` copied, NO `by_guid` entry, in `round_ids`), so a step's guid walk (`match_element`) finds
  the clone's own elements. `clone_root_node` maps the bundle's target (the source's singleton guid) to the clone's root in
  `_apply_ops`, the deferred Removes' `locate` and `patch_skips`. `drop_round_clone` removes it after each convert.
- `convert_many` emits `{"op":"round_set","id":rid,"base":src}` (first in the manifest, with the tower edits) plus Sets =
  `diff(shipped set's rounds, clone content, "/round_sets/<rid>")` (a round list of another length is one whole Set).
  Edits of the shipped source in the same package stay separate (the clone is taken from the SHIPPED set, as ResolveRoot does).
- Tests: `RoundTests.test_clone_takes_the_ops_and_leaves_the_source` (a segment Set lands on the clone only),
  `test_round_roots_names_the_clones`. NOT run: a real import of HGV (no `game_model/sim_guids.bytes` in this checkout, the
  data is pre-58.0). Step 3 (choosing the set in the challenge editor) is still open.

## 2026-12-03 [mods] run: HGV step 3, choosing a mod-made round set

- `challenge_editor.rs`: `ModEntry.round_sets` = ids of the manifest's `round_set` edits (host: catalog, guest: the room's manifests).
  A "Rounds: <mod name>" button (clone of the special-condition dropdown, right column of that row, hidden unless a picked mod
  makes sets) cycles mode rounds -> each set -> mode rounds into `Challenge.round_sets` (one entry; `apply_mode` plays the last).
  On Done, sets no picked mod offers are dropped; a guest's view shows the host's pick and can't click.
- Only mod-made sets are offered, not the shipped Alternate/Mastery/... ones: the editor has no GameData (would need a name list
  handed in like `challenge_towers` in hud.rs).
- Test `round_set_button_cycles_the_sets_of_the_mods_added`. NOT checked: the button's look (placement guessed from the prefab
  rects: row y -913, x 960, width 480) and a real HGV import (no 58.0 game_model here). DEVIATIONS.md has the line.

## 2026-12-03 [mods] run: HKF (family of the hero Quincy), hero copies

Decision: a hero copy is feasible on the Rust side (done), the importer side is NOT contained (left refused).
- Rust (done): `Edit::Tower` no longer refuses a hero base. The base is looked up in `shop`, else in `heroes` (the shop
  holds only the chosen hero; GameData.heroes lists all 18). A copy whose base entry is a hero goes into `heroes`, not
  `shop`; the F4 / profile hero choice (`with_hero` in main.rs, co-op `Replica.heroes`) then puts it into the shop's hero
  slot like any hero. `compile` refreshes cost/icon of `heroes` entries from `towers` too. The hero sim is data-driven
  (no `"Quincy"` name tests in game.rs; `tower_tiers[id].hero` carries levels/xp), so the cloned tiers work as is.
  Test `hero_copies_join_the_hero_list_not_the_shop`.
- Importer (not done): (1) `clone_family` finds the source's towers by `_name == source or startswith(source + "-")`;
  hero level towers are "<id>", "<id> 2" .. "<id> 20" (build_game_data.py ~3984 `sep`), so it needs the `" "` separator
  for heroes and `family_rename_map` the level ids; (2) it raises on any `HeroModel` record (official_mods.py ~4086),
  which every hero tower has; (3) build_game_data exports a copy only via `RRBTD6_EXTRA_TOWERS` as a plain tower
  (`sep = " " if name in HEROES`, the `hero` block of tower_tiers, and `heroes` = HeroDetailsModel entries only for
  HEROES): a copy needs the same hero treatment and a `heroes` entry (HeroDetailsModel guid for the copy, unknown);
  (4) the level UpgradeModels (xpCost) are named per level and would need renaming too. None of this can be verified
  without a 58.0 game_model + the HKF package, so HKF stays "Skipped". Frontend hero screen (`ui/runtime/hero_shop.json`)
  doesn't list copies either: they are only choosable with F4 / the profile hero, no portrait.

## 2026-12-03 [mods] run: real import 2026-12-03 (4 skipped of 41), HGV `name`, frame-exact timing plan

Real import against `rrbtd6_58/local_extracted` (`python tools/assets/official_mods.py import C:/Users/Admin/Desktop/rrbtd6_58/local_extracted
--mods tools/_scratch/mods_real --source research/realmods`, then `import_report.py`; `mod_refusals.py` says 41 importable, the real import
is stricter): **37 imported, 4 skipped**:
- HGV: "name on RoundSetModel ...: writes the property 'name'" (fixed below), then "round set mod_rs_...: a round group timing
  (15078.0 to 15888.0 frames) RustTD6's seconds can't give" (open).
- TLE: group 144.0 to 714.0000610351562 frames (open, same cause).
- HKF: family of the hero Quincy (importer steps in "hero copies" above).
- VXM: ApplyModModel (needs the mod-visible knowledge model).

Fixed: HGV's op 102 is `Set name = "troll rounds"` on the clone's RoundSetModel root. `apply` (official_mods.py, before the Remove branch)
now skips a `name` Set whose node is a clone root: the label changes nothing the sim reads, and the clone stays selectable under its
rootId (`mod_rs_<hex>`; the challenge editor's "Rounds:" button lists that id, not "troll rounds"). A plain write of `_name` is not
possible: `name` / `_name` are in IDENTITY (every identity write is refused). Test `RoundTests.test_clone_name_set`.

Frame-exact timing (open): `_seconds_for(scale, frames)` needs an f32 t with f32(f32(scale*t)*60) == frames. Mods set frames directly,
and 60*ulp(t) can skip a frame value (15888.0: t=264.79999 gives 15887.999, the next f32 gives 15888.0011; measured ~4% of integer
frames below 1200 have no t, none found in 9600+ except cases like this one). The sim reads a group as
`((scale*start)*FPS, (scale*(duration+start))*FPS)` (`span_of`, game.rs ~8988, VERIFIED-DISASM GetEmissions). Plan: add
`#[serde(default)] start_frames: Option<f32>, end_frames: Option<f32>` to `data::Group` (data.rs ~375; vanilla JSON unchanged), make
`span_of` take the group and use the override when present (also `latest`, the reverse-mode max), give `freeplay_round`'s Group literal
(game.rs ~8905) `None`s; the importer's `round_group` falls back to `{bloon, count, start: nearest seconds, duration, start_frames,
end_frames}` only when `_seconds_for` fails (`diff` then replaces the whole group, since the key sets differ, so the strict-path Set rule
isn't hit). A later mod `set` on such a group's start/duration would be ignored for the overridden side: note it in mod_content.rs docs.
Not done because renderer/src/game.rs had another run's uncommitted edits (committing it would take their work); do it when game.rs is clean.

## 2026-12-03 [mods] run: frame-exact round group timing DONE

Implemented the plan above. `data::Group` has `start_frames` / `end_frames` (`Option<f32>`, serde default, vanilla JSON unchanged); the sim's
`span_of` (game.rs ~9002) takes the group and uses them when present (also for `latest`); `freeplay_round`'s Group literal gives `None`s. Importer:
`round_group` falls back to `{start/duration nearest seconds, start_frames, end_frames}` when `_seconds_for` fails; `round_set_records` reads the
frames back so a clone of such a set round-trips. Tests: `RoundTests.test_frames_no_seconds_give`, `round_group_frames_are_optional` (Rust).
Real import against `rrbtd6_58/local_extracted`: 39 imported, 2 skipped (HKF, VXM); HGV and TLE now carry `start_frames`. `compare.sh modes`
12/12 (no change). A later mod `set` of start/duration on such a group is ignored for the overridden side.

## 2026-12-03 [mods] run: HKF importer DONE (hero Quincy family imports)

The four steps of "hero copies" are in. (1) `clone_family` takes the level towers with the `" "` separator when `is_hero_source`
(a HeroDetailsModel names the source), so "Quincy", "Quincy 2" .. "Quincy 20" are copied and renamed `<rootId>_...` (upgrades
`<rootId>_Quincy Rapid Shot` etc. through the same rename map; "Heroic"-style names sharing the baseId stay out). (2) The
`HeroModel` refusal is gone: the HeroModel is copied like any behavior (own record, guid masked). (3) build_game_data has
`RRBTD6_EXTRA_HEROES` (set by `Importer.compile` for the family copies whose source is a hero; a subset of
`RRBTD6_EXTRA_TOWERS`): `HERO_IDS = HEROES + EXTRA_HEROES` drives the `" "` separator, the `hero` block (levels with the renamed
UpgradeModel names and xpCost), `hero_unlock`, and a `heroes` entry per copy. The HeroDetailsModel guid isn't needed: the entry is
made from the TowerModel (`shop_entry`). (4) The per-level UpgradeModel rename is the shared `family_rename_map`.
`family_edits` drops the copy's `heroes` entry before the diff (Edit::Tower rebuilds it from the source's in the Rust loader).
Tests: `FamilyGuidTests.test_hero_family_copies_levels_upgrades_and_hero_model`, `test_family_edits_leave_a_hero_copys_entry_to_the_tower_edit`.
Real import of ZFVDHKF against `rrbtd6_58/local_extracted`: 113 edits (1 `tower` + 112 `set`: names, upgrade names on the level
tiers, the mod's own display `extras` on levels 10 / 20, 4 `towers/` fields); all 41: 40 imported, 1 skipped (VXM).
Rust: `imported_official_mods_compile_and_their_towers_play` + `..._fire_at_bloons` (RRBTD6_REAL_MODS=<abs dir>) pass with it:
the copy is in `heroes`, places and fires. Still open: no portrait / hero-select card for the copy (F4 / profile hero only), the
mod's art (portrait, displays) isn't shipped, the family displayName isn't used.

## 2026-12-17 import accuracy audit: writes RustTD6 never reads

The import diffs build_game_data.py's output, so a mod write to a field build_game_data.py never reads
left no diff and the mod still imported "exact". `tools/assets/mod_read_audit.py <local_extracted>
<package>...` runs each package's import with build_game_data.py in-process and every written node's
fields tracked (a TrackDict over the written objects; "read" is an upper bound on use, "never read"
proves dropped). Over the 41 real mods against the 58.2 data (40 imported before):

- **Gameplay fields never read anywhere** (name absent from build_game_data.py): AbilityModel
  additionalCharges (also offered by our editor's ability tab), TowerModel ignoreStun, MonkeyBoostModel
  rateScale, DartTimeModel bloonSpeed / towerAttackSpeed, ThriveModel cashScale, FreezeModel
  percentChanceToFreeze / enablePercentChanceToFreeze, and Knowledge mod models (UpgradeCostModModel,
  StartingShieldModModel, EmissionArcCountModModel, SimTowerDiscountModModel,
  ProjectileRangePercentageModModel, SlowModifierModModel: baked at extraction by apply_mk.py).
  **Fixed:** `UNREAD_FIELDS` / `unread_writes` in official_mods.py refuse such a mod with the fields
  named, and the editor catalog marks those fields ("x"). Newly refused: GBM, HGE, UEV, HGD
  (ignoreStun), SKD (FreezeModel), XGT, AMT. Real set now **33 of 41** import.
- **Read for some nodes, not these** (open, each needs a check of what the game does with it):
  TowerModel cost / radius / ignoreBlockers on upgraded tiers (14 / 9 / 5 mods; the game may also
  only use the base tier's cost; radius = footprint after an upgrade is a real candidate);
  FilterInvisibleModel isActive and BurstWeaponBehaviorModel interval on nodes a rule added (`_MOD_`
  guids); WeaponModel rate on some Hypersonic Towers weapons (VPU); RectangleFootprintModel widths
  (SVM); GenerateArmourActionModel (VUY); ArcEmissionModel on an emission a later op replaced (AXG,
  likely harmless).
- **Visual only** (not refused): ProjectileModel display / scale, TowerModel display / displayScale,
  DamageOverTimeModel displayPath: 16 mods' look changes don't show.
- Round content (BloonGroupModel / RoundModel / RoundSetModel) shows as unread because the importer
  compiles round sets itself (round_set_content), not through build_game_data.py: not a finding.
- Lists rewritten in values.json are not traced.

**Believed exact** (every write read, no visual-only drops): ACR (chipper over 000 scrapper), APG
(swag's fighter plane), BAL (A LOT more money), CBT (Weak Targeting), GBU (boss moab skins), GSC
(Bigger Beacons), GTO (Dart monkey is duck), GXE (Comically difficult red bloon); APG, BAL and GXE
rewrite lists (untraced). Recording specs: `tools/mod/scenarios/btd6mod_*.json` (field `btd6_mods`:
the share codes to have on in the game's Mod Manager, nothing else on). SimRecorder and the compare
harness don't act on `btd6_mods` yet: enable the mod by hand, and the harness needs a header field
and to apply `mods/btd6-<id>` before comparing.

Modded recordings (2026-12-17, btd6mod_{gsc_village_dart,cbt_dart_strong,gxe_red_dart,bal_farm_alch}): all 4 MATCH.
- GXE: RuntimeModService.GameLoad applies a run's packages in two PackageApply.Run phases, BeforeGameMods
  @0x180606eb0 (phase 0) and AfterGameMods @0x180606c70 (phase 1); ModApplyPhases.PhaseOf @0x1805ed640/@0x1805ed560
  puts only changes whose entity kind FeedsGameMods (ModifierResolver .cctor @0x1806591b0: Knowledge only) or
  that change knowledge links, rooted at the GameModel, in phase 0. Bloon edits land after Hard's
  GlobalSpeedModModel: official_mods.py post_mode_values writes a bloon's package-Set speed / maxHealth as
  `postMode`, game.rs restores them after the mode (RRBTD6_NO_POSTMODE). Mul / Inc on top: HYPOTHESIS, untested.
- BAL: RandomEmission.Emit @0x180c4a7a0 draws the speed multiplier only when the projectile has a TravelStrait
  (GetBehavior<TravelStrait>, subclasses too); the mod's 200 ArriveAtTarget bananas take 5 draws each, not 6
  (RRBTD6_NO_RANDSPEEDGATE). No vanilla Random+useSpeed emission lacks a TravelStrait.
- Next recordings (2026-12-17): 20 scenarios `tools/mod/scenarios/btd6mod_*` for the other imported mods with a
  sim effect (TLE ASB VUY VRS GSP AXG APG BGY VUA BOH BWL VPU SBP GBT XMC BGD SVM TLF GYY HGV; family copies
  placed by `<rootId>_<base>`). Display-only imports not recorded: ACR BLM CRY GBU GTO HKF HTY VAF VVU. No
  imported mod uses Inc / Mul on a bloon's speed or health, so the postMode Mul / Inc case stays untested.
- Results of the 20 (2026-12-17). MATCH: TLE (its scenario now stops at frame 1420, before the first new
  DynamiteBloon; its first-sight popup paused the game, "stuck" at 1427), ASB APG AXG BGD BGY BWL GBT GYY HGV SBP
  SVM TLF VRS VUA XMC, and the 4 earlier. Fixes: ATTACK_MODEL had the wrong namespace (it's
  ...Towers.Behaviors.Attack.AttackModel), so every range.fromTower Logic rule was skipped (ASB BGD BGY SBP SVM
  VRS VUA XMC); data_key now hashes build_game_data.py too (a changed export didn't re-import).
  Open:
  - BOH: a RotateToTargetModel the mod adds beside the Dartling's RotateToPointer turns the tower in each throw
    to the pointer Target (0, 0), from 10 above (rt 2: 71.99); exported as `ptr_throw_turn` (only when set),
    game.rs P-PTRTHROWTURN (VERIFIED-DECOMP RotateToTarget.Process @0x18110d630, ApplyRotation @0x18110ce60;
    no vanilla attack has both models: 170 RotateToPointer attacks, none with a RotateToTarget). Still DIFF (bloon frames 1736 -> 980): the rt-4 shot now leaves the
    right facing but 0.6 off the game's (-98.07, -30.15), the spread or its draw; not traced.
  - GSP: MATCH since P-ROUNDBOSS (game.rs spawn_emitted_held): the mod's round 40 BloonariusElite1 goes
    out at spawnDist + 40 (Spawner.Process @0x1812b3e60 passes 40f, 0x1843f016c, for an isBoss (+0x91) round
    bloon; Emit @0x1812b2220 adds it) and sits off track, unhittable, for its SpawnDeathAnim entrance
    (OnSpawn @0x181362f30; OT to rt 330, first move 332) as a boss event's boss. Only with no boss event.
  - VUY (r103): bloons identical; cash now 0.0005 off (was 3440). ChangeCeramicsAndChildren's additionalCash
    is cash x 86 (the comment's VERIFIED formula), not 86: the mod's 0.5-cash Super Ceramics pay 43
    (RRBTD6_NO_SUPERCASHSCALE). Vanilla Ceramics all have cash 1, and vanilla Bomb Blitz wipes match
    (bomb/bomb_205, bad/bomb_005_bad). The 0.0005 left: DistributeCash.PostDegrade (58.2 @0x181328e30)
    computes (income x degrade cash) x model cash + additionalCash, then x the cash modifier, in f32; the
    clone's pay_hit sums layer cash first, then x income. Not changed.
  - VPU: sim identical (bloons, cash); only sentry creation order in one frame differs. Recording rt 46: the
    game makes the single sentry at (-68.65, -62.09) (id 2934) before the pair at (-116.43, -50.78) (2959,
    2984); the clone (spawn_sub) makes the pair first. Counts agree up to there. Likely the order the
    sentry-placing projectiles expire in; not traced further.
