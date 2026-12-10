# Custom maps (Map Editor documents) in BTD6 58.2

How the game turns a Ninja Kiwi community map document into a playable map. Everything below is
read from the 58.2 decompile (`research/dumps/decomp/<Type>/<Method>@<va>.c`, VAs of build
27219645); constants are read from GameAssembly.dll. RustTD6 does not build a Map Maker.

## Where the document comes from

- Listing: `https://data.ninjakiwi.com/btd6/maps/filter/{mostLiked|newest|...}` (public).
- Metadata: `https://data.ninjakiwi.com/btd6/maps/map/<code>` (plays, wins, upvotes, gameVersion,
  mapURL preview picture).
- Document: `https://static-api.nkstatic.com/appdocs/11/es/maps/<code>`: base64 of zlib JSON
  `{name, mode, difficulty, customMapModel}`. `customMapModel` is
  `Models.ContentBrowser.CustomMapModel` (fields: baseMapTextureId, PathData, AreaData, TowerData,
  PowerData, PropData, StampData, musicTrack, MapEditorLayerBehaviors, MapEditorSettingsData).
- A challenge carries its own copy: `DailyChallengeModel.customMapModel` (+0xb0), applied by
  `DailyChallengeModel.ApplyDCToGameModel @0x1813d9d50` (see "Challenges" below).

Coordinates: a path/area node `position` "x,y,z" is sim space (x, y); z is ignored. A prop's
`positionalData.position` is Unity ground (x, height, z): sim = (x, -z). Stamps use (x, y).

## Document -> GameModel.customMapDataModel

`EditorMenu.CustomMapModelDataDef @0x180e78f80` (and the challenge path) builds
`CustomMapDataModel` (GameModel +0x180):

| field | from | per item |
|---|---|---|
| +0x10 props | PropData | `MapEditorPropData.Def @0x1814a85c0`: `MapEditorData.TryGetMapEditorProp(id)` -> `MapEditorProp.Def @0x1816361b0` (PropModel) + positionalData, disablePlacementOnLoad, isAnimatorEnabled, isSightAndPlacementBlockingDisabled, groupLayer |
| +0x18 towers | TowerData | `MapEditorTowerData.Def` |
| +0x20 powers | PowerData | `MapEditorPowerData.Def` |
| +0x28 paths | PathData, Select with index | `<CustomMapModelDataDef>b__78_4 @0x180e80290`: `MapEditorPathDataModel(nodes.ToArray(), layer, index + 1, (float)pathWidth)` |
| +0x30 areas | AreaData, Select with index | `b__78_5 @0x180e802c0`: `MapEditorAreaData.Def(index + 1) @0x1814a75c0` -> `MapEditorAreaDataModel(area struct, nodes.ToArray(), layerInWorldIndex = layer (+0x10), categoryLayerId = index + 1)` (ctor @0x18144bf80 +0x68/+0x6c; recorded ZMYWROV: layer 6 -> CustomArea_Layer-6, height 0.06) |
| +0x38 stamps | StampData | `MapEditorStampData.Def` |

`MapEditorPathData.OnDeserializedMethod @0x1814a7e30`: a missing pathWidth deserialises as 1.

## Paths

`MapLoader.GatherMapCustomPaths @0x18180f980`: for each PathData i (from 1):
`MapEditorPathData.Def(data, i).GetPathModel("EditorPath" + i)` appended to the map's paths.

