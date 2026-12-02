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
  ownership, localCreationId, contentId, contentVersionId, ... }], modsOff, ... }` in the profile.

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
   `mods/.btd6_official_import.json`. Supported now: Set / Inc / Mul on a number or true/false field,
   anchor by shipped guid, dotted path (members, array indices) with no `segments`, no enabled
   modifier rules.
3. The ops are written into the decoded model in order with the game's conversions (float32 /
   integer half-to-even / bool, NaN and infinity -> 0, RadiusSquared kept); fields whose write the
   game follows with a property reassignment or emission refresh are refused. The model is restored
   afterwards (undo log), so one load serves every mod.
4. build_game_data.py compiles base and modded sets; the diff (deepest differing value) becomes
   `{"op":"set","path":...,"value":...}` edits. Shop cost / icon copies are dropped (content
   compilation re-syncs them). A diff touching roots `set` can't address, an empty diff, or more than
   64 KiB is reported instead.
5. Output: `mods/btd6-<package id>/mod.json` (author "BTD6 Mod Editor", the package's name, version,
   description) plus `.btd6_official.json` (source path, sha256, data key). Unchanged sources are
   skipped; a removed source removes its folder; a hand-made folder of the same name is never
   overwritten.
6. The client (`renderer/src/official_mods.rs`) runs the import in the background with the
   launcher's Python at startup and on Reload Mods when 58.0 data (sim_guids.bytes) and a source
   folder exist. The imported mods then list, toggle, travel to co-op rooms and apply like any mod.
   Packages the import left out are listed in the Mods screen too, greyed out ("BTD6 mod - can't
   import yet") with the report's reasons, and can't be switched on.

What an imported mod does is exactly the official package's patch on the base model, as far as
build_game_data.py exports the touched fields (fields RustTD6 doesn't export change nothing, and
the report says so when the whole diff is empty).

## Modifier rules: what the decompiles show so far

Read so far (Ghidra on a scratch copy of the project; `tidy.py`-style annotation of metadata
slots gives the string / type / method names):
- `ModifierApplier.CollectRule(rule, pass)`: a rule without `target` or without a first operation
  with a path is skipped ("Rule '...' has no target / no operation"). Op kind Logic (7) goes to the
  logic list; Add / Remove / Retype (1, 2, 6) go to `CascadeStructural`; everything else is resolved
  (`ModifierResolver.Resolve`) and bucketed (`AddToBuckets`). "matched 0 targets" is reported.
- `ModifierResolver.Resolve(target, op, roots, guids)`: entities = `MatchEntities`: the kind
  `ResolveKind(target.entityType)` (default entity type "Tower") lists its entities from
  `EntityRoots` (towers, upgrades, bloons, knowledge, powers), filters them with `filters`
  (`filterMode` "any" = OR, else AND, compared OrdinalIgnoreCase) and removes those `exclude`
  matches. For each entity `TryResolveOpTarget`: only the rule patch's **first** operation counts;
  its `path` is one member of the entity itself (renamed through MappingRegistry), or `segments`
  navigate from it (`PatchResolveUtil.TryNavigateBySegments`); blocked fields
  (`ModPolicy.IsModifierFieldBlocked`) are a fault "mods may not change '<f>' on a <type>"; the field
  is classified (`FieldValueClassifier`: Numeric, Bool, Enum, Reference, Verbatim, Unsupported ->
  "a rule cannot write ..."). A numeric target's base value is `Convert.ToSingle(field)`.
- `AddToBuckets`: one bucket per (entity type, node, field); each holds (rule, author precedence)
  where precedence = `CascadeLineageRegistry.PrecedenceOfAuthor(entity type, guid of
  rule.authoredOnGuid)` (long.MinValue when none). `PassScope.MayChange` limits a pass's writes.
- `ApplyBuckets` (after `OrderBuckets`: buckets grouped by entity type, ranked by lineage with
  `RankByLineage`, sorted): skips `ProtectedFields`; Numeric fields get `ResolveNodeValue` ->
  `NumericFieldWriter.Coerce` -> `DerivedFields.Assign`; other kinds get the last raw value
  (`CascadeValueWriter.WriteSet`).
- `ResolveNodeValue`: the bucket's ops in `FieldBucket.Ordered`, folded group by group (a group =
  consecutive ops of one precedence) with `FoldValues` (float: last Set in the group wins, else
  value * every Mul, then + every Inc), each group starting from the previous result; then
  `ModifierPolicy.ClampToPolicy(field, value, clampMin, clampMax of the last op's rule)`.
- Tower filter keys seen: `includeParagon` (bool; paragons are left out unless true), `tiersIn`
  (tier vectors), set and tier predicates (`AddSetPredicate`, `AddTierPredicates`), guid / id
  predicates (`FilterParseUtil.AddGuidPredicates`, `AddIdPredicate`); an unknown key matches nothing
  (`MatchNothingIfUnknown` / `MatchNothingIfUnread`).

- `FieldBucket.Add(rule, precedence)`: once per rule; stores (op kind, `TryToFloat(op.value)` or 0,
  raw value, rule, precedence). `Ordered` = a stable sort by a key lambda (`<>c.<get_Ordered>b__7_0`,
  the precedence by its use in grouping), so within one precedence the insertion (rule) order holds.
  `DecidingRule` = the last ordered op's rule; `LastRawValue` likewise for non-numeric fields.
- `CascadeLineageRegistry.Build(guids, nodes, upgrades)` registers a `TowerCascadeLineage` and a
  `BloonCascadeLineage` by entity type; `PrecedenceOfAuthor(type, guid)` finds the entity with
  that guid and asks its lineage for its precedence (none: long.MinValue).
- `ResolveKind(entityType)`: the registered kind whose name equals it, OrdinalIgnoreCase.

Still to read before rules can be applied exactly: the sort key lambda, the lineages
(`TowerCascadeLineage.Order` / `Precedence`,
`UpgradeTree.BuildParentMap`), the `ApplySteps` state machine (`<ApplySteps>d__12.MoveNext`: rule
order from `GetSortedRules` / `InApplyOrder`, phases), the entity kinds (`EntityKind<T>` virtual
Filter / Entities per type), the filter lambdas and the shared-generic `FilterParseUtil` methods
(decompile by address: their `FUN_181bc...` instantiations), `ModifierPolicy` (its `.cctor`
registers per-field min / max), `ModifierConflictResolver.ComputeSkips` and
`RuntimeModService.ApplyModifiers` / `EnabledInLoadOrder` (how several mods' rules interleave).

## Not done yet (in order of value)

1. **Modifier rules** (most stat edits made across upgrades are rules: `BuildSpreadRule`):
   entity resolution (`ModifierResolver`, `TowerFilterEvaluator` / `BloonFilterEvaluator` filter
   keys), cascade (`CascadeAuthoring`, lineage), fold order / priority / Override vs Accumulate,
   clamp, `ProtectedFields`. Needs decompiles of those classes and sample packages.
2. Add / Remove / Retype ops and seeds (new behaviours built by `Seeds.TryBuild`), Transform, Logic.
3. Selector fallbacks (key / equals / index / `segments`), when a guid is missing or stale.
4. Load order and conflicts between several official mods (`ModManagerData` order; RustTD6 content
   compilation rejects two mods setting one path), ApplyModPhase vs Monkey Knowledge.
5. Cosmetic edits (displays, `TowerLook`, icons), new towers / heroes cloned from existing ones,
   round sets.
6. Reading the mod icon (`ModIconModel` layers) into the Mods screen.

## Open questions

- No real package has been seen yet (the user's save folder has no PlayerCreations_ / Mods folder):
  the JSON shape comes from the types, and the guid text byte order (each half read as a
  little-endian uint64) from `ShippedGuids.ReadGuid` / `ModelGuid.ToString`. One saved draft (any
  small stat edit) would confirm both, and show whether the editor saves edits as patches or rules.
- Whether Mods/ContentData files are DGDATA or plain JSON (both are read).
- Share codes / the online browser need an NK session: out of scope unless a public endpoint exists.
