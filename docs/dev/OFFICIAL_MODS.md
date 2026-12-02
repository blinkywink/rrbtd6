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
SeedReference  { id, version, values{} }   ids: homing, slow, freeze, cash, knockback, pushBack,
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
   (PlayerCreations_*, Mods/ContentData; `BTD6_SAVE_DIR` overrides the folder), plain or DGDATA,
   unwrapping `modPackage`.
2. `check` lists what it can't reproduce exactly; such a package is left out with its reasons in
   `mods/.btd6_official_import.json`. Supported now: patches doing Set / Inc / Mul on a number or
   true/false field (anchor by shipped guid; a dotted path of members / array indices, or
   `segments` walked from the anchor, section "Patches with segments"), patch ops the game applies
   as nothing (Transform, Retype, Logic, unknown kinds, empty paths), **modifier rules of the Values
   pass** on GameModel-rooted bundles (Set / Inc / Mul, any entity kind and filter, written to a
   field of the matched entity or, through `segments`, of a node inside it: weapons, projectiles,
   behaviours; sections below), and **several mods at once** in the Mod Manager's order with the
   game's conflict skips (section "Several BTD6 mods at once").
3. The ops are written into the decoded model in order with the game's conversions (float32 /
   integer half-to-even / bool, NaN and infinity -> 0) and the game's derived-field refresh
   (section "Derived fields"). Fields the decoded data names only by a guess are refused (section
   "Guessed field names"). The model is restored afterwards (undo log), so one load serves every
   mod.
   Then the modifier rules run as the game's Values pass does (section below), leaving alone what
   the patches wrote on entities.
4. build_game_data.py compiles base and modded sets; the diff (deepest differing value) becomes
   `{"op":"set","path":...,"value":...}` edits. Shop cost / icon copies are dropped (content
   compilation re-syncs them). A diff touching roots `set` can't address, an empty diff, or more than
   64 KiB is reported instead.
5. Output: `mods/btd6-<package id>/mod.json` (author "BTD6 Mod Editor", the package's name, version,
   description) plus `.btd6_official.json` (source path, sha256, data key). Unchanged sources are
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
the report says so when the whole diff is empty).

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
fold-neutral kind) writing a number or true/false field of the matched entity or of the node its
`segments` reach, after the package's patches. Refused (with the reason in the report): Add / Remove
/ Retype rules (the Structural pass), Logic rules, bundles rooted elsewhere, guids a mod made
(`mod_...`), fields whose property setter isn't ported (below), fields that are neither numbers nor
bools, fields the decoded data only guessed the name of, segment steps that select a list element by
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
lifespan, WeaponModel's rate); patches, rules, segment steps and derived writes on any other
guessed name are refused / left alone.

## Patches with segments (from the 58.0 decompiles)

`PackageApplier.ApplySetGeneric` -> `ApplyOp` -> `TryApplyOpWithTracking` -> `TryLocateOp`, by op kind:
- Set / Inc / Mul: `TryLocateField`. With segments (non-empty list, non-empty path):
  `PatchResolveUtil.TryNavigateBySegments(anchor, op, scope)` = `TryWalk(exact = true, guid index =
  null)`, the same walk as rules (section "Segments") without the index: a list element is taken
  only by its own guid (`GuidCandidates`), else by identity / position when the step kept them (the
  import refuses those), and a single node must be the recorded one (no `SharesRoot`). The leaf is
  the op's `path` (`MappingRegistry` rename, then `MemberOf`: a field or a writable property; the
  import writes fields, refuses properties) on the node the walk ends on. No segments: the dotted
  path (`TryNavigateToLeaf`). A Set whose last step has a `whereIndex` and names the op's path
  replaces that list element (`TryLocateElement`; refused). Then `WriteField` as before.
- Transform: located, then "This build applies no transform op" (success, nothing written).
- Retype / Logic: "a rule operation, not a patch operation"; Unknown: "comes from a newer build";
  an empty path: "The op or its path is empty". All fail: nothing changes, so the import passes
  over them.
- Add (`TryLocateAdd`, `AddAt`) and Remove (`NamesListElement` + `TryLocateElement`; removes are
  deferred: section "Not done yet").

