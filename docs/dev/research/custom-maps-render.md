# Custom maps: how the game draws a Map Editor document in play (BTD6 58.2)

Companion to `custom-maps.md` (sim side). Read from the 58.2 decompile
(`research/dumps/decomp/<Type>/<Method>@<va>.c`), the `BaseEditorMap` scene bundle
(`map_baseeditormap_scenes_all_82bd…bundle`), the map editor prefabs in the asset_references bundle
(`Assets/Maps/AssetBundleMaps/GraphicsLibrary/MapEditor/EditorArea|EditorPath.prefab`,
`Assets/Maps/BaseEditorMap/StampPrefab.prefab`) and `GameData.mapEditorData`. Unity 6000.3.28f1.

## 0. Overview: play mode bakes the whole 2D map into one texture

`CustomMapManagers.RerenderMap` (`<RerenderMap>d__9.MoveNext @0x180e7f500`) calls
`MapEditorSceneController.SetupScene(true)` then `CustomMapManagers.Draw(..., bake =
!ReadonlyInGameData.IsEditingMapMode)`. `<DrawInternal>d__12.MoveNext @0x180e7c330`, in order:
1. `DestroyStamps`; if flags & 1: `LoadMapTexture` (base terrain material, section 1);
2. `DrawPathAndAreaTasks` (`<…>d__13 @0x180e7c940`: `CustomPathsManager.LoadPaths`,
   `CustomAreasManager.LoadAreas`) and `Task.WhenAll`;
3. if flags & 0x80: `LoadStamps`;
4. if flags & 0x100: wait a frame; if bake: `SwitchChildLayerMasks(true)` (@0x180e8f6f0: every
   Renderer under Environment gets the bake layer, static +0x24 of the layer-constants class),
   `Bake(true)`, `SwitchChildLayerMasks(false)`.

`MapEditorSceneController.Bake @0x180e8bc70` (only when the terrain renderer exists):
- b = `baseTerrainMesh.bounds` (StandardTerrain, section 1: centre (0,0,0), size 384.7958 x 238.1416).
- aspect = size.x / size.z (= 1.615838); width = 4096 (2048 when `DeviceScaleCheck.DeviceScale != 0`;
  `Screen.height * aspect` when a folded bool getter, shown as `Point2DList.get_IsReadOnly`, is true:
  OPEN which property; PC = 4096 assumed). height = (int)(width / aspect) (= 2534).
- `TakeSnapshot @0x180e8f830`: `new RenderTexture(w, h, 0)`; temporary Camera: orthographic,
  clearFlags SolidColor, background (0,0,0,0), position = b.center + Vector3.up * 10, rotation
  Euler(90°,0,0) (looks down -Y; image top = world +z = sim -y), orthographicSize = size.z * 0.5,
  aspect as above, cullingMask = 1 << bakeLayer; `Camera.Render()` once, camera destroyed.
- New GameObject under Environment at b.center, localRotation Euler(90°,0,0), MeshFilter =
  `CreateQuad @0x180e8c470` (args lost by Ghidra; inferred (size.x, size.z)): vertices
  (-w/2,-h/2,0) (-w/2,h/2,0) (w/2,-h/2,0) (w/2,h/2,0), uv (0,0) (0,1) (1,0) (1,1), normals
  -Vector3.forward, 2 triangles. Material = `new Material(terrain.sharedMaterial)` with
  mainTexture = the snapshot. So the baked image maps 1:1 onto the terrain rectangle.
- Then the terrain GameObject is destroyed and all children of the Paths, Areas and Stamps
  containers are destroyed. Play mode draws only that quad (plus props, section 5).
- Rebakes: `OnAreasChangedRedrawTriggered @0x180e4b7f0` and `OnRemovableSoldTriggeredRerender
  @0x180e4b8c0` -> RerenderMap (options 0x193): areas/stamps linked to a sold removable leave the
  picture; hidden paths/areas are never drawn (section 8).

Constants: 0.5 @0x1843efc28, 10.0 @0x1843efc40, pi/2 = 0x3fc90fdb.

## 1. Base terrain

