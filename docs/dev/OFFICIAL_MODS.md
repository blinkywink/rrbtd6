# BTD6 Mod Editor mods in RustTD6

BTD6 58.0 (1 Dec 2026) added "Mod System v1": the **Creator Hub** (Play Social > Creator Hub, a
one-time 2,500 Monkey Money unlock) with a mod editor for towers, heroes, Powers, Monkey Knowledge,
bloons and round sets, an Icon Studio, and a **Mod Manager** (opened from the Maps menu) that
switches mods on and off. Mods are shared through the Content Browser's Mods tab or a share code
(both are Ninja Kiwi online services). Gameplay mods give no rewards and never run in Races, Boss
Events or Contested Territory; cosmetic-only mods keep rewards. Mods can be put into custom
Challenges / Odysseys (including co-op).

RustTD6 targets 58.0 only. This file records what the game's files say about the format, how
RustTD6 imports such mods, and what is still open. Sources: the 58.0 GameAssembly.dll /
global-metadata.dat (type dump, enum constants, string literals, Ghidra decompiles of the named
methods) and the public 58.0 update coverage.

## The format (from the 58.0 binaries)

Code lives in `Assets.Scripts.Unity.GameEditor.Modding` (+ `.Modifiers`, `.Modifiers.Filters`),
`...GameEditor.CreatorHub`, `...GameEditor.Services` and `Assets.Scripts.Models.Profile`.

**Package** (`ModPackageModel`, Newtonsoft JSON; `ModdingJson.NewSettings`: NullValueHandling and
DefaultValueHandling Ignore, a `PackageJsonPruner` contract resolver, C# member names; the three
top-level members carry JsonProperty names; enums are written by name through
`TolerantEnumConverter`, unknown names read as Unknown):

```
{ "manifest":  { id, name, version, gameVersion, description, contentTypes[], capabilities[],
                 tags[], openSource, usableInChallenges?, icon: ModIconModel },
  "patches":   [ PatchBundle { rootType, rootId, sourceId,
                   targets: [ PatchSet { type, selector: TargetSelector, operations: [ PatchOperation ] } ] } ],
  "modifiers": [ ModifierBundle { rootType, rootId, name, description, enabled,
                   rules: [ ModifierRule { patch: PatchSet, target: ModifierTarget, authoredOnGuid,
                            replaces[], cascade, combineMode, enabled, clampMin?, clampMax?, label, priority } ] } ] }
TargetSelector { guid, key, equals, isSingleton, whereIndex?, dupIndex?, member }
PatchOperation { op, id, path, value, valueType, segments: [SelectorStep], parentAddOpId }
SelectorStep   { member, guid, whereKey, whereEquals, whereIndex?, dupCount?, dupIndex? }
ModifierTarget { entityType, filterMode ("any"...), filters{}, exclude{} }
SeedReference  { seed, version, values{} }   (JSON members; SeedReference.TryRead) ids: homing, slow, freeze, cash, knockback, pushBack,
               extraDamage.{moab,ceramic,fortified,camo,lead}, bounce, wind, pierceRegen, reHit,
               acidPool, cleanse, dot, cashOnPop, emission.{single,aimed,arc,randomArc,parallel,random},
               burst, crit, spread, rotateToTarget, look.part, look.attackPart, knowledge.link,
               weapon.dart, attack.dart  (added nodes are named "MOD_...")
```

Enums: PatchOpKind Unknown=-1, Set, Add, Remove, Inc, Mul, Transform, Retype, Logic.
CascadeReach Unknown=-1, DirectCrosspaths, AllDescendants. CombineMode Unknown=-1, Accumulate,
Override. CascadeOp Set, Add, Multiply. ModifierPhase All, Structural, Values, Logic.
ModApplyPhase BeforeGameMods, AfterGameMods. ContentPermission OpenUse, AllowCopying.

**Node identity.** 58.0 gives every shipped model node a `ModelGuid` (two uint64; text is 32
lower-case hex digits, `ModelGuid.ToString` / `TryParse`). The table ships as the TextAsset
`sim_guids` beside `sim_model` in `game_model_assets_all_*.bundle` (setup already writes it to
`local_extracted/game_model/sim_guids.bytes`). Layout (`ShippedGuids` constants): 16-byte hash of the
model file, int32 count, count x 16-byte guids, count x int32 links, then the outside guids. Node k is
the k-th `Model` record of the model file in record order: in 58.0, 229,957 guids = 229,957 Model
records, node 0 = GameModel, node 1 = TowerModel DartMonkey (checked on the 58.0 decode). Guids a
mod creates start `mod_`.

**Applying** (`RuntimeModService.ApplyPackages` -> `ApplyContent` (patches) -> `ApplyModifiers`).
`PackageApplier`: a PatchSet's selector finds its anchor node (guid first, then identity / index
fallbacks, reported as "fallback matching"); an op's `path` is dotted member names / list indices
from the anchor (`TryNavigateToLeaf`, `DottedStep`, member renames through `MappingRegistry`), the last
part the leaf field. Set writes the value; Inc / Mul compute `old + v` / `old * v` in double;
`ConvertValue` converts to the field's type (`Convert.ChangeType`, invariant culture; enum names
parsed); `SanitizeFloat` turns NaN / infinity into 0; `ModPolicy.IsFieldBlocked` refuses some fields;
after a write `DerivedFields.Refresh` reassigns the value through a public property whose name
equals the field's ignoring case (setter side effects), recomputes ArcEmission-style slice fields,
and keeps `RadiusSquared = radius * radius`. Modifier rules fold per field
(`ModifierApplier.FoldValues`: the last Set wins, else `base * product(Mul) + sum(Add)` in float),
resolve their target entities by filters (towers by set / tiers / crosspaths, bloons by tags) and
cascade to upgrades, with priorities, protected fields and conflict resolution between mods.

**Storage** (NK `StorageManager`: folder = storage name, file = key, under BTD6's persistent data
folder, on Windows `%USERPROFILE%\AppData\LocalLow\Ninja Kiwi\BloonsTD6`):
- the player's own mods (drafts): `PlayerCreations_<player id>/<creation id>`
  (`CreatorUtils.AccountStorage`), each a `ModPackageCreatorModel { sharedId, creationId,
  lastEditedUtc, origin, modPackage, publishedContentHash }`, written through
  `CreatorUtils.Encode` (DGDATA, below);
- mods added from the Content Browser: `Mods/ContentData/<id>` (`PlayerContentManager.ModDataStorage`),
  `ModContentModel { modPackage }`;
- which mods are installed / enabled / in which order: `ModManagerData { mods: [ModEntry { id, enabled,
  ownership, localCreationId, contentId, contentVersionId, seenVersionId, installedDate,
  excludedAssets }], likedIds, modsOff, stickers, lastPermissionChoice }`, the profile's
  `modManagerData` (`ProfileModel`; seen in the user's real 58.0 profile, still empty there).
  PlayerCreations_ also holds the player's challenges (`c_<id>`) and odysseys (`o_<id>`): no
  manifest, ignored by the import.

The profile (Steam: `<Steam>/userdata/<account>/960090/local/link/PRODUCTION/current/Profile.Save`;
`BTD6_PROFILE` overrides) is NK's LiNK file storage: int32 2, int32 n, n header bytes, then uint64
2, a 24-byte salt and AES-128-CBC (PBKDF2-SHA1 of the password "11" over the salt, 10 rounds, 32
bytes: IV = bytes 0-15, key = 16-31) of zlib-compressed ProfileModel JSON, PKCS#7 padded (the cloud
codec's body, behind a local header; the import decrypts it in pure Python, checked against
Windows CNG on the real profile).

DGDATA (`CreatorUtils.Encode` / `Decode`): `"DGDATA" + crc8hex(utf8 text)` (14 bytes), then byte i of
the UTF-8 text + 21 + (i % 6). The CRC (`TheRealStephenCypher.GetHexCrc`) is reflected 0xEDB88320
from 0 without a final xor, with arithmetic (int) inner shifts; checked against BTD6's own DGDATA
files (AnalyticsTracker). There is **no mod file format for sharing**: `.btd6mod` in the binary
is `ModdingDetection` looking for MelonLoader mods. Sharing is the Content Browser / share codes
(NK account sessions; RustTD6 doesn't touch them). A shared mod a player added is downloaded into
Mods/ContentData, so it imports like a draft.

## Design: import, not a second engine

RustTD6's game data (`game.json`) is compiled from the decoded GameModel by
`tools/assets/build_game_data.py`; content mods are `set` edits on that compiled data. The game's
mods patch the GameModel itself. So the importer patches the decoded GameModel exactly as
PackageApplier would, compiles it with the same exporter (the Monkey Knowledge path does the same:
apply_mk / build_mk), and turns the difference into an ordinary RustTD6 mod:

1. `tools/assets/official_mods.py import <local_extracted>` reads every file in the sources
   (PlayerCreations_*, Mods/ContentData; `BTD6_SAVE_DIR` overrides the folder; plus RustTD6's own
   `<install>/mods_btd6_community` and `<install>/mods_btd6_created`, the mods made in RustTD6's
   Mod Editor, docs/dev/MOD_EDITOR.md), plain or DGDATA, unwrapping `modPackage`.
2. `check` lists what it can't reproduce exactly; such a package is left out with its reasons in
   `mods/.btd6_official_import.json`. Supported now: patches doing Set / Inc / Mul on a number or
   true/false field, or Set of a text / enum / asset-reference field (anchor by shipped guid; a dotted path of members / array indices, or
   `segments` walked from the anchor, section "Patches with segments"), patch ops the game applies
   as nothing (Transform, Retype, Logic, unknown kinds, empty paths), **modifier rules of the Values
   pass** on GameModel-rooted bundles (Set / Inc / Mul, any entity kind and filter, written to a
   field of the matched entity or, through `segments`, of a node inside it: weapons, projectiles,
   behaviours; sections below), **removed list elements** (patch Removes and structural Remove
   rules, section "Removing list elements"), **added nodes** (structural Add rules with any of
   58.0's 34 seeds or a recorded type, into a list or a single-node slot such as a weapon's
   emission; patch Adds of a recorded type and their follow-up ops: section "Adding nodes"),
   **retyped nodes** (structural Retype rules: section "Retyping nodes"), **logic rules** (section
   "Logic rules"), **text, enum and asset-reference values** (section "Values that aren't numbers"),
   and **several mods at once** in the Mod Manager's order with the game's conflict skips (section
   "Several BTD6 mods at once").
3. The ops are written into the decoded model in order with the game's conversions (float32 /
   integer half-to-even / bool, NaN and infinity -> 0) and the game's derived-field refresh
   (section "Derived fields"). Fields the decoded data names only by a guess are refused (section
   "Guessed field names"). A removal writes a new collection record (a new `values.json` id: the
   old one may be shared) to the owner's field, and the compile then writes the values as they
   are. The model is restored afterwards (undo log), so one load serves every mod.
   Then the modifier rules run as the game's Values pass does (section below), leaving alone what
   the patches wrote on entities.
4. build_game_data.py compiles base and modded sets; the diff (deepest differing value) becomes
   `{"op":"set","path":...,"value":...}` edits. Shop cost / icon copies are dropped (content
   compilation re-syncs them). A diff touching roots `set` can't address, an empty diff, or more than
   64 KiB is reported instead.