A walk that misses fails the op in the game (nothing written); the import refuses such a package
instead of guessing that its own walk missed for the same reason. `ProtectedFields.AddFieldOf`
locates every Set / Inc / Mul the same way (the walked node and the path), so a package's rules
leave a segment patch's field alone too.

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
them (`ApplyDeferredRemoves`).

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

## Not done yet (in order of value)

1. **Structural rules and Add / Remove patches** (decompiled in part, not imported; such packages
   are left out, the report says "Add / Remove operations" or "structural modifier rules"):
   - Patch Remove: `TryLocateOp` -> `NamesListElement` (the last step names the op's path and has a
     guid, whereEquals or whereIndex) -> `TryLocateElement` (`TryNavigateToElement`); deferred:
     `ApplyInOrder` returns `RemovesIn` (PlacedRemove entries), `ApplyWork` runs all packages'
     through `ApplyDeferredRemoves` after the last package (`InListOrder`; "An earlier Remove took
     this entry", `PlacedRemove.StillNames` re-locates), `TryRemoveWhere` (keep / removed lists),
     `NodeNeeds.Blocker` (58.0's three needs: a WeaponModel whose emission is a
     LineProjectileEmissionModel keeps its LineEffectModel, one with a RandomArcEmissionModel keeps
     its BurstWeaponIncreasingArcBehaviorModel, a ProjectileModel with a TrackTargetModel keeps its
     TravelStraitModel, each through a `<>c` predicate not yet read), then `TryWriteWithout` writes
     the shorter array / list. To port: `TryNavigateToElement`, the two iterators' MoveNext, the
     NodeNeeds predicates, `TryWriteWithout`; the importer must then also write `values.json`
     containers (it compiles changed objects only today).
   - Patch Add: `TryLocateAdd` / `AddAt` / `TryBuildObject` build a model from the op's JSON value
     and its recorded type names (`ReadTypeNames`, `FindRecordedType`, `CopyRecordedMembers`), or a
     seed (`Seeds.TryBuild`: ~50 builders, nodes named `MOD_...`). New records would need ids the
     decoded set doesn't have and every default field of their type.
   - Structural rules (`CascadeStructural`: `AddOn` / `RemoveOn` / `RetypeOn` per matched entity
     that `PassScope.MayChange` allows and `RulePass.Reaches` through `CascadeLineageRegistry`,
     `ModGuidScope.CascadeNode`, `TryRemoveCascadedNode` / `TryRemoveCascadedTypes` /
     `TryRemoveSeedMatches`, `TryAddCascadedNode`, `TryRetypeCascadedNode`; `RuleSkipReasons`).
   - RustTD6's game data: build_game_data.py names 549 model types it reads (plus behaviours it
     copies by type name, e.g. projectile behaviours and filters). A removal or addition of a type
     it doesn't read changes nothing in RustTD6 while it changes the game, so such an op must stay
     refused even once the pipeline is ported; build_game_data.py / data.rs belong to another
     session.
2. Patch selector fallbacks (key / equals / index / dupIndex when a guid is missing or stale),
   `MappingRegistry` member renames (a renamed member is "no such field" today), segment steps that
   select by identity / position (rules and patches), Set of a whole list element.
3. Logic rules (`LogicRules`, `ApplyLogic`).
4. Bundles rooted on a TowerFamilyModel (new towers) or RoundSetModel; cosmetic edits (displays,
   `TowerLook`, icons); the mod icon (`ModIconModel` layers) in the Mods screen.

## Open questions

- No real mod package has been seen yet (the user's PlayerCreations_ folder holds a challenge and an
  odyssey only; the profile's `modManagerData.mods` is empty): the JSON shape comes from the types, and the guid text byte order (each half read as a
  little-endian uint64) from `ShippedGuids.ReadGuid` / `ModelGuid.ToString`. One saved draft (any
  small stat edit) would confirm both, and show whether the editor saves edits as patches or rules.
- Whether Mods/ContentData files are DGDATA or plain JSON (both are read).
- Where the Epic build keeps Profile.Save (only Steam's userdata is searched; `BTD6_PROFILE` points
  at another one).
- Two installed packages with one id (a draft and its published copy): which one ModRegistry holds
  isn't known; the combined import takes the first source read.
- Share codes / the online browser need an NK session: out of scope unless a public endpoint exists.