- Scene `Assets/Maps/BaseEditorMap/BaseEditorMap.unity`: Map / Environment / StandardTerrain
  (identity transform at the origin) with MeshRenderer + MeshFilter `HalfSizeTerrain`
  (map_asset_isolation bundle, path id 2421842389683736744): 4 vertices, y = 0,
  x = ±192.397888, z = ±119.070801; UV x: -192.4 -> u 0.00222325, +192.4 -> u 0.9949044;
  z: -119.07 -> v 0.00118302, +119.07 -> v 0.99603623 (UnityPy OBJ export mirrors x; un-mirrored here).
  Also Data/BaseArea (type 2) and the Map MB (map border 8, colour (0,0,0,0.5)).
- `SetupScene @0x180e8ef40`: environmentLayer = sibling "Environment"; baseTerrainMesh = the
  Renderer of the Environment child whose name contains a string (StandardTerrain).
- `<LoadMapTexture>d__41 @0x180e947e0`: `MapEditorData.TryGetMapEditorBaseMapTextureData(
  baseMapTextureId)` -> `SetBaseTexture` (`<…>d__39 @0x180eaf890`: BaseMapTextureId = id; material
  addressable valid -> `SetBaseMaterial` (`d__40 @0x180eaf420`: loads it, `Renderer.SetMaterial` on
  the terrain); +0x88 of the model is written to a component on Environment (OPEN, probably not visual).
- Materials `MapEditor/Terrains/TerrainTexture<N>.mat` (14, ids 50000-50013): shader
  `NinjaKiwi/BTD6/UnlitWithDiffuse`, queue 1987, _Color white, _MainTex scale (1,1) offset (0,0),
  _SrcBlend 1, _DstBlend 10, _ZWrite 0, _Mode 3. Textures 4096 x 2048, bilinear, wrap Repeat,
  no mips. So: one texture stretched over the 384.8 x 238.1 quad with the UVs above, no tint.

## 2. Areas (AreaData)

- Prefab `EditorArea.prefab`: root (MapEditorArea MB) + child "SpriteShape": localPosition
  (0, 0.01, 0), localRotation (-0.7071068, 0, 0, 0.7071068) = Rx(-90°), so spline local (x, y, 0)
  -> world (x, 0.01, -y) = sim (x, y). Containers ("Areas", "Paths", "Props", "Stamps") are new
  GameObjects at the origin under Environment (`FindOrCreateNewObjectContainer @0x180e8ce00`).
- SpriteShapeRenderer: material `Sprites-Default` (builtin, shader Sprites/Default), colour white,
  sorting layer 0.
- SpriteShapeController (prefab values, never changed by code): m_IsOpenEnded 0 (closed),
  m_FillPixelPerUnit 10.8, m_StretchTiling 1, m_SplineDetail 16, m_AdaptiveUV 1, m_StretchUV 0,
  m_WorldSpaceUV 0, m_CornerAngleThreshold 90, m_UTess2D 0, m_EnableTangents 0, m_Creator null,
  m_Modifiers empty, m_BoundsScale 2. Prefab spline: 4 points (mode 1, height 1, spriteIndex 0,
  corner 1).
- `<LoadData>d__28 @0x180e92df0`: removes prefab points beyond the node count;
  InSmoothCornersMode = !sharpCorners (`MapEditorSplineData.sharpCorners` +0x24; absent = false);
  one control node per document node; then `SetWorldSortingOrder(orderInLayer)` (vcall 0x3a8).
- `SetTexture` (`d__31 @0x180e96b00`) -> `SetSpriteShape` (`d__32 @0x180e963a0`: controller.
  m_SpriteShape = areaTextureData.spriteShape) -> `Draw`.
- `MapEditorArea.Draw @0x180e82e70`, per node i: position = node.position (x, y, 0) via
  `TrySetSplinePosition` (i < count) or `Spline.InsertPointAt`; `SetTangentMode(i, smooth ? 1
  Continuous : 0 Linear)`; `Spline.SetCornerMode(i, smooth ? 1 Automatic : 2 Stretched)` (by
  reflection); `SetLeftTangent(i, node.leftTangent)`, `SetRightTangent(i, node.rightTangent)`
  (document values used as-is, spline-local). Height stays 1.0 (prefab / InsertPointAt default).
- `TrySetSplinePosition @0x180ea07a0`: skips the move (returns false) when the new position is
  within KEpsilon (+0xa0) of ANY current point (edge case: a prefab point keeps its place).
- Sorting: `MapEditorSpriteShapeController.SetWorldSortingOrder @0x180ea0680` =
  `Renderer.sortingOrder = orderInLayer` (document `layer` = orderInLayer / 1000, informational).
- SpriteShape assets (`MapEditor/Areas/*.asset`, exported in map_editor.json): one angle range
  -180..180 with one edge sprite, 8 corner sprites, useSpriteBorders true, fillOffset 0 (0.5 for
  LandArea1). Fill textures 512 x 512, bilinear, wrap Repeat, no mips; edge sprites ppu 10.8
  (e.g. LandEdge1 512 x 64, border L40 R36), corner sprites 128 x 128 ppu 10.8, wrap Clamp.

## 3. Paths (PathData)

- Prefab `EditorPath.prefab`: same child transform (y 0.01, Rx(-90°)) and renderer as areas.
  Controller differences: m_IsOpenEnded 1 (open: edge strip only, no fill), m_CornerAngleThreshold
  17.6; the rest as areas (ppu 10.8, detail 16, adaptiveUV 1, stretchUV 0, worldSpaceUV 0).
- `<LoadData>d__80 @0x180e93890`: SetWorldSortingOrder(orderInLayer); nodes up to the first
  `isExitNode` become control nodes; the exit node goes through `FindClosestUnusedOffscreenNode`
  / `ConnectExitNodeToSpline @0x180e87e40` (standby exit node object; exact spline effect OPEN,
  HYPOTHESIS: it ends the spline at the exit node position); then `SetSplineWidth(pathWidth)`.
- `MapEditorPath.Draw @0x180e88370`: per node position / `SetTangentMode(i, 1)` (always
  Continuous) / left & right tangents; corner mode not set (prefab / InsertPointAt: Automatic).
  Then every point's height = table[pathWidth] (`SetPathWidth @0x180e8a160`, `SetSplineWidth
  @0x180e8a2a0`): 0 -> 0, 1 -> 0.75 (@0x1843eff60), 2 -> 1.0 (@0x1843efc30), 3 -> 1.25
  (@0x1843f0014), else 2.0 (@0x1843efc3c). pathWidth is the document int (missing = 1).
- Track SpriteShapes (`MapEditor/Tracks/*.asset`, 70000-70025): one edge sprite -180..180, all 8
  corners = "Sprite Shape Corner" (128 x 128 at ppu 256 = 0.5 units). Edge sprites 512 x 256,
  ppu 10.8 (47.41 x 23.70 units; drawn height = 23.70 * spline height), bilinear, wrap Clamp,
  border 0. 70014 PathTileHidden is an ordinary sprite, but paths using it are skipped in play
  (section 8).

## 4. Stamps (StampData)

- `LoadStamps` (`d__42 @0x180eac6f0`) -> `LoadStamp` (`d__50 @0x180e94a60`): stamp layer by
  stampLayer (`GetOrderInLayer @0x180e8cf80` / `AddStampLayer @0x180e8b460`: instantiate the
  "StampLayer" container, world y 0.1 (`SetupScene`), under Stamps), then
  `ResourceLoader.InstantiateAsync(mapEditorData.stampPrefab, layer)` -> `StampDisplay.LoadData`.
- `StampPrefab.prefab`: SpriteRenderer, material Sprites-Default, colour white, drawMode Simple.
- `StampDisplay.<LoadData>d__6 @0x180eaad90`: sortingOrder = orderInLayer;
  localPosition = (pos.x, 0.1 (@0x1843efd00), -pos.y); localRotation = Euler(90°, rot.y, rot.z)
  (degrees * 0.017453292, Unity ZXY order); sprite = stamp texture (sprite ppu 10.8, e.g. 256 x 256
  = 23.70 units, pivot centre, wrap Clamp). positionalData.scale is NOT applied (scale 1).
  World height of a stamp = 0.1 + 0.1 = 0.2.

## 5. Props

Props are sim props (`PropManager.CreatePropFromCustomModelData @0x18127eeb0`), drawn by the
normal display system in 3D above the baked quad, never baked: position sim (x, -z), heightOffset
passed to the create call (`PropBase.SetHeight @0x18127bfa0` writes it to the display node height),
`PropBase.SetTransform @0x18127c930`: display scale = pd.scale * (1,1,1); `SetRotation
@0x18127c0a0`: Quaternion.Euler(rotation x, y, z in degrees). HYPOTHESIS: displayed height =
heightOffset (positionalData.position.y unused).

## 6. Scene frame, draw order

- All 2D items lie on the ground plane: world (x, h, -y) for sim (x, y); 1 world unit = 1 sim unit.
  Heights: terrain 0, areas/paths 0.01, stamps 0.2.
- Bake camera draws terrain first (queue 1987, opaque range), then the Sprites/Default renderers
  (transparent queue) sorted by sortingLayer (all 0), sortingOrder (= orderInLayer for areas,
  paths and stamps alike), then distance to the camera (higher = later). Blend Sprites/Default
  (premultiplied: rgb *= a, One OneMinusSrcAlpha).
- The baked texture (4096 x 2534, ~10.64 px/unit) is shown with the terrain shader.

## 7. SpriteShape generator

Stock Unity 2D SpriteShape (`UnityEngine.U2D.SpriteShapeController` / `SpriteShapeGenerator`
(Burst job, `UTessellator` + `Unity.SpriteShape.External.LibTessDotNet`), shadow fields present ->
package 10+; Unity 6000.3 ships 13.x). No NK subclass or custom creator/modifier: NK code only calls
the public `Spline` API (InsertPointAt, SetPosition, SetTangentMode, SetCornerMode,
Set{Left,Right}Tangent, SetHeight, RemovePointAt) and sets m_SpriteShape. Options used:
closed (areas, fill + edges) / open (paths, edges only); fillPixelsPerUnit 10.8; stretchTiling 1;
splineDetail 16; adaptiveUV on; stretchUV off; worldSpaceUV off; UTess2D off (LibTess fill);
cornerAngleThreshold 90 (areas) / 17.6 (paths); tangent modes Continuous / Linear; corner modes
Automatic / Stretched; one angle range, one edge sprite per shape (spriteIndex 0); spriteBorders
on for areas and tracks 70000-70002; fillOffset 0 or 0.5; heights 1 (areas) / 0-2 (paths).

## 8. Play-mode options (what is left out of the bake)

`CustomMapRender/Options` is a [Flags] enum (metadata field defaults, compressed ints): None 0,
DrawBaseTexture 1, DrawPaths 2, DrawHiddenPaths 4, HighlightPaths 8, DrawAreas 0x10,
DrawHiddenAreas 0x20, DrawProps 0x40, DrawStamps 0x80, Bake 0x100. `CustomMapRender` has no
methods: its five members are consts (metadata defaults):
- kOptsForSim = 0x1 (base only); kOptsForThumb = 0xd3 (base, paths, areas, props, stamps);
- kOptsForEdit = 0xf7 (adds DrawHiddenPaths, DrawHiddenAreas; no bake);
- kOptsForPlay = 0x1d3 (base, paths, areas, props, stamps, bake);
- kOptsForPlayRerenderOnRemovableSold = 0x193 (as play without DrawProps).

`InGame.GetCustomMapRenderOptions(forceRenderOptionsForPlay) @0x180dd2470` returns 0xf7 when not
forced and an editing check (`func 0x1813aca20` on InGame.instance+0x14) is true, else 0x1d3; it
clears Bake (& ~0x100) when a static object's +0x78 is non-null (OPEN which). Rebakes
(`<OnAreasChangedRedrawTriggered>d__20 @0x180e7da90`, `<OnRemovableSoldTriggeredRerender>d__21
@0x180e7e050`) call RerenderMap with 0x193.

`<DrawPathAndAreaTasks>d__13.MoveNext @0x180e7c940` (flags at +0x24):
- paths: (f & 6) == 6 -> LoadPaths(all); else f & 2 -> LoadPaths(Where(IsNotHidden)); else f & 4 ->
  LoadPaths(Where(IsHidden)); then if f & 8 -> LoadPaths(all, spriteShapeOverride =
  MapEditorData.hiddenRevealedPathSpriteShape (+0x70)). Every other call passes override null.
- areas: (f & 0x30) == 0x30 -> LoadAreas(all); else 0x10 -> Where(IsNotHidden); else 0x20 ->
  Where(IsHidden); override always null.
- The Where delegates are MethodDefs 75831 `CustomMapManagers.IsNotHidden @0x180e4af30` and 75830
  `IsHidden @0x180e4ace0` (slots 0x185682078 / 0x185681f28 resolved with tools/il2cpp/literal.py
  + metadata); both call the virtual `MapEditorSplineData.get_IsHidden`.
- `MapEditorPathData.get_IsHidden @0x1814a7ed0`: textureId (+0x20) == 0x1117e (70014
  PathTileHidden, = static kHiddenPathTextureId).
- `MapEditorAreaData.get_IsHidden @0x1814a77c0`: area.areaType (+0x28) == 3 (unplaceable) or
  == 5 (removable). Texture id and isTowerPlacementBlockingOnly are not looked at.

So in play (0x1d3) and in thumbnails (0xd3): hidden-texture paths, unplaceable areas and removable
areas are never instantiated, hence not baked; every other path and area (track, water, land, ice,
waterMermonkey, shallowWater) is drawn with its own texture; stamps are drawn (0x80); DrawProps
(0x40) is not tested by DrawInternal / DrawPathAndAreaTasks (props are sim props, section 5).
Matches NK's ZMYWROV preview: path texture 70014 and the TowerBlockingArea1 area (sim dump
`research/dumps/recordings/custom_maps/CustomMap_ZMYWROV.map` area 0: type 3, layer 6) absent,
WaterArea1 (type 1) present.

No per-item renderer.enabled / layer: LoadAreas (`d__22 @0x180e5d9a0`), LoadPaths (`d__15
@0x180e7d310`), MapEditorArea / MapEditorPath have no SetActive / enabled / layer writes; the only
layer change is `SwitchChildLayerMasks @0x180e8f6f0` (all Environment renderers, bake only).

Removable sold (`d__21 @0x180e7e050`): for the sold removable it takes
`RemovableAreaData.GetRemovableLayerIds`, collects the cloned model's areas (CustomMapModel+0x20)
of areaType != 5 whose layer matches, and stamps (+0x40) matched by `<>c__DisplayClass21_0.
<…>b__1 @0x180e80470`, removes them (exact list ops not traced) and rebakes with 0x193. So the
picture loses the areas/stamps linked to the removable; the removable area itself was never drawn.

## Open

- Which flag picks `Screen.height * aspect` for the bake size; the component written from
  base texture data +0x88.
- Exit-node / offscreen connection effect on the drawn path spline.
- GetCustomMapRenderOptions: which static's +0x78 turns the bake off; which check (0x1813aca20)
  selects the edit options.
- Removable sold: exact removal of linked areas/stamps (`d__21`), and `b__21_0 @0x180e80320`
  (LayerData areaType == 3 filter) use.
- Prop display height (heightOffset vs position.y).

## 9. Checked against the game's own bakes (2026-12-09)

SimRecorder saved the play bake of ZFGTGVP, ZFMCVXR, ZFUYDAD, ZMLHHVA and ZMYWROV
(`research/dumps/recordings/CustomMap_<CODE>_bake.png`, ARGB32, top row = texture top,
uvStartsAtTop True). Measured from them:
- Size 2048 x 1267 on the recording PC (the DeviceScale branch of Bake, not 4096).
- Fill textures: 20 texels per world unit (WaterTile1's 512 px repeat every 25.6 units; the
  correlation peaks at 20.0), uv = (x, y) / (texture size / 20) in spline-local units with v up. The
  prefab's m_FillPixelPerUnit 10.8 doesn't give this (OPEN: where the 20 comes from).
- Area edges: the edge sprite's top row lies outside the shape (WaterEdge1's gradient), centred on
  the spline; path edges look right as drawn.
- custom_map_render.rs now differs from them by a mean 1.8-3.9 / 255 per pixel. Left: corner
  sprites, sprite borders, fillOffset, edge tiling phase, the game's slightly softer fill sampling.