`MapEditorPathDataModel.GetPathModel @0x18144c870`:
1. `points = SplineUtils.CalculateEvenlySpacedPoints(nodes, closed=true, resolution=0.5, spacing=0.5)`
   (argument order (nodes, closed, resolution, spacing): the callee keeps arg 3 in xmm7 and passes
   it on as GatherPointsAlongSpline's resolution, arg 4 (xmm6) as its spacing, @0x181458dc8).
2. `width = pathWidth == 0 ? 2.0 : pathWidth * 2` -> PathModel.customPathWidth.
3. Node 0 takes node 1's invulMoabs, invulBloons, scaleBloonsState, scaleMoabsState, speedScaleState
   (copied before the point infos are built; needs >= 2 nodes).
4. `PointInfo[] = SplineUtils.GetPointInfo(points, nodes)`.
5. `PathModel(name, points)`: isActive true, isHidden false, entry/exit splitters null,
   spawnPoint = leakPoint = `SMath.Vector3.invalid` (the sim then takes them from the points, as
   for maps without a dumped leak), isCustomPath true, hideTrackArrows false.

Node world positions (`PathNode.get_Position @0x1814c6fc0`, `get_LeftTangentPosition @0x1814c6f80`,
`get_RightTangentPosition @0x1814c6ff0`): Unity (x, 0, -y); tangent position = (t.x + p.x, 0,
(-t.y) + (-p.y)). All later math is in that frame; negating y throughout gives bit-identical
results in (x, y) (every op is a lerp, difference, product or sqrt of squares).

`CalculateEvenlySpacedPoints @0x181458da0` (list of (segment index, Vector3)):
- add (0, node[0].pos); prev = node[0].pos;
- for i in 0..count-1: `seg = GetSplineSegment(node[i], node[i+1])` =
  [p_i, p_i.rightTangentPos, p_{i+1}.leftTangentPos, p_{i+1}] (`@0x18145aab0`);
  `GatherPointsAlongSpline(list, seg, i, dst=0, resolution, spacing, ref prev)` (dst is a literal
  0, `xorps xmm3,xmm3` @0x1814590e0);
- if not closed (areas): one more segment node[last] -> node[0], segment index = count;
- add (count-1, node[last].pos).

`GatherPointsAlongSpline @0x181459a40` (Sebastian Lague's evenly spaced points; dst restarts at 0
every segment, `prev` carries over):
```
net   = d(p2,p3) + (d(p1,p2) + d(p0,p1))        // machine order @0x181459d4c; each d =
                                                 // (float)sqrt((double)((dy*dy + dx*dx) + dz*dz))
est   = d(p0,p3) + net * 0.5                     // then * resolution * 10 (@0x181459e21..e3b)
divs  = (int)CeilToInt(est * resolution * 10)
step  = 1.0 / divs;  t = 0
loop: t += step
      q0 = Quad(p0,p1,p2,t); q1 = Quad(p1,p2,p3,t); pt = (q1 - q0) * clamp01(t) + q0
      dst += d(prev, pt)
      while dst >= spacing:
          over = dst - spacing; dst = over (dst -= spacing)
          n = (prev - pt).normalized            // Unity: mag > 1e-5 ? v / mag : 0
          np = n * over + pt; add (i, np); prev = np
      prev = pt
      if t > 1: return
```
`EvaluateQuadratic @0x181459770`: a = (p1-p0)*c+p0, b = (p2-p1)*c+p1, (b-a)*c+a with c = clamp01(t)
(Vector3.Lerp, component-wise `(b - a) * t + a`).
(Ghidra prints `d23 + d12 + d01`; the machine code adds d12 + d01 first.) divs = (int)Math.Ceiling
((double)est) (@0x181459e78); step = 1.0f / (float)divs.

`GetPointInfo @0x18145a570` (points -> PointInfo[]):
- `counts[i] = points.Count(p => p.seg == i)` for i in 0..nodes.Length.
- each point: PointInfo{point = Vector3.ToSimulationSpace(pos, true, 60) (= (x, y_sim, 0) for
  y = 0), rotation 0, distance 0, bloonScale 1, moabScale 1, invulnerable false, speed 1,
  disablePathTargeting false}; with nodes (paths, not areas) ->
  `GetInterpolatedPointInfo @0x18145a2b0`:
  - node = nodes[seg]: moabsInvulnerable = node.invulMoabs, bloonsInvulnerable = node.invulBloons,
    moabScale = node.scaleMoabsState, bloonScale = node.scaleBloonsState,
    bloonSpeedMultiplier = node.speedScaleState;
  - k = index of the first point equal to this one (seg, x, y, z) counted within its segment
    (`FindIndexWithinSegment @0x181459900`), n = counts[seg] (default 1);
  - if nodes[seg + 1] exists: moabScale += (next.moab - cur.moab) / n * k, bloonScale and speed
    likewise (`((next - cur) / (float)n) * (float)k + v`).
- Distances, rotations, spawn and leak come later in the ordinary Path init (as for scene maps).

PathNode fields (ContentBrowser.PathNode): position, leftTangent, rightTangent (Vector3),
isExitNode, *NodeState ints, invulMoabs (+0x4c), invulBloons (+0x4d), scaleMoabsState (+0x50),
scaleBloonsState (+0x54), speedScaleState (+0x58). isExitNode is not read by the sim builders above
(editor-only so far).

Towers off the path: `Map.CanPlace @0x181290f00` (after IsPointOnMap and the height test, before
the area-type loop) returns false when `Map.IsPointOnCustomPath(p, tower radius) @0x18129ba10`:
for each path whose def.isCustomPath, `PathManager.GetPathSegmentsInRange(p, customPathWidth +
radius, cantTargetBloon = true, ...) @0x1812ab0a0` over every path (not hidden-and-inactive) is
non-empty. `Path.IsSegmentInRange @0x1812af0a0`: skip if !canTargetSegment, both invulnerable
flags, or bloonsInvulnerable (arg4); else in range if Constants.worldWidth <= range or
DistanceSquared(segment point, p) < range^2 (strict). So the widest custom path decides, and
towers can stand on bloon-invulnerable stretches. No track AreaModel is made for custom paths.

Spawn / leak: the Path ctor @0x1812affd0 sets spawnDist = leakDist = -1; CalcPointInfo
@0x1812aca50 sets them only where a point equals spawnPoint / leakPoint (Vector3.invalid never
does); `Path.InitEntryExits @0x1812ae4f0` (58.2) then, with no entry router and spawnDist still
-1, takes the first pointInfos step Path.IsPointOnMap holds (leakDist likewise, the last): what
Game::path_ends does for paths without dumped ends.

Multi-path maps: `pathEnabledSequence` is a bool[] (one per round slot). `GeneratePathPatternModel
@0x1814a8930`: HasPathPattern = any path's sequence contains false (@0x1814b4010); for r in
0..MapEditorSettingsData.totalPathPatternSequences, each path i in document order with r < len and
seq[r] adds "EditorPath{i+1}", the slot's count goes in lengths. `GetIsPathSequenceValid
@0x1816293c0`: no pattern, or no slot empty and the sequence not empty. `MapLoader.GatherMapBloonPathSpawners
@0x18180f340`: with a valid pattern (not editing) the forward and reverse splitters are
AlternateRoundMultiPathSplitterModel(paths = sequence, groupPaths = lengths) (group = round % groups,
path = group[emissionIndex % count]: SpawnRoute::Multi); else "spawnerDefault". RustTD6:
`custom_maps::spawner_json` (the forward one; the reverse splitter isn't modelled, as for scene maps).

Per-point bloonScale / moabScale are display only: `Bloon.Process @0x1812f42b0` /
`UpdatePositionAlongTrack @0x1812f5a30` set trackScale (moabScale for MOAB-class) from
`DistanceToExtraPointInfoBloon @0x1812ad2a0` (lerp between points) into the transform scale
(globalBloonScale * trackScale * baseScale); the collision radius (+0x150) stays BloonModel.radius
(Initialise @0x1812f2300). Speed: trackSpeedMultiplier from the same lerp, used by next frame's
get_TotalSpeedFrames (the clone's speeds table).

## Areas

`Map.CreateMap @0x1812933d0` (sim):
1. Scene areas (MapModel.areas) first; `nextFreeAreaID = last.id + 1`.
2. For each `customMapDataModel.areas` (in document order): `GetAreaModel()`, id = nextFreeAreaID++;
   if `isBlocker` and no blocker circles: `blockerCircles = Polygon.FillPolygon(polygon, 2.0)`,
   `blockers.Add(Map.CreateBlockerModel(area))` (`@0x181292d90`).
3. `Map.GatherCustomMapRemovables @0x1812970d0` (removable props).
4. Props already in the factory: `PropBase.OnAddAreas(true)` (none at game start, see below).
5. `models.RemoveAll(<CreateMap>b__37_0 @0x1812a2b80 = AreaModel.isDisabled)`; Area entities
   from the models, then appended to `map.areas` from the last model down with
   `Area.oo (+0xa0) = Count - i`; then `map.areas.Sort(<CreateMap>b__37_1 @0x1812a2ba0)`:
   height descending, equal heights by `oo` ascending (all distinct: the sort order is fixed).
   Model list [base, area 1 .. area n]: area n gets oo 1, the base (height 0) oo n+1, so it sorts
   after every custom area.
- The same sequence is inlined in `Map.Initialise @0x181294200`, which runs from
  `Simulation.InitialiseMap @0x180bf3f20` (factory creates the map). Props are created later:
  `PropManager.OnInitialised @0x18127ffa0 -> CreateProps`, and `PropBase.OnAddAreas` needs
  `Sim.map` (it calls `Map.TakeNextFreeAreaID` on it). So at game start each prop's areas come
  from the prop factory's `OnPlace @0x18127b910 -> OnAddAreas(!propModel.dontDestroyTowers)`
  -> `Map.CreatePropArea @0x181294c80 -> Map.InsertArea @0x18129b340` (List.Insert before the
  first area whose height <= the new one, else Add), in document prop order, after the sort.
  Area.oo isn't set for them (Area ctor/Initialise don't write it).

`MapEditorAreaDataModel.GetAreaModel @0x18144baf0`:
- `isBlocker = areaType == 3 (unplaceable) && !isTowerPlacementBlockingOnly`.
- name `"CustomArea_Layer-{layerInWorldIndex}"`.
- polygon: `CalculateEvenlySpacedPoints(nodes, closed=false, resolution=0.5, spacing=2.0)` ->
  `GetPointInfo(points, null)` -> `.point` as Vector2 -> `Polygon`.
- height = isBlocker ? 100 : layerInWorldIndex / 100.
- type = areaType; customAreaCategoryLayerId = categoryLayerId; no holes.

`AreaType`: track 0, water 1, land 2, unplaceable 3.

`Polygon.FillPolygon(poly, step) @0x181260690` (blocker circles for a custom blocker area):
- grid y = min.y + step, ... while y <= max.y - step; x = min.x + step ... while x <= max.x - step
  (only if both extents >= 2 step);
- candidate when `IsPointInside` and `d2 = DistanceSquared(FindClosestPointOnEdge, p) > step^2`:
  circle (x, y, r = sqrt(d2));
- `List.Sort((a, b) => b.radius.CompareTo(a.radius))` (`<FillPolygon>b__23_0 @0x18126e650`):
  radius descending, .NET's unstable introsort (ties keep the ArraySortHelper order);
- greedy: accept c if the list is empty or `c.r >= last.r * 0.5`, and for every accepted a:
  `DistanceSquared(a, c) >= c.r^2 * 0.2 + a.r^2`.

Base area: `MapLoader.GatherMapBaseArea @0x18180ee00`: the world rectangle (Constants.worldXMin..,
Y) with type = `MapEditorBaseMapTextureData.baseAreaType` of `baseMapTextureId` (else the scene's
BaseArea, else land 2).

## Props

- `PropManager.CreateProps @0x18127efe0`: every customMapDataModel prop whose
  `disablePlacementOnLoad` is false (or always in the editor mode check at GameModel+0x88) ->
  `CreatePropFromCustomModelData @0x18127eeb0`: propModel.isAnimatorDisabledByDefault =
  !isAnimatorEnabled; propModel.isSightAndPlacementBlockingDisabled = the document's flag; created
  at sim (pos.x, -pos.z), with positionalData (rotation Euler, scale, heightOffset) and groupLayer.
- `PropBase.OnAddAreas @0x18127ab40`: for each propModel.areas AreaModel (from
  `MapEditorProp.bakedAreas`, `BakedPropArea.ToModel @0x181626700`): clone, id =
  `Map.TakeNextFreeAreaID`, name = uniqueId + "_" + i, renderHeightOffset = pd.heightOffset,
  `Polygon.Move` by the prop position (holes too), rotation, `Polygon.Scale` by pd.scale (height
  scaled unless type 3), blocker circles moved/scaled or `FillPolygon` again. Skipped when
  propModel.areas is null or AreAreaBlockersDisabled (`PropBase.Initialise @0x181279c40`:
  propModel.isSightAndPlacementBlockingDisabled, +0xd1). Line by line, per area i (pos = the
  prop's sim position, the first two floats of its Vector3):
  1. clone; id = TakeNextFreeAreaID; name; renderHeightOffset = pd.heightOffset (+0x2c);
  2. `Polygon.Move(polygon, pos)` (p + pos, bounds recomputed); every hole `Move` too;
  3. blocker circles (Vector3 centre + radius): (x + pos.x, y + pos.y, z + 0), radius kept;
  4. if pd.scale (+0x28) != 1: `Polygon.Scale(polygon, pos, s)` (`@0x1812629c0`: v = p - pivot,
     p = pivot + ((v / |v|) * |v|) * s; holes not scaled), height *= s unless type 3, circles =
     `FillPolygon(polygon, 2)`;
  5. angle = rotation3D.z * 0.017453292 * -1 (rotation3D = positionalData.rotation:
     `SetTransform @0x18127c930 -> SetRotation`; localScale = scale * Vector3.one);
  6. every circle centre `Vector2.RotateAroundPoint(c, pos, angle)` (`@0x1812857c0`: turns by
     -angle: ((dx cos - dy sin) + o.x, (dy cos + dx sin) + o.y));
  7. `Map.CreatePropArea(area, flag)` (InsertArea; a blocker with circles gets
     CreateBlockerModel + CreateBlockers); then `Area.RotateAroundPivot(area, pos, angle, true)`
     -> `Polygon.Rotate @0x181262880` (the polygon only: holes stay unrotated).
  Then OnAreasChanged and Map.BlockersChanged.
- The PropModel list lives in `GameData.mapEditorData` (`Assets/Data/GameData.asset`, a
  `MapEditorData` MonoBehaviour): `mapEditorProps` (504 MapEditorProp: id, asset guidRef (prefab),
  sprite, propSetType, bakedAreas [BakedPropArea: polygon, holes, height, type, isBlocker,
  blockerCircles, ...], behaviors), `stampTextureData` (77: id, texture), `areaTextureData` (25: id,
  spriteShape, areaType, isTowerPlacementBlockingOnly, isRemoveableArea), `mapTextureData` (14: id,
  material, baseAreaType), `trackTextureData` (26: id, spriteShape). Ids: props 3xxxx, areas 4xxxx,
  terrains 5xxxx, stamps 6xxxx, tracks 7xxxx (10xxx: ambient FX props).

## Pre-placed towers and powers (TowerData / PowerData)

Decompiled 2026-12-10 (58.2 live addresses; research/dumps/decomp/PropManager). Not in RustTD6
yet (custom_maps.rs parses `TowerData` / `PowerData` as raw values and drops them); none of the
5 documents on disk has any, and no recording covers them.
- `PropManager.OnInitialised @0x18127ffa0` (not an editor mode): `CreateProps(0, 0)`, then
  `CreateTowers(0, loadedFromSave)`, then `CreatePowers(loadedFromSave)`, so towers go on after
  every prop area exists.
- `CreateTowers @0x18127f5b0`: runs unless the game is loaded from a save (GameModel+0xe9 false
  forces it); for each customMapDataModel.towers[i] (outside the editor only when
  `disablePlacementOnLoad` (+0x67) is false) `CreateTowerFromCustomModelData(t, i, flag)`; then
  for each powers[i] with a position, `PowerManager.Activate(pos, powerModel, -1)`.
- `CreateTowerFromCustomModelData @0x18127f170` (MapEditorTowerDataModel fields: towerModel 0x30,
  positionalData 0x38, isHero 0x40, maxHeroLevel 0x44, currentHeroLevel 0x48,
  path1..3NumBlockedTiers 0x4c..0x54, currPath1..3Tier 0x58..0x60, isNotSelectable 0x64,
  isNotUpgradable 0x65, isNotSellable 0x66, disablePlacementOnLoad 0x67, disableAttacking 0x68,
  disableAbilities 0x69, targetType 0x70, lockTargetTypeSwitching 0x78, frontierId 0x7c):
  area = Map.GetAreaAtPoint(pos.x, -pos.z); height = area.GetTerrainHeight + positionalData+0x2c
  (heightOffset); model = GameModel.GetTower(baseId, currPath1..3Tier) or, for a hero,
  GetHeroWithNameAndLevel(baseId, currentHeroLevel); `TowerManager.CreateTower(model, (x, -z,
  height), owner -1, areaId, ObjectId.Invalid, ..., frontierId > 0 ? it : -1)`; outside the
  editor: `SetIsNotUpgradable(isNotUpgradable, blocked tiers 1..3)`, `set_IsSellingBlocked`,
  `SetSelectionBlocked`, `SetAttackingDisabled(true)` if disableAttacking,
  `set_AreAbilitiesDisabled(true)` if disableAbilities; a set targetType string ->
  `SetTargetType(new TargetType(it))`; `set_LockTargetTypeSwitching`; `CustomMapTowerIndexId = i`.

## What community maps use (survey 2026-12-10)

The 25 most-liked maps (data.ninjakiwi.com/btd6/maps/filter/mostLiked, documents from the CDN)
use only paths (1-5, 11 with pathEnabledSequence, 33 of 51 with the hidden texture 70014), areas
(types 1 / 2 / 3), props and stamps: none has TowerData, PowerData or MapEditorLayerBehaviors, and
every prop id is in map_editor.json. A path's `sharpCorners` doesn't reach the sim
(`MapEditorPathData.Def @0x1814a7d50` copies nodes, layer and pathWidth only). Prop behaviors:
GameData's MapEditorProp.behaviors are empty for all 504 props; the asset_library prop prefabs (20)
carry MapProp / PropAnimationController / AnimationProperties only (no
Simulation.Props.DisableTowersInRange); the 89 in the asset_references bundle are unscanned
(UnityPy MemoryError). So the sim side covers these maps; what is left is display (corner sprites
and borders) and the unused pre-placed towers / powers above.

## Rendering (Unity side, no sim effect)

`CustomMapManagers` / `CustomMapRender` / `MapEditorSceneController` draw: the base terrain
material, area fills (SpriteShape per areaTextureId, `layer`/`orderInLayer`), track sprites
(SpriteShape per textureId, width), stamps (sprite at position, Y rotation, scale, `stampLayer`,
`layer`, `orderInLayer`), props (prefab at the Unity position, Euler rotation, scale). OPEN: the
SpriteShape fill/edge generation details.

## Challenges

`DailyChallengeModel.ApplyDCToGameModel @0x1813d9d50`: when the challenge's customMapModel
(+0xb0) is set, it fills GameModel.customMapDataModel the same way (props, towers, powers, stamps,
paths with index from 1, areas with index from 1, layer behaviors). So a community challenge on a
custom map carries the whole map document; DailyChallengeData also lists mapEditor*Assets,
baseMapTextureId and musicTrack.

Community challenges on a custom map (checked 2026-12-09 on ZFVOHRP): the Open Data body
(`data.ninjakiwi.com/btd6/challenges/challenge/<id>`) says `map: "BaseEditorMap"` and has no
geometry. The CDN challenge document (`static-api.nkstatic.com/appdocs/11/es/challenges/<id>`,
Base64 zlib JSON) has `references: [{type, id, groupId, excludedAssets}]` with type = the ES index
(2 map: ZFVOHRM, 3 mod: ZFVOFXK) and `prePlacedAssets` (a CustomMapModel: pre-placed towers,
props, ...; empty there). RustTD6: `community_index` fetch -> `custom_maps::resolve_challenge`
(CDN challenge doc, then the referenced map, a second apart) sets `_custom_map` / `_mods`;
`plan` maps BaseEditorMap to `custommap-<code>`. OPEN: the game's own loader of references
(where customMapModel gets the referenced map), prePlacedAssets, applying the referenced mods.

## Status in RustTD6

- Setup step `map_editor` (tools/extract_all.py): `tools/assets/export_map_editor.py` writes
  local_extracted/map_editor/map_editor.json (504 props with prefab path and baked areas, 77 stamps,
  25 area / 14 terrain / 26 track textures with SpriteShape fill, edge and corner sprites) and
  map_editor/textures/*.png (+ sprites.json: rect, pivot, ppu, border); GUIDs resolved through
  catalog.bin. `export_map_editor_models.py` exports the prop prefabs to models/map_editor/<name>
  and the ambient props (propSetType 3) to effects/<name>. Not in the hosted data pack yet.
- Sim: `renderer/src/custom_maps.rs` builds data::MapData from a document: paths (SplineUtils,
  PointInfo speeds / invulnerability), document areas (FillPolygon blockers, the CreateMap sort),
  prop areas (OnAddAreas transform, InsertArea) and the base area type; Game::can_place has
  Map.IsPointOnCustomPath (MapPath.custom_width). Map key
  `custommap-<code>` loads `<install>/maps_btd6_community/<CODE>.json` (NK's Base64 body or the
  unpacked JSON) with local_extracted/map_editor/map_editor.json (main.rs load path).
- OPEN: the bloons' display scale per point (render only), the scene
  areas of the custom-map scene besides the base (assumed none), Path.Init's distance sum
  (HYPOTHESIS P-CMDISTS), rendering (terrain, SpriteShapes, stamps, props).
- Geometry check: SimRecorder (branch claude/recorder-features-592163, d0774f99) plays a scenario's
  `custom_map` through PlayerContentManager.DownloadContentData + SetupMapEditorPlayMode and dumps
  UserData/SimRecorder/CustomMap_<CODE>.map; `RRBTD6_CUSTOM_MAP_DOC=<doc> RRBTD6_CUSTOM_MAP_DUMP=<dump>
  cargo test -p btd6-game real_document_matches_dump` compares every path point and area.
- Recorded 2026-12-09 (research/dumps/recordings/custom_maps): CustomMap_ZMYWROV.map's path (2428
  points) and document areas match bit for bit; the recording's 262 areas (props included) match in
  order, height, outline; custommap_zmywrov_dart_010 MATCHes. bomb_040 started on Easy's last round
  (victory 4 s in, the towers never fired): replaced by custommap_zmywrov_bomb_030, which MATCHes (5400 frames, Bomb-200 + Dart-200).
  The dumps of ZFMCVXR (2 paths, pattern), ZFUYDAD (blockers), ZFGTGVP (water), ZMLHHVA (5 paths) and
  a second ZMYWROV one match too: every path point, every area (type, height, outline). SimRecorder
  writes the dump before or after the props are placed (CustomMap_ZMYWROV_r2.map and ZFMCVXR's
  hold the prop areas, hence the size difference); the test compares with the list the dump has.
  Recordings (2026-12-09): custommap_zfmcvxr_dart_015 (pattern spawner) and custommap_zmlhhva_dart_020
  (5 paths) MATCH; the recordings' AA area lists (props included) equal ours for ZFUYDAD (350) and
  ZFGTGVP (143). custommap_zfuydad_dart_bomb_020 / custommap_zfgtgvp_sub_dart_020 were first recorded
  with the start towers placed before the props; each prop area's Map.CreatePropArea(area, true)
  @0x181294c80 runs FindAndDestroyTowersIfInInvalidLocations (@0x180f56d30: towers Map.CanPlace now
  refuses are sold) before Area.RotateAroundPivot turns the outline, so the game sold the Bomb and the
  Sub (a 3.87-high land prop area 4.24 from the Sub unrotated, inside its 0.75 x 7 circle). The harness
  modelled that (P-CMPROPSELL) until SimRecorder placed towers 1 s after PropManager.CreateProps; the
  re-recordings (2026-12-09; old ones in recordings/_old_props) keep both towers and MATCH with the
  rule removed. P-WATERCLEAR (water towers given land's area-crossing test, from the old Sub sale)
  was removed too: the re-recordings match without it and it refused valid Logs river spots
  (beast_tests::favored_trades_buff_icon). OPEN: Map.CanPlace's water path (@0x181290f00) for a
  water tower whose circle crosses a raised area.
- Exactness needs recordings of the real game on custom maps (scenarios in tools/mod/scenarios,
  see recording-rules.md).