5. Output: `mods/btd6-<package id>/mod.json` (compact JSON: the client reads at most 64 KiB,
   `renderer/src/modding.rs`; author "BTD6 Mod Editor", the package's name, version, description) plus `.btd6_official.json` (source path, sha256, data key). The report
   (`mods/.btd6_official_import.json`) lists each import's changes as `[path, before, after]` of
   the compiled data (up to 200; kept for an unchanged source), which the Mod Editor's summary
   shows. Unchanged sources are
   skipped; a removed source removes its folder; a hand-made folder of the same name is never
   overwritten. When the profile's Mod Manager has 2+ mods switched on, they also import together
   as `mods/btd6-mod-manager` ("BTD6 Mod Manager (n mods)"), applied in its load order with the
   game's conflict skips; switch that one on alone to play them as BTD6 does (each per-mod import is
   exactly that mod on its own; RustTD6's own composition of several imports is not the game's).
   Its stamp hashes the order and the packages' files.
6. The client (`renderer/src/official_mods.rs`) runs the import in the background with the
   launcher's Python at startup and on Reload Mods when 58.0 data (sim_guids.bytes) and a source
   folder exist. The imported mods then list, toggle, travel to co-op rooms and apply like any mod.
   Packages the import left out are listed in the Mods screen too, greyed out ("BTD6 mod - can't
   import yet") with the report's reasons, and can't be switched on.

What an imported mod does is exactly the official package's patch on the base model, as far as
build_game_data.py exports the touched fields (fields RustTD6 doesn't export change nothing, and
the report says so when the whole diff is empty). A removed node of a type build_game_data.py
doesn't read is refused instead (the game would change, RustTD6 wouldn't): `exported_types()`
reads that set from build_game_data.py's source on each run (the `...Model` names it compares
types with; the prefixes / suffixes / parts it matches types by; plus the types it reads through a
field without naming them: `WeaponModel`, `SingleEmissionModel`, the targeting loop's `Target` +
First / Last / Close / Strong), so types the other session adds there are picked up as they land.

## Modifier rules (from the 58.0 decompiles)

Ghidra on a scratch copy of the project (the shared one may be locked); the annotation of metadata
slots (`tidy.py`-style: string literals, types, methods) names everything below. Generic methods
(`EntityKind<T>`, `NamedEntityFilter.Filter<T>`, `FilterParseUtil.*<T>`, `StableSortBy`) have no
row in the method map: their code addresses come from `Il2CppMetadataRegistration.genericMethodTable`
(methodSpec -> pointer index, located 6 qwords before `fieldOffsetsCount`) into
`Il2CppCodeRegistration.genericMethodPointers`.

**Order of everything.** `RuntimeModService.ApplyPackages` -> `PackageApply.Run` -> `RunPhase`
(`WorkFor`: the chosen mods in Mod Manager load order, `ModRegistry.EnabledInLoadOrder`) ->
`ApplyWork` applies each package in turn (`ApplyContent`), each on the model the previous ones left.
Per package `PackageApplier.ApplyInOrder`: (1) if any rule is structural, the Structural pass;
(2) the patch bundles; (3) if the package has modifier bundles, the **Values** pass, given
`ProtectedFields.Build(patches)` when the package has patches; (4) if any rule is Logic, the Logic
pass. A pass is `RuntimeModService.ApplyModifiers`: bundles grouped by root key (`rootType`, default
`GameModel`; TowerFamilyModel / RoundSetModel append `/rootId`), each group on its root
(`PatchResolveUtil.ResolveRoot`) through `ModifierApplier.ApplyAll` -> for each pass of the phase
(`PassesOf`: Structural expands to Add, Retype, Remove) -> for each bundle `ApplySteps` (a disabled
bundle only reports its rules turned off) -> `PassSteps`: the rules in `InApplyOrder` (a stable sort
by `priority`, ascending; Retype rules then re-sorted among their own slots by author precedence),
disabled rules skipped, rules of the pass's phase (`InPhase`: Values = not Add/Remove/Retype/Logic)
collected (`CollectRule`), then `FinishPass` -> `ApplyBuckets`. So a bundle's rules fold together;
the next bundle sees the result.

When two or more BTD6 mods are enabled, `BuildConflictResolution` (`ModifierConflictResolver`)
computes rule skips (`RuleKey` "package:bundle:rule") and `FilterModifierBundles` turns those rules
off; with one package there are no skips (section "Several BTD6 mods at once").

**Rule defaults** (constructors; Newtonsoft ignores nulls when reading): a rule has a PatchSet and a
`ModifierTarget` (entityType null = Tower, filterMode null = all predicates, no filters = every
entity), enabled = true, priority 0, no clamps. A bundle: rootType "GameModel", enabled = true.
Only the rule's **first operation** counts (`PrimaryOp`); a rule without one, or with an empty
path, is skipped.

**Entities** (`ModifierResolver` .cctor: `Kinds` = Tower, Bloon, Upgrade, Power, Knowledge;
`ResolveKind` by name OrdinalIgnoreCase; `EntityRoots.From(GameModel)`): towers, bloons, upgrades,
powers + powersPro (joined, repeats dropped), allKnowledge; typed to TowerModel / BloonModel /
UpgradeModel / PowerModel / KnowledgeModel. `MatchEntities`: `kind.Filter(all, filters, filterMode
== "any" ignoring case, guids)`, minus `kind.Filter(matched, exclude, all)` when exclude has keys.
A filter is a list of predicates (`FilterParseUtil.EvaluatePredicates`: none -> true; any / all):
- every kind: a key outside its list adds "match nothing" (`MatchNothingIfUnknown`, ordinal keys);
  a known key present but unreadable adds "match nothing" too (`MatchNothingIfUnread`);
  `guid` (one string: the entity's node guid equals it), `guids` (string list: contains);
- `ids` (string list, `StringComparer.Ordinal`): Tower `baseId`; Bloon `IdOf` = baseId, or the
  name when baseId is empty; Upgrade / Power / Knowledge the model name;
- Tower (`TowerFilterEvaluator`, keys ids, sets, guid, guids, minTier, maxTier, minTiers,
  exactTierAtPath, tierAtPathAtLeast, crosspathTiers, includeParagon, tiersIn):
  `includeParagon` only when present (bool, or text parsed by bool.TryParse; null / unparsable ->
  nothing); false adds "not isParagon"; `sets`: names OR'd through `TowerSetHelpers.FromString`
  (Primary 1, Military 2, Magic 4, Support 8, Hero 16, Paragon 32, Items 64, ordinal; none -> nothing)
  and `towerSet & mask != 0`; `minTier` / `maxTier` (ints): max of tiers within [min, max] (0 = open,
  applied when either > 0); `minTiers` (3 ints): every path >=; `crosspathTiers` (3 ints): 0 = any,
  else equal; `exactTierAtPath` / `tierAtPathAtLeast` ([path, tier]); `tiersIn` (list of 3-int
  vectors): tiers equal one. Tier lists shorter than needed match nothing. Lists read through
  `GetIntList` (a non-empty array, every item `Int32.TryParse(NumberStyles.Integer)` of its
  invariant text, else null), `GetStringList` (a non-empty string, or the non-empty texts of an
  array), `GetTierVectors` (arrays of 3+ items; bad ones skipped).
- Bloon (keys ids, guid, guids, groups, tags): `groups` (OrdinalIgnoreCase) Moab / Boss / Camo /
  Fortified / Regrow -> isMoab / isBoss / isCamo / isFortified / isGrow, any; `tags`:
  `BloonModel.HasTag` (ordinal, over the tags array), any.
The editor writes tower rules through `CascadeAuthoring.BuildRule` / `TowerFilters`:
`{"ids": [baseId], "minTiers" | "crosspathTiers": [t0, t1, t2]}` (AllDescendants / DirectCrosspaths),
`authoredOnGuid` = the tower node the rule was made on, clamps from the editor.

**Targets** (`Resolve` -> `TryResolveTarget` -> `TryResolveOpTarget`): the op's `path` is one member
name of the entity (`MapMemberName`, then `GetField(Instance | Public | NonPublic)`), or `segments`
navigate from it first (`TryNavigateBySegments`, with an `InheritedGuidIndex` when a step has a
guid). Blocked: `ModPolicy.IsFieldBlocked` (modelGuid, _guid, inheritedFromGuid,
_inheritedFromGuid, _nodeNumber, ignoring case) and the rule-only name, baseId (ordinal) -> a fault,
nothing written there. `FieldValueClassifier`: Numeric (float, int, double, long, short, byte),
Bool, Enum, AssetReference, String, Unsupported (fault). A numeric base is `Convert.ToSingle(value)`
read when the rule is collected (so the whole bundle folds from the pre-bundle values).

**Buckets and folding.** `AddToBuckets`: one `FieldBucket` per (entity type text, node, field); each
rule adds one `FieldOp` (kind, `TryToFloat(value)` = a number as float32 else 0, raw value, rule,
author rank) once. Author rank = `CascadeLineageRegistry.PrecedenceOfAuthor(entityType,
authoredOnGuid)`: long.MinValue without an author or lineage; lineages exist for Tower
(`UpgradeTree.PrecedenceOf`: v_i = 3 * tier_i - i + 2, sorted largest first, ((v0 * 300) + v1) *
300 + v2; 0 for a non-TowerModel author) and Bloon (1 if the author has a variantPrefix, else 0);
the author is the entity of any kind with that guid. `FieldBucket.Ordered` = stable sort by rank
(ascending; `Int64.CompareTo`, ties by insertion). `ResolveNodeValue`: each run of equal rank folds
the previous result with `FoldValues` (float32: the last Set wins; else value * each Mul, then + each
Inc; Transform / Unknown add nothing), then `ModifierPolicy.ClampToPolicy(field, v, clampMin,
clampMax of the last ordered op's rule)`: NaN / infinity -> 0, rule min, rule max, then the policy
table (`ModifierPolicy` .cctor, by declaring type and field): TowerModel cost >= 0, tier in [0, 20],
range >= 1; UpgradeModel cost >= 0; DamageModel damage >= 0; AttackModel range >= 1; WeaponModel
rate >= 0.01; ProjectileModel pierce >= 0; AgeModel lifespan >= 0; BloonModel maxHealth >= 1,
speed >= 0.1, radius >= 0.1, leakDamage >= 0, danger >= 0. `ApplyBuckets` (order: `OrderBuckets` by
entity type and lineage rank; it only matters for fields that feed each other) skips
`ProtectedFields.Covers(node, field)` (a patch Set / Inc / Mul whose patch set anchors on an
entity), writes numerics through `NumericFieldWriter.Coerce` (float as is, double widened, integers
`Math.Round` half to even then clamped to the type) and `DerivedFields.Assign` (SetValue, property
reassignment, emission refresh, RadiusSquared), and other kinds' last raw value through
`CascadeValueWriter.WriteSet`.

**What the import does with it** (`official_mods.py`, `RuleEngine`): exactly the above for the
Values pass, on GameModel-rooted bundles, for rules whose primary op is Set / Inc / Mul (or another
fold-neutral kind) writing a number, true/false, text, enum or asset-reference field of the matched entity or of the node its
`segments` reach, after the package's patches. Remove rules of the Structural pass are ported too
(section "Removing list elements"), Add rules (section "Adding nodes") and Retype rules (section
"Retyping nodes"). Refused (with the reason in the report): what "Adding nodes" lists,
bundles rooted elsewhere, guids a mod made (`mod_...`), fields whose property setter isn't ported (below), fields of other kinds
(FieldValueClassifier's Unsupported), fields the decoded data only guessed the name of, segment steps that select a list element by
identity / position (only reached when a step has no matching guid and kept those selectors), and a
field one bundle reaches through two spellings of an entity type. A package's own import has no
conflict skips (what the game does with one package: `RunPhase` only passes skips on when 2+
packages run); the combined Mod Manager import applies them (section "Several BTD6 mods at once").

## Segments: writing inside an entity (from the 58.0 decompiles)

`ModifierResolver.Resolve` builds a guid index when any step of the op's `segments` has a guid
(`NeedsGuidIndex`): `InheritedGuidIndex.For(root, scope.Nodes)` (cached per root). Then per matched
entity `TryResolveTarget` -> `TryResolveOpTarget` -> `PatchResolveUtil.TryNavigateBySegments(entity,
op, exact = false, index, scope)` -> `TryWalk`; the node it ends on gets the op's `path` field
(`MapMemberName`, then the same field checks as on an entity). A failed walk is a miss: that entity
is skipped (`JudgeMisses` only reports). Per step (`SelectorStep { member, guid, whereKey,
whereEquals, whereIndex?, dupCount?, dupIndex? }`; the editor's `CascadeAuthoring.SlimSegments`
clears everything but member and guid on steps that have a guid):
- an empty member, or nothing left to walk: miss. On a list, a numeric member is a legacy index
  (`Int32.TryParse`; outside the list: miss).
- the member's value (`GetMemberValue`: a property first, else a field; the import refuses steps
  that name a property). Null: `NamesCurrent` (whereKey / whereEquals naming the current node keeps
  it; the import refuses that form), else miss.
- a list: `TryMatchElement`: `GuidCandidates` = the elements whose node guid equals the step's guid;
  none, and an index: the elements that `SharesRoot` with it; more than one of those: `NearestLines`
  keeps the ones with the smallest `MeetDepth(stepGuid, elementGuid)` >= 0 (steps up from the step's
  guid to the first guid on the element's line; meeting at a guid with no parent is -1), all of
  them when none qualifies. One candidate: taken; several: `PickDuplicate` (whereIndex when it is a
  candidate, else the dupIndex-th candidate, else -1: a miss). No candidate: identity
  (`TryMatchByIdentity`) or position (`TryMatchByPosition`) when the step kept them (the import
  refuses those), else miss.
- a single node: `IsRecordedNode`: no guid on the step, or the node has none, or it is the step's
  guid, or `SharesRoot`: walk on; else miss.

**The guid index** (`InheritedGuidIndex.Build`): every Model reachable from the entities of every
kind (`AllEntities`; `Collect` through each Model's fields that can hold models, lists and
enumerables of them: `ModelFields` / `CanHoldModels`) is `Hold(GuidOf(node), LinkOf(node))` (first
wins). `LinkOf` is the node's entry in the guid file's link table (`ShippedGuids.LinkAt`: k > 0 is
node k's guid, node numbers counting from 1 in record order; k < 0 the outside guid ~k; 0 none). In
58.0 a link names the node this one was copied from: DartMonkey-200's projectile links to
DartMonkey-100's, which links to DartMonkey's (199,492 of 229,957 nodes have one; no outside
guids). `RootOf(g)` follows the parents while the index knows the guid (cached); `SharesRoot(a, b)`
= both non-empty and equal, or equal roots. So "Dart Monkey projectile pierce +1 on all upgrades"
(authored on DartMonkey: `ids [DartMonkey]`, `minTiers [0,0,0]`, steps behaviors / weapons /
projectile with DartMonkey's guids) reaches each upgrade's own copy of the projectile (on the 58.0
decode: all 65 Dart Monkey towers, paragon included); an upgrade that replaced the node
(BombShooter-005's Recursive Cluster projectile has no link to the base one) is a miss, as in the
game. A node reached from several entities gets a rule's op once (`FieldBucket` per node).

## Derived fields (from the 58.0 decompiles)

After each write `DerivedFields.Refresh` (patches) / `Assign` (rules) runs, in this order:
1. `ReassignThroughProperty`: the first public instance property with getter and setter whose name
   differs from the field's but equals it ignoring case is set to its own value, so its setter runs.
   60 such properties exist on 58.0 models; their setters were decompiled one by one. 54 store the
   value and a frames field: `(int)(v * 60f)` (cvttss2si: truncation, NaN / out of range ->
   int.MinValue; WeaponModel.Rate -> rateFrames, AbilityModel.Cooldown, most Lifespans...),
   `(int)(v * 60f + 0.5f)` (TravelStraitModel / LinearTravelModel / tracking lifespans),
   `v * (1/60f)` (speeds, turn rates; BloonModel.Speed's slow-immunity guard always passes on a
   reassignment), `(int)Math.Round((double)(v * 60f))` (AgeModel). AbilityModel.CooldownSpeedScale
   caps at 0.7. ArcEmissionModel's Count / SliceSize end in the slice recompute anyway. Refused:
   PowerModel.Cost (its getter reads the store's SKU prices), PropModel.TargetTypes (rebuilt from
   behaviours), SlowModel.Multiplier (builds a cached SlowMutator). Table: `DERIVED` in
   official_mods.py.
2. An ArcEmissionModel (or subclass) runs `set_count(Count)`: Count 1 -> SliceSize = offsetStart =
   0; else n = Count, minus 1 unless |angle - 360| <= 0.01 (float32), SliceSize = angle / n (NaN ->
   0), offsetStart = angle * 0.5. An AlternatingArcEmissionModel (exact type) the same inline on
   its own fields, offsetStart = -angle * 0.5, no NaN check.
3. Else an EntityModel's `radius` keeps `RadiusSquared = radius * radius`.

A derived field the decoded data doesn't hold (rateFrames and the other frames fields, an
ArcEmissionModel's slice and start: never serialized) is left to what reads the data, which derives
it the same way.

## Guessed field names

The decoded model names each value the model loader stores at a known field offset
(`setter_schemas.json`, `tools/sim_model/name_records.py`). Values stored through reflection get a
guessed name (the next unused field between the neighbouring known stores), which is wrong at least
once: ArcEmissionModel's int Count is decoded as "SliceSize" (build_game_data.py reads it as the
count). `stored_fields` keeps a guessed name only when the reads and the fields between those
neighbours pair off one to one in order with matching types (TravelStraitModel's speed and
lifespan, WeaponModel's rate). A type whose own reads all have no recognised store (an object
reference written with a write barrier: AttackFilterModel's / ProjectileFilterModel's `filters`) is
sure the same way when those reads and its own fields pair off one to one in order, types
matching. Patches, rules, segment steps, list rewrites and derived writes on any other guessed name
are refused / left alone, except a guessed key that a property of another case names (TurnRate,
Lifespan: the loader stored the value through that property, whose setter writes this field; a
TrackTargetModel's `turnRate` window also holds `turnRatePerFrame`). A node a seed builds may fill a
guessed key only when the builder names which value the loader reads there (section "Adding
nodes": RetargetOnContactModel, ArcEmissionModel, DisplayModel).

**Member names vs decoded keys** (`KEY_ALIASES`, `decoded_key`). ArcEmissionModel (field_offsets:
angle 56, offsetStart 60, offset 64, two bools 68 / 69, SliceSize float 72, Count int 76;
`Set_v_ArcEmissionModel_Fields` reads f32 56, f32 64, bool 68, bool 69, then one i32 stored by
reflection): the reflected i32 can only be the int Count, which name_records named "SliceSize". So a
patch or rule on the game member `Count` writes the decoded key "SliceSize" (an int); the real
SliceSize and offsetStart aren't serialized (set_count derives them, and every write's
DerivedFields refresh ends in set_count's recompute, so a write to SliceSize changes nothing).
Real editor packages write both spellings: `Count` (the field, valueType Int32 or Single) and
`count` (the property, section "Patches with segments").

## Patches with segments (from the 58.0 decompiles)

`PackageApplier.ApplySetGeneric` -> `ApplyOp` -> `TryApplyOpWithTracking` -> `TryLocateOp`, by op kind:
- Set / Inc / Mul: `TryLocateField`. With segments (non-empty list, non-empty path):
  `PatchResolveUtil.TryNavigateBySegments(anchor, op, scope)` = `TryWalk(exact = true, guid index =
  null)`, the same walk as rules (section "Segments") without the index: a list element is taken
  only by its own guid (`GuidCandidates`), else by identity / position when the step kept them (the
  import refuses those), and a single node must be the recorded one (no `SharesRoot`). The leaf is
  the op's `path` on the node the walk ends on. `WriteLeaf` (SetLeaf / IncLeaf / MulLeaf) picks the
  member with `FindPropertyForLeaf`: `Type.GetProperty(name, Instance | Public | NonPublic)`
  (case-sensitive), else the `MapMemberName` name, else (a name starting lower case) the name with its
  first letter upper case; a property found and writable takes the write (`old = GetValue`, the op's
  delegate, `ConvertValue` to the property type, `PropertyInfo.SetValue`, `SyncChildDependants`,
  `DerivedFields.Refresh(node, property name)`); a read-only one or none: `GetField(name)` (then the
  mapped name) and the same with the field. The import writes fields, and the one property route
  real packages use: ArcEmissionModel's `count` (`PROPERTY_LEAVES`: get_count is `mov eax,
  [rcx+0x4c]`, set_count stores Count then recomputes the slices) writes Count; `sliceSize` changes
  nothing (set_sliceSize, then the refresh's recompute). Other properties are refused. For a name
  that is also a field spelled with a lower first letter (`rate` with a property `Rate`) the game
  writes through the property; the import writes the field and runs the same setter's derived
  write (DERIVED), which ends the same. No segments: the dotted
  path (`TryNavigateToLeaf`). A Set whose last step has a `whereIndex` and names the op's path
  replaces that list element (`TryLocateElement`; refused). Then `WriteField` as before.
- Transform: located, then "This build applies no transform op" (success, nothing written).
- Retype / Logic: "a rule operation, not a patch operation"; Unknown: "comes from a newer build";
  an empty path: "The op or its path is empty". All fail: nothing changes, so the import passes
  over them.
- Remove (`NamesListElement` + `TryLocateElement`; deferred: section "Removing list elements") and
  Add (`TryLocateAdd`, `AddAt`: section "Adding nodes").

A walk that misses fails the op in the game (nothing written); the import refuses such a package
instead of guessing that its own walk missed for the same reason. `ProtectedFields.AddFieldOf`
locates every Set / Inc / Mul the same way (the walked node and the path), so a package's rules
leave a segment patch's field alone too.

## Removing list elements (from the 58.0 decompiles)

**Patch Removes.** `TryLocateOp` takes a Remove only when `NamesListElement`: the op's last segment
names the op's `path` (ordinal) and selects an element (a guid, a whereEquals or a whereIndex);
otherwise "The trail does not end in an element of the list the op names" and nothing happens (no
segments at all: the same). `PackageApplier.ApplyInOrder` doesn't run them: it returns
`RemovesIn(bundle)` for every patch bundle (iterator `<RemovesIn>d__110`: each Remove op of each
patch set, in order, as a `DeferredRemove { patch set, op, root type, guids }`), and `ApplyWork`
hands every package's list (load order) to `ApplyDeferredRemoves` after the last package: a
Remove runs after every patch, modifier rule and package. `ApplyDeferredRemoves(InListOrder(...))`:
- `InListOrder` (iterator `<InListOrder>d__112`) locates each Remove on the model the packages
  left (`ResolveAnchor` + `TryLocateOp` -> `TryLocateElement` ->
  `PatchResolveUtil.TryNavigateToElement`: `TryWalk` over every segment but the last, exact, no
  guid index; the last step's member as an IList (`GetMemberValue`); `TryMatchElement` with no
  index: the element by its own guid), giving an `OpSite { kind 2, owner, field, list, index }`.
  The Removes are grouped by owner (reference comparer) and field (ordinal), groups in
  first-appearance order, as `PlacedRemove { remove, index, owner, NodeAt(site), taken }` (one
  that doesn't locate gets a group of its own, index -1); each group is yielded
  `OrderByDescending(index)` (stable), one whose index equals the previous one's `AsTaken`.
- A taken one reports "An earlier Remove took this entry". The others run `ApplyDeferredRemove`:
  anchor and site are located again; when that fails, or `PlacedRemove.StillNames` says no
  (another owner; with no node recorded another index; else another node at that index): "An
  earlier Remove took a node on this trail", nothing happens; else `ApplyOp` ->
  `TryApplyOpWithTracking` -> `TryRemoveWhere(owner, field, list, (x, i) => i == index)`
  (`<>c__DisplayClass20_0.<RemoveElement>b__0`).

**TryRemoveWhere** splits the list into kept and removed (the predicate on element and index);
none removed: done. `NodeNeeds.Blocker(owner, field, removed, kept)` can stop it. Its needs
(`.cctor`): (WeaponModel, `emission`, LineProjectileEmissionModel, reader: exactly a
LineEffectModel with `useLineProjectileEmissionShowEffect`), (WeaponModel, `emission`,
RandomArcEmissionModel, exactly a BurstWeaponIncreasingArcBehaviorModel), (ProjectileModel,
`behaviors`, TravelStraitModel, a TrackTargetModel or subclass with `useLifetimeAsDistance`). When
the owner is of the need's type, the field is the need's, a removed node is of the needed type and
no kept one is, and a node of the owner's `behaviors` (not a removed one) passes the reader:
"<label> on this <Owner> reads its <Needed>", nothing written (the op fails / that entity is
skipped). Only the third can meet a list removal (the emission ones guard retypes,
`RetypeBlocker`). Else `TryWriteWithout`: `OfSameKind` (an array: `Array.CreateInstance` of the
element type; a list: a new instance of the list's type) with the kept elements, written by
`TrySetMember` (`FindPropertyForLeaf`: a property named like the field, its mapped name, or the
name with its first letter upper case takes the write when writable and refuses it when not; else
the field: `ConvertValue`, `FieldInfo.SetValue`), then `ModelGraph.SyncChildDependants(owner, old,
new)` drops the removed nodes from the owner's `childDependants` (build_game_data.py reads those
only for an OverclockPermanentModel's BuffIndicatorModel: the import refuses removing a
BuffIndicatorModel); the removed models go into the caller's removed set.

**Structural Remove rules.** `ApplyInOrder` runs the Structural pass first (before the patches)
when the package has a structural rule: `PassesOf` gives the passes Add, Retype, Remove; each runs
every bundle (a disabled bundle runs nothing), each bundle's rules in `InApplyOrder` whose primary
op is of the pass's kind (`<PassSteps>d__14`), through `CollectRule` -> `CascadeStructural`:
`MatchEntities` (the Values pass's filters), and for each entity `PassScope.MayChange` lets (no
scope sets on a plain apply) `RemoveOn`: a rule with `replaces` goes to `TryRemoveCascadedTypes`,
a value that is a seed reference (`{"seed": ...}`) `Seeds.CanMatch` accepts (a builder
with a matcher; `RemovesSeedMatches`) to `TryRemoveSeedMatches` (below), else `TryRemoveCascadedNode(entity, op, removed, guid index, scope)` (the index
when a step names a guid, `NeedsGuidIndex`): `NamesListElement` (else "the trail names no list
element"), `TryResolveOpSlot` (the segments but the last walked from the entity with the index,
as in the Values pass: an upgrade's own copy answers through `SharesRoot`), the last member's
list, `TryMatchElement(list, step, index, strict)`: the element whose guid is the step's or shares
its root (`NearestLines` among several); a guid that no element answers is a miss with no
identity / position fallback; then `TryRemoveWhere`. A miss only skips that entity (`EntityMiss`;
`JudgeMisses` reports). So "camo detection for every Dart Monkey", authored on DartMonkey (`ids
[DartMonkey]`, `minTiers [0,0,0]`, steps with the base tower's guids), removes each upgrade's own
copy of the filter.

**TryRemoveSeedMatches**: `TryResolveSlot` (the op's segments walked from the entity, the guid index
when a step names a guid; no segments: the entity; the op's path the member); a null member: done;
an IList: `TryRemoveWhere` with `<>c__DisplayClass62_0.b__0` -> `Seeds.Matches(seed, x)` (a Model the
seed's matcher accepts, with the seed's values): every matching element goes; anything else: "' is
not a collection" (a miss). So "remove homing from every Dart Monkey dart" takes each projectile
copy's TrackTargetModel (exact type), wherever it sits in the list.

**The import** (`apply_removes`, `apply_structural`, `RuleEngine.remove_rule` / `remove_seed_matches` / `remove_where` /
`blocker` / `locate_element`): exactly the above. Each package's structural Remove rules run
before its patches; every package's patch Removes after the last package. A Remove trail that
doesn't resolve on the data before any Remove ran is refused (as for Set ops); one an earlier
Remove broke does nothing, as in the game. A rewritten list is a new `values.json` record (same
container kind, `len` updated) on the owner's field; `compile` writes the values when one changed.
Refused: removing a node of a type build_game_data.py doesn't read, a BuffIndicatorModel, a list
written through a property, element selection by identity / position, rules with `replaces`.
Checked on the 58.0 decode: DartMonkey's three FilterInvisibleModels (attack filter,
projectile filter behaviour, projectile filters) as patches -> camo on the base tower
(`/tower_tiers/DartMonkey/tiers/000/attacks/0/camo` true, its projectile's filters empty); the
same as rules on all Dart Monkeys -> 38 tiers (the upgrades whose nodes descend from the base
ones); BoomerangMonkey-500's second attack (OrbitAttack) removed; both its attacks plus a repeat of
the second -> no attacks (the repeat takes nothing); a TargetFirstPrioCamoModel removed (the
targeting modes lose First); a MonkeySub projectile's TravelStraitModel beside a distance-homing
TrackTargetModel -> blocked, no change.

## Nodes a rule added (mod guids, from the 58.0 decompiles)

**Naming.** `AddOn` gives the node it adds for entity E the guid of the recipe
`"mod_" + op id + "-" + guid text of E` (`ModGuidScope.CascadeNode`; none without an op id or an
entity guid). Its link is the same recipe for E's lineage parent when the rule reaches that parent
too (`CascadeStructural`: `CascadeLineageRegistry.Get` -> `TowerCascadeLineage.GetParent`: the
UpgradeTree family of E's baseId, the towers whose name contains it; the parent tiers by
`UpgradeTree.GetParentTiers`, each non-zero path one lower, the largest `PrecedenceOf`;
`RulePass.Reaches`). Several towers on one tier tuple (variants) are refused; a bloon recipe
(`BloonCascadeLineage`) is refused. `IdentifyChildren` names the node's children
`recipe + "/" + path` (`EachPart`: the type's child-node fields, own type first then each base,
`Join(path, field)`, list elements `"{field}.{i}"`, a node once), links the same way. A seed that
holds an existing node (`Seeds.MatchIn`) records the recipe for that node (`RecordHeld`;
`ThroughHeld` answers it).

**Naming a node later.** A step's guid text goes through `ModGuidScope.NameOn(text, anchor)` from
`TryWalk`, the anchor being the walk's start node (a rule's matched entity, a patch's target):
`PlainNameOn` swaps the entity part of a cascade recipe (`ModRecipe.TryGetCascadeOp`: "mod_", an op
id before the first '-', a non-empty part up to the next '/' or the end) for the anchor's guid text
(`TextOf`, else `ModelGuid.ToString`). So a rule authored on 500 that names
`mod_<op>-<500's guid>/weapons.0` walks to each upgrade's own copy, in the same Structural pass too:
the guid index (`InheritedGuidIndex`) is filled before the pass's first rule (`PassSteps`: phase
Structural always fills) and takes the pass's new nodes only at `FinishPass` (`TakeChanges`), but
the retargeted name matches the copy exactly. Real packages confirm it: the editor's patches on
510 name `mod_<op>-<510's guid>` nodes that a rule authored on 500 added.

**SlowModel.multiplier** (seen in real packages): `set_Multiplier` writes the field and the runtime
`SlowMutator`'s multiplier (created from the model's fields if there is none): the data holds only
the field, so the write is the field write. Whether the game builds that mutator before mods apply
(later writes to its other fields would then not reach it) isn't read yet.

## Adding nodes (from the 58.0 decompiles)

**Structural Add rules** (`ApplyInOrder` (1), the Add pass first: `CascadeStructural` -> `AddOn`).
A rule with `replaces` runs `ReplaceBlocker` first (refused by the import). Per matched entity
(`MatchEntities`, `PassScope.MayChange`) the added node's guid is `ModGuidScope.CascadeNode(scope,
op.id, entity)` (a mod guid; its link another mod guid, so it never shares a root with a shipped
node). `TryAddCascadedNode`: no value -> "the op carries no value" (a miss); `TryResolveSlot`: no
segments -> the entity and the op's path; else `TryNavigateBySegments` (exact = false, the guid
index when a step names a guid, as in the Values pass) to the slot's owner, the op's path the
member. `TryAddInSlot` (`<>c__DisplayClass56_0`): the member's value as an IList; a member that holds
no IList and whose declared type is a Model type goes to `TryAddSingleNode` (below); a null list is
opened empty (`TryOpenEmptyList`: `Array.CreateInstance` / a new list). Then:
1. `AlreadyAdded(list, cascade guid, ...)`: an element with that guid (this rule's node for this
   entity) -> done.
2. `SeedReference.TryRead(value)`: a JSON object with a `"seed"` member (its text the id;
   `"version"` through `TryReadInt`, else 0; `"values"` when an object; an empty id: no seed);
   `Seeds.MatchIn(seed, list)`: the first Model element the seed's matcher accepts -> held, nothing
   added.
3. For a list of Model elements, `TryPlaceRuleNode` -> `BuildRuleNode`: a seed ->
   `Seeds.TryBuild(seed, name = ModGuidScope's package id)`: `BuilderOf` = `Builders["<id>@<version>"]`
   (missing: "Seed '{0}' is not in this game build", a miss everywhere), the node named `"MOD_" +
   package id + "_" + id` (`"MOD_" + id` without a package id); no seed -> `TryInstantiateRecordedType`
   (below). The node must be an instance of the element type ("seed '{0}' builds a {1}, which does
   not fit a {2} slot"). Then `NodeGuids.SetGuid` / `SetLink` / `IdentifyChildren` (guids only),
   `OpenChildCollections(node)`: every null field of the new node (`GetFields(Instance | Public |
   NonPublic)`) whose type is a Model array or `List<Model>` becomes an empty one (only the added
   node, not the nodes it holds), and the insert (`<TryAddInSlot>b__0` -> `TryListInsert`: the elements
   + the node, `OfSameKind`, `TrySetMember` -> `FieldInfo.SetValue` + `ModelGraph.SyncChildDependants
   (owner, old, new)`: each model of the new list not in the old one -> `owner.AddChildDependant`
   (opens a null list, skips one already there)). A list of values goes to `AddToList` instead
   (refused).

**Seeds** (`Seeds..cctor`, all version 1). Each entry is a `Builder { owner type, member, node type,
build, flag, matcher }`; `Projectile<T>` (ProjectileModel.behaviors), `Weapon<T>` (WeaponModel.behaviors)
and `Emission<T>` (WeaponModel.emission, no matcher) wrap a builder (generic methods: addresses from
the generic method table; `<>c__DisplayClass54_0`1 / 56_0`1.b__0` call `build(name)`, `55_0`1.b__0`
`build(name, current)`), the look / knowledge / dart ones are `<>c.<.cctor>b__129_5..10` lambdas
taking `(name, current, values)`. The owner type and member only steer the editor: the import (like
`TryAddCascadedNode`) puts the node in the slot the rule names, if it fits. `BuildRuleNode` calls
`Seeds.TryBuild(seed, current = null, name)` (checked in the disassembly: `xor edx, edx`), so an
`Emission<T>` builder always gets no current node: `CountOf` / `AngleOf` / `BehaviorsOf` give their
defaults. Matchers: `One<T>` = the node's exact type is T; `OneForTag(tag)` = an exact
DamageModifierForTagModel whose `tag` equals it (ordinal); `OneGiven<T>` (dot, cashOnPop) = an exact
AddBehaviorToBloonModel whose `behaviors` hold a node of exactly type T (`Array.Exists` with
`<>c__58`1.<OneGiven>b__58_0`: `x.GetType() == typeof(T)`); `LinksKnowledge` (knowledge.link) = an
exact ApplyModModel whose `mod` equals the seed's `values.knowledge`; the emission, look and dart seeds
have none. Every constructor runs `Model(name)`: runtimeTypeIndex and isTower from the type's
ModelTypeInfo, `_name` = TypeName + "_" + name unless the name already starts with that (an empty
name stays empty), `childDependants` null; `AddChild(array)` adds each element through
`AddChildDependant` (which opens a null list even for a null node, and skips a node already there).
All ported, arguments read from each builder's disassembly, field stores from each constructor's,
float constants from .rdata (a frames field the decoded data doesn't hold is left out):
- homing: `TrackTargetModel(name, distance 2000, trackNewTargets true, constantlyAquireNewTarget
  false, maxSeekAngle 360, ignoreSeekAngle true, turnRate 360, overrideRotation false,
  useLifetimeAsDistance false, expireOnContactTarget false)`, turnRatePerFrame = turnRate / 60,
  collisionPass 0.
- slow: `SlowModel(name, multiplier 0.5, lifespan 3, "Slow", layers 2, overlayType "", isUnique true,
  dontRefreshDuration false, effectModel null, cascadeMutators true, removeMutatorIfNotMatching
  false, countGlueAchievement false, chance 0, glueLevel 0, matchLayersWithDamage false,
  dontRemoveOnBloonDegrade false, checkFilterBeforeApplying false, applyAfterDamage false)`,
  lifespanFrames (int)(lifespan * 60), collisionPass = applyAfterDamage ? 1 : -1.
- freeze: `GrowBlockModel(name)`; `DamageModel(name, 1, maxDamage -1, distributeToChildren true,
  false, createPopEffect true, immune 5, 5, false, false)`; `FreezeModel(name, speed 0, lifespan 1.5,
  "Ice:Regular:Freeze", layers 2, "Ice", cascadeMutators true, grow, damage, percentChanceToFreeze 1,
  false, false, false, applyAfterDamage true)`: collisionPass 1, lifespanFrames, `_mutator` null,
  `AddChildDependant(damageModel)` (the grow block isn't added).
- knockback: `KnockbackModel(name, moab 0, heavy 2, light 4, lifespan 0.5, "Knockback", null)`,
  collisionPass -1.
- extraDamage.*: `Seeds.ExtraDamage(name, tag, add)` = `DamageModifierForTagModel(name, tag, 1, add,
  false, false, false)`, tags = `CommaSeperatedListToStringArray(tag)`: Moabs 3, Ceramic 3,
  Fortified 2, Camo 2, Lead 2.
- cash (`CashOnHit`): `CashModel(name, minimum 10, maximum 10, bonusMultiplier 0, salvage 0,
  noTransformCash false, distributeSalvage false, forceCreateProjectile false, isDoubleable true,
  distributeBonusIncome false, emittedByCashEarnedMultiplier 1, isPowerCash false)`.
- pushBack: `PushBackModel(name, pushAmount 20, tag "", MOAB 0, BFB 0, DDT 0, ZOMG 0, onlyIfDamaged
  true)`.
- bounce: `RetargetOnContactModel(name, distance 60, minDistance 0, maxBounces 3, targetType "Close",
  delay 0, expireIfNoTargetFound true)`: targetType = `new TargetType("Close", false, false, false)`
  (a struct), delayFrames (int)(delay * 60). The decoded names after maxBounces are guesses; the loader
  (`Set_v_RetargetOnContactModel_Fields`) reads a float stored by reflection (the only float there:
  delay), a string (the TargetType's id) and a bool stored at 96 = 0x50 + 0x10, the TargetType's
  `continueToNextPriority`: so the decoded `delay` is delay, `targetType` the id and the decoded
  `delayFrames` continueToNextPriority (false).
- wind (`BlowBack`): `WindModel(name, distanceMin 20, distanceMax 60, chance 0.5, affectMoab false,
  overlayType "", distanceScaleForTags 1, distanceScaleForTagsTags "", speedMultiplier 1, tagFilter
  null, tagInclusive false, constantSpeed 0)`: distanceScaleForTagsTagsList =
  `CommaSeperatedListToStringArray("")` (empty: every decoded WindModel with "" tags holds `[]`).
- pierceRegen: `RefreshPierceModel(name, interval 1, isBuffedByRate false)`; reHit (`HitBloonsAgain`):
  `ClearHitBloonsModel(name, interval 0.5)`; acidPool: `AcidPoolModel(name, lifespan 3,
  lifespanIfMisses 3, radiusIfMisses 7, pierce 5)`; cleanse: `RemoveBloonModifiersModel(name, regen
  true, camo true, lead false, fortified false, onlyIfDamaged true, Array.Empty, Array.Empty)`,
  collisionPass -1.
- dot (`DamageOverTime`): `DamageOverTimeModel(name, damage 1, interval 1, immune 0, 0,
  displayPath DotDisplay(), displayLifetime 4, triggerImmediate false, ObjectId.Invalid,
  rotateEffectWithBloon false, initialDelay 0, damageOnDestroy false, overrideDistributionBlocker
  false, distributeToChildren true, damageModifierModels null, isFireBased true)`, then
  `GivenToBloon(name, "Dot:Burn", 4, "Fire", dot)` = `AddBehaviorToBloonModel(name, mutationId,
  lifespan, layers 1, filter null, filters null, new BloonBehaviorModel[] { dot }, overlayType,
  isUnique true, lastAppliesFirst false, collideThisFrame true, cascadeMutators true, glueLevel 0,
  applyOnlyIfDamaged true, stackCount 0, parentDamageModel null, dontCopy false, chance 0,
  dontRemoveOnBloonDegrade false)`: mutators (a new Dictionary, not serialized), lifespanFrames,
  `AddChild(behaviors)`, `AddChildDependant(null)`, collisionPass = collideThisFrame ? -1 : 1.
- cashOnPop: `GiveCashOnPopModel(name, ObjectId.Invalid, flatCashAmount 5, cashMultiplier 1,
  assetId default (null guid), lifespan 5, allowDoubleCash true)`, then `GivenToBloon(name,
  "CashOnPop", 5, "", it)`.
- emission.single: `SingleEmissionModel(name, null)`; emission.aimed:
  `SingleEmmisionTowardsTargetModel(name, null, offset 0)`; emission.arc: `ArcEmissionModel(name,
  count 3, offset 0, angle 30, null, false, false)` (the decoded `SliceSize` is the int the loader
  writes by reflection: Count; SliceSize and offsetStart are recomputed, not serialized);
  emission.randomArc: `RandomArcEmissionModel(name, 3, 0, 30, randomAngle 8, startOffset 1, null)`;
  emission.parallel: `ParallelEmissionModel(name, count 2, spreadLength 3, yOffset 1, linear false,
  null)`, offsetStart = (float)(1 - count) * spreadLength * 0.5 = -1.5; emission.random:
  `RandomEmissionModel(name, 3, angle 35, startOffset 0, null, useSpeedMultiplier true, 0.85, 1.15,
  ejectPointRandomness 5, useMainAttackRotation false)`.
- burst (`BurstFire`): `BurstWeaponBehaviorModel(name, interval 0.1, count 3, alwaysEmptyClip false)`,
  intervalFrames (int)(interval * 60) = 6 (the decoded data holds it); spread (`RandomSpread`):
  `RandomAngleOffsetModel(name, -5, 5)`; crit (`CriticalHits`): `DisplayModel(name, EffectDisplay(),
  layer 0, Effect (0x20), zero offset, scale 1, false, 0, false, false)`, `CritMultiplierModel(name,
  damage 10, lower 8, upper 12, display, distributeToChildren true)` (`AddChildDependant(display)`).
- rotateToTarget (`b__129_5` -> `RotateToTarget(name, values)`): `RotateToTargetModel(name, true,
  false, false, 0, rotateTower = values.Value<bool?>("tower") == true, false, false)`.
- look.part / look.attackPart (`b__129_6` / `_7` -> `DisplayPart(name, current, values)`):
  `DisplayModel(name, new PrefabReference(values.Value<string>("display")), layer =
  Value<int?>("layer") ?? -1, category = Enum.TryParse<DisplayCategory>(Value<string>("category"))
  else Tower (4), positionOffset = (offset[0..2]) when values["offset"] is a JArray of 3+ else zero,
  scale = Value<float?>("scale") ?? 1, false, 0, false, false)`. DisplayCategory (ushort): None 0,
  Default 1, Bloon 2, Tower 4, Prop 8, Projectile 16, Effect 32, Buff 64, Overlay 128, Pet 256. The
  loader reads positionOffset as three floats (decoded `?None@2`, `?None@3`, `positionOffset`) and the
  category as a u16 with no store (decoded `category`).
- knowledge.link (`b__129_8`, `LinkToKnowledge` inlined): knowledge = `values.Value<string>
  ("knowledge")`; null or empty: nothing built ("Seed '{0}' built nothing", a miss); else
  `ApplyModModel(name, knowledge, "")`, whose constructor sets the name again through `set_name`
  (`String.Intern`: `_name` = name, no prefix).
- weapon.dart (`b__129_9`): `DartWeapon(NumberedName(name, values))` (NumberedName = name +
  `values.Value<int?>("number")`, "" for null): a WeaponModel(name, animation 1, rate 0.95, projectile,
  ejectX -0.8, ejectY 18.3, ejectZ 7, animationOffset 0.1, false, false, SingleEmissionModel(name,
  null), behaviors null, false, false, 0, false, false, false) (modelName = name; AddChild(null),
  AddChildDependant(projectile), AddChildDependant(emission)) whose projectile is
  `ProjectileModel(display DartProjectileDisplay(), id name, radius 2, vsBlockerRadius 0, pierce 2,
  maxPierce 0, behaviors, filters { FilterInvisibleModel(name, true, false) }, false, false, false,
  scale 1, collisionPasses new int[1], false, 0, false, false, saveId null, displayModel null, false)`
  (AddChild(behaviors), AddChild(filters); canCollideWithBloons: no FilterAllModel; hasDamageModifiers
  = `GetChild<DamageModifierModel>() != null`: false; on the 58.0 decode the flag is true exactly where
  a DamageModifierModel is a child) with behaviors `DamageModel(name, 1, 0, true, false, true, 0x11,
  0x11, false, false)`, `TravelStraitModel(name, 300, 0.25)`, `ProjectileFilterModel(name, {
  FilterInvisibleModel(name, true, false) })` and `DisplayModel(name, DartProjectileDisplay(), 0,
  Projectile (0x10), zero, 1, ...)`.
- attack.dart (`b__129_10`, `DartAttack` inlined, the same NumberedName): `AttackModel(name, {
  DartWeapon(name) }, range 32, behaviors { RotateToTargetModel(name, true, false, false, 0, true,
  false, false), AttackFilterModel(name, { FilterInvisibleModel(name, true, false) }),
  TargetFirstPrioCamoModel, TargetLastPrioCamoModel, TargetClosePrioCamoModel,
  TargetStrongPrioCamoModel (each (name, isSelectable true, isOnSubTower false, false)) },
  targetProvider null, 0, 0, 0, false, false, framesBeforeRetarget 0, addsToSharedGrid true, 0, false,
  false, false)` (AddChildDependant(null), AddChild(behaviors), AddChild(weapons)).

**Display references** (`Seeds.EditorData` = `GameData.Instance.gameEditorData`, a GameEditorData asset):
`EffectDisplay` (+0x328 `defaultEffectDisplay`), `DotDisplay` (+0x330 `defaultDotDisplay`) and
`DartProjectileDisplay` (+0x340 `dartProjectileDisplay`) are PrefabReference guids in the 58.0 data:
`Assets/Data/GameData.asset` (game_data_assets_all_*.bundle) references the GameEditorData
MonoBehaviour in the same bundle; read with UnityPy: defaultEffectDisplay = defaultDotDisplay =
`252e82e70578330429a758339e10fd25`, dartProjectileDisplay = `bdbeaa256e6c63b45829535831843376`
(`EDITOR_*_DISPLAY` in official_mods.py; RustTD6 targets 58.0 only).

**TryAddSingleNode** (a member holding a single node). No `AlreadyAdded`, no `MatchIn`: every rule
run builds the node (`TryPlaceRuleNode` -> `BuildRuleNode`, the same seed or recorded-type build),
which must be an instance of the member's type, gets its guids and `OpenChildCollections`, and is
written by `<>c__DisplayClass57_0.<TryAddSingleNode>b__0`: `FindPropertyForLeaf` (a writable property
named like the member takes it: refused by the import), else `GetField(Instance | Public | NonPublic)`
-> `ConvertValue` -> `SetValue`, then `ModelGraph.SyncChildDependants(owner, old, new)`: the models in
the new value not in the old, paired by position with the old ones not in the new (`SamePositions`),
take their place in the owner's childDependants (`SwapChildDependants`); old ones not swapped are
removed; new ones still missing are added (`AddChildDependant`, a null list opened). For a single
node: the new node replaces the old one in place, else it is appended. So an emission seed replaces
`WeaponModel.emission` every time the rule runs (a second package's rule replaces the first one's).

**TryInstantiateRecordedType** (a rule's or a patch's recorded type): `ResolveRecordedType` (the
TypeHint's `fullName` / `name` / `assembly`; assignable to the element type), `IsModInstantiable`
(not abstract / interface / generic definition, a Model; else null: "could not build a ... from the
recorded type", a miss), then, inside try/catch (C++ EH tables of the function: two catch-all
blocks, `catch (object)`): `Activator.CreateInstance(type)`; when that throws (no public
parameterless constructor: all but 105 of the 1,738 Model types in 58.0), the catch returns
`WithTypeInfo(FormatterServices.GetUninitializedObject(type))` (`Model.OnAfterDeserialize`:
runtimeTypeIndex and isTower only), and when that throws too, null. No member of the recorded value
is copied. So the game adds a node whose every field is zero / null (`_name` null), and the editor's
follow-up ops (`RecordAddedLeafValues`, anchored on the node's recorded `mod_` guid text) fill it.

**Patch Add** (`TryLocateOp` kind 1 -> `TryLocateAdd`): no value: "Missing add value"; no segments:
`TryResolveList` on the dotted path; else the trail walked exactly and the op's path read on the
node it ends on: a list, or null (opened empty), else "is already set and is not a collection".
`AddAt` -> `AddToList(list, element type, op, owner, field, scope)`: the guid is the recorded text
through `ModGuidScope.GuidOf`; `TryInstantiateRecordedType`; a node -> `FillEmptyGuid` +
`TryListInsert` (no `OpenChildCollections`). With no recorded type the value is converted
(`ConvertValue`; not ported). A seed in a patch Add isn't a recorded type (no seed builder there).
A JSON string (`PatchOperation.value` is an `object`: Newtonsoft gives a `System.String`) into a
`string[]` / `List<string>` is assignable as it is: appended (a null `string[]` opened empty), as
the editor writes bloon `children` adds (`AddToList`: `elemType.IsAssignableFrom(value.GetType())`,
else `Activator.CreateInstance` + `CopyRecordedMembers` / `ConvertValue`; those aren't ported). An
identity step over plain values reads `"type"` as the CLR type's `Name` ("String", "Boolean").
SpawnChildrenModel's parameterless constructor is only `Model()` (`_name` String.Empty, every field
null), so a patch Add of one is built.

**The import** (`add_rule`, `_rule_node`, `replace_node`, `patch_add`, `build_records`, `insert_node`,
`SEEDS`): exactly the above. A new node is a new decoded record (`Model.new_object`): the key order,
runtimeTypeIndex and isTower of a decoded record of its type, the constructor's fields (float32), the
rest zero by the decoded value's kind, `'?'` serializer keys from the type's records when they all
agree (or the value the builder names, as DisplayModel's offset floats; refused for an uninitialized
node), derived fields the decoded data doesn't hold (frames, mutators) left out, child nodes their own
records (one per constructed object; model arrays a new collection record), null references and null
guids `None`. A guessed field name is taken when a property named like it exists (the loader stored
the value through it: Lifespan, TurnRate, Multiplier) or when the builder names it from the loader's
reads (`sure`: RetargetOnContactModel's delay / targetType / delayFrames, ArcEmissionModel's
SliceSize, DisplayModel's category and offset floats). The list and the owner's childDependants are
new value records. AlreadyAdded is kept per (package, op id, entity); a patch Add's node answers later
ops of the same package whose selector guid is its recorded text. Seed values the builders read go
through `Value<T>` only for the JSON kind T names (a string for a string, an integer for an int, a
number for a float, true / false / null for a bool?); other conversions are refused. Refused: rules
with `replaces`, lists of values, types with a public parameterless constructor (`PARAMLESS`: their
field initializers) built from a recorded type, types build_game_data.py doesn't read
(`exported_types()`; today ApplyModModel, so a knowledge.link that would add a link), a patch Add of a
seed or of a value with no recorded type, a patch Add into a member that isn't a list. A seed id or
version the game doesn't have, a missing value, a trail that misses, a type that can't be built or
doesn't fit, a seed that builds nothing: nothing is added there, as in the game.

Checked on the 58.0 decode (editor-style rules authored on the base tower, segments with its
attack / weapon / projectile guids): "add homing to Dart Monkey darts" on all upgrades -> a seek on
every Dart Monkey projectile copy the walk reaches (65 towers, paragon included; 195 edits, 41 KB
with `copy` compaction); freeze on the base Tack Shooter -> its projectile's freeze effect
(Ice:Regular:Freeze, 1.5 s, 2 layers, after damage, immune 5); slow + knockback + extra MOAB damage
on the base Dart Monkey -> its slow effect, knockback and the Moabs tag modifier; extra ceramic
damage on all Dart Monkeys -> a Ceramic +3 tag modifier everywhere the projectile had none; version 2
of a seed -> nothing changes; a recorded GrowModel (parameterless constructor) -> refused. On the base
Dart Monkey dart: cash (10-10), pushBack (20, only if damaged), bounce (60, 3 bounces, after travel),
wind, pierceRegen, reHit (0.5), acidPool, cleanse, dot (Dot:Burn 1 per 1 s for 4 s, Fire overlay),
cashOnPop (5) each export as the game's values; dot on all Dart Monkeys -> 65 towers. On its weapon:
emission.aimed / arc (3 x 30) / randomArc / parallel (2, -1.5 start) / random (3 x 35, speed 0.85-1.15)
replace the single emission; emission.single on the Tack Shooter -> a single shot; burst (3 x 6
frames), crit (10 x 8-12, the effect display), spread (5). look.part on the Dart Monkey -> a tower
extra (scale 1.5); weapon.dart (number 2) on its attack -> a second weapon (rate 0.95, 300 speed);
attack.dart on the Banana Farm -> an attack (range 32); knowledge.link on the Dart Monkey with
MonkeyEducation -> held (it has it), with BigBloonSabotage -> refused (ApplyModModel isn't read).
rotateToTarget on towers that have one and look.attackPart change nothing RustTD6 holds.

**Compact output.** An added node changes the key set of each projectile copy it lands in, so the
diff replaces each copy whole; `content_edits` writes such a replacement as a `copy` of an earlier
replaced value of the same shape plus the `set`s that differ, when shorter.

## Retyping nodes (from the 58.0 decompiles)

**Structural Retype rules** (the Structural pass's second pass, after Add, before Remove;
`CascadeStructural` -> `RetypeOn`, which doesn't look at `replaces`). Order: `InApplyOrder` sorts a
bundle's rules stably by priority, then re-sorts the Retype rules (primary op Retype) among their own
places, stably and ascending, by `CascadeLineageRegistry.PrecedenceOfAuthor(target entityType
(default Tower), authoredOnGuid)` (none: long.MinValue; `<>c.<InApplyOrder>b__21_0` reads the
rank), so a rule authored on an upgrade retypes after one authored on its base. Per matched entity
`TryRetypeCascadedNode(entity, op, cascade guid, ...)`:
1. the op's value must be a seed (`SeedReference.TryRead`; else "the retype names no seed", a miss);
2. `TryGetSlotNode`: `TryResolveSlot` (segments walked from the entity, the guid index when a step
   names a guid; no segments: the entity; the op's path the member), the member's value must be a
   Model ("'{0}' holds no node": skipped);
3. the inline `RetypeBlocker`: for each `NodeNeeds` need whose owner type the owner is and whose
   field is the member, when the current node is of the needed type and a behaviour of the owner
   (not the current node) reads it: "<label> on this <Owner> reads its <Needed>", skipped (the new
   node isn't considered);
4. `Seeds.TryBuild(seed, current node, name)`: an `Emission<T>` builder gets the node it replaces
   (`CountOf`: an ArcEmissionModel or subclass -> Count, an exact Parallel / RandomEmissionModel ->
   count, used when > 1, else the default; `AngleOf`: an ArcEmissionModel or subclass or an exact
   RandomEmissionModel -> angle; `BehaviorsOf`: any EmissionModel -> its behaviors, the same array);
   failing to build is a miss;
5. the member's type (a property's, else the field's) must hold the node ("seed '{0}' builds a {1},
   which '{2}' cannot hold"); `Model.CopyIdentityFrom(old)` (copies `_nodeNumber` only),
   `IdentifyChildren` (guids), no `OpenChildCollections`, then `TrySetMember` (as in
   `TryAddSingleNode`: a property write, else the field + `SyncChildDependants`: the new node takes
   the old one's place). `RuleSkipReasons.AddRetyped` only explains later misses (`ApplyOp`,
   `JudgeMisses`).

**The retyped node keeps the replaced node's identity.** `Model.CopyIdentityFrom(old)` copies
`_nodeNumber` (+0x28), and `NodeGuids.GuidOf(node)` reads a node's guid by that number (0: none; up
to 0xFFFFF the shipped table's row, `ShippedGuids.GuidAt`; above, the own table of guids mods
made); `LinkOf` likewise. So the new node answers to the old node's guid and link: the editor
records later edits of a retyped emission with the guid of the emission it replaced (the
`Count` / `angle` ops of a real "double projectiles every upgrade" package), and an exact patch walk
(`IsRecordedNode`: the node is the step's guid) walks on into it. `IdentifyChildren(new, cascade
guid, link)` gives guids only to children without one (`<>c__DisplayClass75_0.<IdentifyChildren>b__0`
returns when `GuidOf(child)` isn't empty), so the old emission's behaviours (the same array) keep
theirs. The import (`take_identity`) gives the new record the old one's guid and link (and the
anchor table entry).

**The import** (`apply_order`, `retype_rule`, `_emission`, `_count_of` / `_angle_of` /
`_behaviors_of`, `take_identity`): exactly the above. Checked on the 58.0 decode: "Tack Shooter shoots randomly"
(emission.random on all Tack Shooters) -> each tier's random emission keeps its count and angle
(8 x 360 on the base tower and the 100 / 200 tiers, the paragon's 2 x 180); emission.parallel on
the Dart Monkeys -> 3-wide parallel darts on 62 tiers.

**Added nodes get a guid.** The game gives every node a rule or patch adds (and its children) a mod
guid linked to mod guids only, so a later segment walk that names a shipped guid misses there; the
import gives each new record a guid of its own (`mod:<record>`) with no link, so `IsRecordedNode` /
`SharesRoot` miss the same way (a node with no guid would let the walk pass).

## Several BTD6 mods at once (from the 58.0 decompiles)

**Which and in what order.** `RuntimeModService.EnabledInLoadOrder`: nothing while the Mod
Manager's switch is off (`ModSwitches`; the profile's `modsOff`), else
`ModRegistry.EnabledInLoadOrder`: the installed packages whose id (`ModPackageModel.Id` = the
manifest's id) is in `_enabled`, ordered (`OrderBy`, stable) by `GetProfileOrder` (entry id ->
its first index in `modManagerData.mods`, `TryAdd`; missing: int.MaxValue). `_enabled` comes from
`SyncWithProfile`: each entry with a non-empty id adds or removes its package by the entry's
`enabled` (a later entry of the same id decides). The import does the same over the packages in
the save folders (by manifest id; an enabled id with no package there leaves the combined mod out,
with that reason).

**What runs.** `PackageApply.RunPhase` -> `RuntimeModService.BuildConflictResolution(packages,
roots, guids)` on the unmodded model, then `ApplyWork`: each package's `ApplyContent` ->
`ApplyInOrder` on the model the previous ones left (structural pass, patches, Values pass with
`ProtectedFields` of its own patches, Logic pass); patch Removes of all packages run after all of
them (`ApplyDeferredRemoves`, section "Removing list elements"; the import does the same).

**Rule skips.** `BuildModifierConflictResolution` always runs; its skips are used only with 2+
packages. `AddRuleSlots` per package (`HasModifiers`): every rule (bundles enabled or not) that is
enabled, has a patch, a primary op with a non-empty path and a non-structural kind (not
Add / Remove / Retype: `IsStructural`; Logic rules count) makes a `RuleSlot`: package index, order =
bundle index * 100000 + rule index, `RuleKey` = "{package id}:{bundle}:{rule}", field key
(`RuleFieldKey`) = `EntityTypeOf(rule)` (the target's entityType; null: "Tower") + "." +
`FieldKeyBuilder.ResolvedSegmentsText(segments)` + path, `combineMode` (constructor default
Accumulate), and the guids of the entities the rule matches (`MatchEntities` + `GuidsOf`, empty
guids dropped; only when the bundle's root is the GameModel, else null).
`ResolvedSegmentsText`: per non-null step its member ("?" when null), a hint, then "."; the hint
(`AppendHint`) is "{" + `ResolvedGuidText` + "}" (the step's guid through the scope as ModelGuid
text; for a guid a mod's recipe made, "seed:" + seed + "-" + guid + rest), else "[" + whereEquals +
"#" + dupIndex + "]" (the "#..." only with a dupIndex), else "[" + whereIndex + "]".
`ModifierConflictResolver.ComputeSkips`: slots with a field key and a rule key, grouped by field key
(ordinal); a slot loses (`LosesWithin`) when another slot of its group is from a later package, or
from the same package with **its** combineMode Override and a later order, and `Covers` it:
either guid set null, or the loser's `ISet.IsSubsetOf` the winner's (ISet`1 keeps only Add and
IsSubsetOf in 58.0's metadata; the call is slot 1). `FilterModifierBundles` turns the losing rules
off (`ModifierRule.TurnedOff`). So a later mod's rule on the same field and the same (or more)
entities replaces an earlier one; overlapping-but-not-covering rules both run.

**Patch skips.** Only with 2+ packages: `AddPatchConflicts` per package in load order, per patch
bundle whose root resolves, per patch set whose anchor resolves (`ResolveAnchor`), per op
(`AddOpConflict`) with a non-empty id and kind Set / Inc / Mul that `TryLocateOp` places: the site
key is the owner node and field (an element site "field[index]"); when the site already has an
owner, the owner's `ScopedOpId` (PackageId, RootKey = `ModGuidScope.RootKeyOf`: root type, plus
"/rootId" for TowerFamilyModel / RoundSetModel, OpId) goes into the skip set ("the package at
index {0} wins over index {1}"), and the new op owns the site. This also skips the earlier of two
ops on one field inside one package. `ApplySetGeneric` passes over an op whose ScopedOpId is in the
set ("A later mod edits the same place. The last mod to load wins."); `ProtectedFields` still
counts it.

**The import** (`apply_packages`, `rule_slots`, `rule_skips`, `patch_skips`, `load_order`,
`decode_profile`): exactly the above for what each package's own import supports, computed on the
unmodded decoded model before any package runs. Checked on the 58.0 decode with editor-style
samples: mod A (rule: Dart Monkey projectile pierce +1 on all upgrades, segments from DartMonkey's
guids; patch Set cost 300) and mod B (the same rule with Set 7; patch Inc cost 50) in order A, B:
A's rule and A's patch op are skipped (pierce 7 on every Dart Monkey projectile copy the walk
reaches, cost 250); in order B, A: B's rule and op are skipped (pierce +1, cost 300).

## Mods in a challenge (58.2 decompiles)

Decompiles in `research/dumps/decomp/{RuntimeModService,ChallengePayloads,ModSwitches,PackageApply}`.
`game` = ReadonlyInGameData (gameType +0x14, dcModel +0x58, playerContentInfo +0x80, modPackage
+0xe8); dcm = DailyChallengeModel (references +0xe0, roundSetModId +0xe8, attachedMods +0xf8
(dictionary reference id -> package), attachedReferences +0x100, inheritedMods +0x108, chalType
+0x120); ContentReference {type +0x10 (ContentType: Challenge 0, Odyssey 1, Map 2, Mod 3, Game 4),
id +0x18, groupId +0x20, excludedAssets +0x28}. `ModSwitches` reads the switches object: +0x20 = mods
on (master), +0x23 = challenge mods, +0x49 = cosmetic mods, +0x22 = browsing; each getter is
"master && own bit" (`ModSwitches.ChallengeMods @0x18058b9d0`).

**Fetching (before the run).** `<PrepareRun>d__6.MoveNext @0x1806270d0` first awaits
`ChallengePayloads.ResolveAsync(dcm)` (`<ResolveAsync>d__45 @0x180cad330`):
`DropDeletedModsAsync` (`d__47 @0x180caab30`: `ContentBrowserQueries.DeletedIdsAsync` over
`ModsOf`, then `DropMods`: mods deleted from the Content Browser leave the challenge), then
`ResolveAsync(dcm, which = always true, fetch = ChallengePayloads.Download @0x180c8b8a0)`
(`d__51 @0x180cad770`): for every reference in `AllReferences` that is not attached, it awaits
`Download(reference)` (the reference's id and type). If the dcm still `Holds` the reference, the
type's payload `Attach` runs (`ModPayload.Attach @0x180c90bb0`: attachedMods[reference.id] =
package) and reference.id is added to attachedReferences. When `AllModsAttached`, it runs
`KeepRoundSetChoice`. So a missing mod is fetched automatically, with no prompt. Then
`WaitForInstalledMods @0x18061cbf0`, `FetchPublishedVersionsAsync`, `ShippedGuidsFile.LoadAsync`,
`FixRun`.

**Resolution.** `FixRun @0x180619970` -> `ResolveRunMods(game, save, registry, shipped, guids,
versions, ModSwitches.Current, out blocked) @0x18061b6f0`, result stored at InGameData +0xf8:
- Competitive game types (`RunsNoMods @0x18061bff0` / `IsCompetitive @0x18061a210`: Race 2,
  BossBloon 4, ContestedTerritory 5, BossRush 10, BossChallenge 11) run no mods.
- If `ChallengePayloads.HasMods(dcm) @0x180c8c2b0`: the player's enabled mods
  (`EnabledInLoadOrder`, the game's modPackage, the saved stamps) are NOT consulted. The challenge's
  list replaces them.
  - `PlaysChallengeMods(dcm, switches) @0x18061b4a0` (= HasMods && switch +0x20 && +0x23) true ->
    `ChallengeRun(dcm, save, registry, leftOut, blocked, cosmetic, nodes, vetted) @0x1806182c0`.
    vetted = dcm present, no playerContentInfo, chalType in {NotSet 0, Regular 1, UserPlay 4, Coop 5}.
  - false (Mod Manager master or "challenge mods" switch off) -> every `ModsOf` reference goes to
    `RunBlock.TurnedOff` (+0x38) as `StampOf(...)`; the run is blocked (no vanilla fallback).
- No challenge mods: the save's stamps (`FromStamps`, save +0x1a8 `mods`), else the player's own
  mods (switch +0x20, `Btd6Player.CanSeeMods`, `ModsAllowedIn @0x18061afb0`, else
  `CosmeticRunMods` only). This is the section above.

**ChallengeRun.** It calls `AddNotDownloaded @0x1806135e0` (each dcm reference that is not
`IsAttached`: type Map -> `RunBlock.MapNotDownloaded` = true; any other type ->
`RunBlock.NotDownloaded` += `StampOf` (`@0x18061c3b0`: id, name from the save or
`ModRegistry.FindByContentId(groupId, then id)`, for the message only)). Then, per reference in
`ModsOf @0x180c8ca80` (= inheritedMods, then `OwnModsOf @0x180c8cf50`: references with type == 3,
document order): package = `AttachedMod(dcm, reference) @0x180c8b260` (attachedMods[reference.id],
only if reference.id is in attachedReferences). It builds a `ChosenMod(package, reference.
excludedAssets, nodes, versionId = reference.id, stampedCosmetic = true)`. Only when a save is being
resumed, `PackageValidator.IsValidForPlay(Played)` false -> `RunBlock.Unplayable`. If any RunBlock
list is non-empty or MapNotDownloaded is set, it returns the empty run. Else
`Build(list, registry, leftOut, cosmetic, vetted) @0x180617c80`: Played = `ModAssets.Without(package,
excludedAssets, ...)`. Packages are applied in that list order (inherited first, then the
challenge's own mod references in order), then the usual multi-mod rules of the section above.

**Version used.** It is the package downloaded for the reference's id and attached to the challenge
(attachedMods), minus the reference's excludedAssets. It is not the player's installed copy and not
`PublishedVersion` (that one is used only by `FromStamps @0x180619c90` for saved games).

**Blocked.** `FixRun` returns false when `RunBlock.Any`. `ShowBlockedRun @0x18061c2a0` ->
`BlockedRunMessage @0x1806169a0`, text keys by list: Missing `SaveNeedsMissingModsX`, Unplayable
`SaveNeedsModsThatCannotPlayX`, NotDownloaded / MapNotDownloaded `ChallengeNeedsContentX` (lines via
`NotDownloadedLines @0x18061b0f0`, `MissingModListLineX`, "Map"), NotFetched
`SaveNeedsModsThatDidNotDownloadX`, TurnedOff `GameNeedsModsThatAreOffX`, plus
`DownloadFailedLikelyReasons` / `DownloadFailedNoInternet` after download failures.

**Towers.** After a non-blocked run with challenge mods, `FixRun` calls
`ChallengeTowerList.Sync(dcm, ChallengeTowerList.IdsIn(run towers), AllModsAttached, ...)` (same as
`SyncChallengeTowers @0x18061c510`). `PackageApply.IsChallengeChoice @0x180609650`: the package whose
id equals dcm.roundSetModId supplies the round set.

**Flags.** Nothing in this path reads the manifest's `usableInChallenges` (that is presumably the
editor's pick filter; OPEN). Not read either: `MayRun @0x18061aa90` (installed state /
`ModSwitches.Browsing`) and `LeaveOutUnplayable`. Co-op uses the same `ChallengeRun`; chalType Coop
only counts as "vetted". Cosmetic: the `CosmeticEdits` gets `shipped` only when
`ModSwitches.CosmeticMods` is on (`ResolveRunMods`). `Build` asks `CosmeticEdits.IsCosmetic(Played)`
for stamped mods and records the answer in the stamp (+0x40) and the RunMods flags. A cosmetic-only
challenge mod still runs; it is not dropped.

## Logic rules (from the 58.0 decompiles)

`ApplyInOrder` (4) runs the Logic pass when a rule is Logic (`InPhase(3)` = `IsLogic`: the primary
op's kind 7). Per bundle (`ApplySteps`; a disabled bundle runs nothing), `PassSteps` takes the rules
in `InApplyOrder` (disabled / turned-off rules skipped) and `CollectRule` only appends each Logic
rule to the pass's list; `FinishPass` (after `InheritedGuidIndex.TakeChanges`,
`CloseUnusedCollections` and the empty buckets) runs `ModifierApplier.ApplyLogic` on them in order:
- `LogicRules.TryReadHeader(op)`: kind Logic; `Args` = the value as a JObject (or a string starting
  "{" parsed as one); "logic" a JSON string (the id; empty: nothing), "v" a JSON integer
  (`FilterParseUtil.TryReadInt`; else 1).
- `LogicRules.TryGet(id)`: the registry (`LogicRules..cctor`, an array of one) holds
  `RangeFromTowerLogic` (`get_Id` "range.fromTower"; `String.Equals` Ordinal). Another id: "Rule '..'
  names logic '..' which this build does not have", nothing written.
- `ModifierResolver.Resolve(rule, op)`: the Values pass's targets (entities by the filters, the
  segments walked with the guid index, the path a field through `GetField`, classified).
- Per target (`PassScope.MayChange`: no scope on a plain apply): `LogicContext(entity, node, field,
  args, version)` -> `TryCompute` -> `WriteLogicResult`: a Numeric field gets
  `NumericFieldWriter.TryToFloat(result)`, `ModifierPolicy.ClampToPolicy(field, v)` (no rule clamps;
  AttackModel range >= 1), `NumericFieldWriter.Coerce`, `DerivedFields.Assign`; other kinds
  `CoerceLeafValue` + Assign. `ProtectedFields` aren't consulted.

`RangeFromTowerLogic.TryCompute(ctx)`: the node must be an AttackModel (IsInstanceOfType; else
"range.fromTower reached a X, not an attack", nothing); an entity whose type is exactly TowerModel
gives its `range` (+0x64), or 9999999f (.rdata 0x1843e8de8) when `isGlobalRange` (+0x69); any other
entity the args' "recorded" when it is a JSON integer or float (`LogicContext.HasNumber` / `Number`);
else "found no tower and has no recorded range", nothing. The editor writes it as
`{"logic": "range.fromTower", "v": 1, "recorded": <range>}` on an attack's `range` with the attack's
guid as the one segment ("attack range follows tower range"); 83 rules of the first 41 real
packages are this one. The tower range is read when the Logic pass runs: after the package's
patches and Values pass. The import (`apply_logic`, `RuleEngine.run_logic`): exactly the above.

## Values that aren't numbers (from the 58.0 decompiles)

`FieldValueClassifier.Classify(field type)`: Numeric 0 (`NumericFieldWriter.IsNumeric`), bool 1,
enum 2, `NinjaKiwi.Common.ResourceUtils.IAssetReference` 3 (`PrefabReference`, `SpriteReference`,
`AudioClipReference`, `TextAssetReference`, `TMP_FontAssetReference`: structs with a `guidRef`
field and a `(string)` constructor), string 4, else Unsupported 5 (a fault). A rule's non-numeric
bucket writes its last op's raw value through `CascadeValueWriter.WriteSet` ->
`CoerceLeafValue` (= `ConvertValue`) -> `SetValue` -> the derived refresh; a patch Set converts the
same way (`ConvertValue`): a JValue is unwrapped; a value already of the field's type (a string for a
string) is kept; `TryBuildObject`: for an IAssetReference type the value's text (a string, or a
JObject's `"guidRef"` through `JToken.ToString`; empty -> null) goes to the struct's constructor; an
enum from a string is `Enum.Parse(type, s, ignoreCase)`, from a number `Convert.ChangeType` to the
underlying type + `Enum.ToObject`; else `Convert.ChangeType` (invariant culture). The decoded data
holds an asset reference as its guidRef text and an enum as its integer, so the import writes those
(`value_class`, `convert_leaf`): text as is (or null), an asset reference's non-empty guid text
(`{"guidRef": ..}` with or without `$type`, `{"AssetGUID": .., "guidRef": ..}`, or a bare string), an
enum from a whole number in [0, 2^31) (the loader reads these enums as i32). Not ported (refused):
Inc / Mul on them, an enum by name, numbers written to text, an empty guid.

## Round sets (from the 58.0 decompiles)

A bundle rooted on a RoundSetModel (`rootType` "RoundSetModel", `rootId` a set name) patches a
round set, which isn't in the decoded GameModel. `PatchResolveUtil.ResolveRoot` ->
`RoundSetSources.ResolveRoot`: a shipped set (`ShippedSet`: the RoundSet asset) cloned once per load
(`RoundSetSourceCache`) from `RoundSet.get_Def`: `RoundSetModel(m_Name, rounds, linked income set
name)`; `RoundData.GetRoundDef`: `RoundModel(name, groups)`; each group
(`<>c__DisplayClass4_0.<GetRoundDef>b__0`) `BloonGroupModel(bloon, f32(f32(scale * start) * 60),
f32(f32(scale * f32(duration + start)) * 60), count)`. Guids (`Clone` -> `AttachRoundGuids` /
`AttachDataGuids` / `StampGuids`): a round's and a group's are their asset stamps
(`"%016x%016x" % (high, low)`), the set's `ModelGuid.BaseFromSha256("RoundSetModel/" + name)`: the
first 16 bytes of SHA-256 of the UTF-8 text as a .NET Guid, its top bit cleared
(DefaultRoundSet: `76185327d028b6f33e3acaed0b03f16a`).

The import (`Importer.round_set_records`, `round_set_content`) builds those records from
`data/round_sets.json` (export_rounds.py, part of setup), applies the patches as on any node, then
reads the set back as RustTD6's rounds: DefaultRoundSet -> game data `rounds`, AlternateRoundSet ->
`round_sets.AlternateRoundSet` (game.rs plays groups from start / duration the same way). An
unchanged group stays the asset's dict; a changed one is inverted to an f32 start / duration whose
frames are the same exactly (refused when none is). Refused: other sets (Mastery, Endurance,
Accelerated, Rogue...: RustTD6 doesn't have them), a set a bundle makes from another (`sourceId`
other than `rootId`), modifier rules on a RoundSetModel, a changed linked income set, a bloon the
game data doesn't have. A patch Add's node takes its recorded guid text (`FillEmptyGuid`), so the
editor's follow-up Sets (segments naming `mod_<op id>`) find it.

## Real packages (58.0 Content Browser, December 2026)

The Community tab downloads a package by its share code (`static-api.nkstatic.com/appdocs/11/es/mods/<code>`:
base64 of zlib of `{"modPackage": ...}`). The 41 most upvoted of the community list, run through the
import against the 58.0 data: 3 imported before the fixes above, 14 after (Bigger Beacons, Dart
Monkey Buff, the free dart monkey, lore accurate dart monkey, display / skin swaps, money and
targeting mods...). The shapes they use: patch selectors with `key` / `equals` / `whereIndex` beside
the guid, segment steps with `whereKey` / `whereEquals` / `whereIndex` / `dupCount` / `dupIndex`
beside their guids (the guids resolve, so the identity fallbacks aren't reached), `valueType`
labels ("Single", "Int32", "BloonProperties:Lead, White"), `parentAddOpId` on ops inside a node a
rule added, `cascade` "AllDescendants" with `minTiers`, `exclude` guid lists. Left out, by frequency:
- bundles rooted on a TowerFamilyModel (new towers; their patch sets have no guid) - 8;
- patches rooted on a RoundSetModel: done for DefaultRoundSet / AlternateRoundSet (section "Round
  sets"); other sets and new sets stay refused - 5;
- rule segments naming nodes an earlier Add rule made (`mod_<op id>-<entity guid>`, children
  `<that>/weapons.0.projectile.behaviors.0`) - 5 (section "Not done yet");
- Adds of plain values into lists (BloonModel `children` strings): done (strings into string lists);
- more than 64 KiB of RustTD6 edits (the client's manifest cap) - 3 (ZFVDAXG "Double Projectiles
  Every Upgrade" applies exactly but is 1,763 edits / 260 KB compact);
- changes RustTD6 content `set` can't address (heroes, power_towers) - 2; ApplyModModel (Monkey
  Knowledge links) not read by build_game_data.py - 1.
Regression shapes: `tools/tests/data/btd6_real_mod_shapes.json` (synthetic guids and values).

## Not done yet (in order of value)

1. **More of adding and retyping nodes** (section "Adding nodes"):
   - `ReplaceBlocker` + `replaces`, lists of values (`AddToList`'s `ConvertValue`), the field
     initializers of the 105 types with a public parameterless constructor, string values in a patch
     Add's follow-up ops, `JToken.Value<T>` conversions across JSON kinds in seed values.
   - Remove rules with `replaces` (`TryRemoveCascadedTypes`,
     `<>c__DisplayClass59_0.<TryRemoveCascadedTypes>b__0`).
   - Types the seeds add that build_game_data.py doesn't read yet (another session owns it; until it
     does, such an add stays refused): ApplyModModel (knowledge.link).
2. Patch selector fallbacks (key / equals / index / dupIndex when a guid is missing or stale),
   `MappingRegistry` member renames (a renamed member is "no such field" today), segment steps that
   select by position (identity steps are ported: `TryMatchByIdentity` on `GetMemberString`, `type`
   or a field / `name`; properties other than `name` refused), Set of a whole list element.
3. Round sets RustTD6 doesn't play (Mastery, Endurance, Accelerated, Rogue, a mod's own set),
   modifier rules on round sets, the linked income set.
4. Bundles rooted on a TowerFamilyModel (new towers); `TowerLook` edits; the mod icon
   (`ModIconModel` layers) in the Mods screen.

## Open questions

- Real packages (section "Real packages") confirm the JSON shape and the guid text (their guids
  resolve against `sim_guids.bytes`); the editor saves an edit both as patches (a tier's own value)
  and as rules (a cascade to the upgrades).
- Whether Mods/ContentData files are DGDATA or plain JSON (both are read).
- Where the Epic build keeps Profile.Save (only Steam's userdata is searched; `BTD6_PROFILE` points
  at another one).
- Two installed packages with one id (a draft and its published copy): which one ModRegistry holds
  isn't known; the combined import takes the first source read.
- Share codes / the online browser need an NK session: out of scope unless a public endpoint exists.
- Whether the editor offers a patch-level Add of gameplay types at all, or only seeds through
  structural rules. (What the game does with one is settled: `TryInstantiateRecordedType` catches
  `Activator.CreateInstance`'s exception itself and builds the node uninitialized.)
- `PassScope` (the allowed / excluded node-guid sets `MayChange` checks): taken as empty on a plain
  apply; who fills them (an editor preview, the Mod Manager) isn't read yet.
