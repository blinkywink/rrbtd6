# Map interactables and animations: BTD6 58.2 vs RustTD6 (audit 2026-12-18)

Read-only audit. Builds on `docs/dev/MAP_FEATURES.md` (sim mechanics, per map) and `docs/dev/VISUALS.md`
(map motion). Sources: `local_extracted/maps/<key>/mechanics.json` + `map.json` "logic" (all 91 maps),
`research/dumps/decomp` (addresses are 58.2), `renderer/src/{map_clicks,map_logic,map_motion,hud}.rs`.
Decompile gap: the Unity-side visual scripts (PlayAnimationAction, PlayAnimationOnClick, PlayEffectOnClick,
PlayAnimationOnRemoveableSold, HideObjectOnRemoveableSold, EnableEventObjects, SwapEventObject, RoundRemoveable,
RemovableToSimulation / RemoveablePropToSimulation, OnProjectileHitTrigger, TowerInAreaTrigger) are NOT in
`research/dumps/decomp`; their fields are in mechanics.json and the clips / controllers in
`local_extracted/maps/map_clips.json` (846 entries), so their exact behaviour needs a decompile first.

## Summary of what the clone does

- **Sim side (works):** removeable purchase (cost, areas, towers sold, events), RegenRemovable, click / click-sequence
  triggers, map events (AfterRound, StartRound, RemoveableSold ...), map weapons / gizmos, area moves. 91 maps scanned.
- **Client side (the gap):** batch 1 (2026-12-18) added the Animator state-machine driver (`map_motion.rs` Driver,
  motion.json "controller", map_props 3 / map_mechanics 23): PlayAnimationAction (map events: Trigger -> SetTrigger
  (triggerLabel); an event caught up at the start -> postTriggerLabel) and PlayAnimationOnClick (wired click handlers)
  now switch states and play their clips' transform tracks; batch 1b (2026-12-18, map_props 4 / map_mechanics 24)
  adds the clips' GameObject m_IsActive / Renderer m_Enabled curves (hide the parts) and material curves (translated
  shaders' properties, plain parts' _Color / _BaseColor tint), and CycleAnimationsAction (logic "CycleAnim"). Still
  missing: PPtr curves (material / sprite swaps, Workshop's PowerCore), RectTransform / ParticleSystem / Animator /
  collider curves, objects inactive in the scene (not exported, so a clip can't show them), PlayAnimationOnRemoveableSold (instantiates an `animationPrefab`, batch 2); no click effects / sounds; no EnableEventObjects / SwapEventObject; obstacle-sold only
  hides parts (`hide_parts`). Taps use a STAND-IN radius (14) because prop colliders aren't exported.
- Stale lines in MAP_FEATURES.md to fix when that doc is next touched: FloodedValley "reveal missing (click)" and
  SulfurSprings / TheCabin "missing (click)": the tap + sequence path is now wired (map_floodedvalley_flood_tw MATCH).

## 1. Per-map inventory

Counts: 74 maps with something interactive or animated (of 91), 167 features. Status tally (54 sim works,
31 partial / wrong, 82 missing). "Sim works" rows can still lack their visuals (said in the cell). Seasonal
`EnableEventObjects` (4 per map: Christmas / Halloween / Easter / Fireworks groups, off by default) is on nearly every
map: cosmetic, live-event driven, not listed per row; status unverified (see batch 5).

| Map | Feature | Decomp source | Gameplay / cosmetic | Our status |
|---|---|---|---|---|
| -ouch | 1 purchasable obstacle(s), cost 1000 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale scripts exported (anim/effect/sound/delay); not looked at yet |
|  | obstacle-sold visuals: hide 1, animation 1, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| adorastemple | AdoraSunGodDarkMap event (shader change) | AdoraSunGodDarkMapTrigger, AdjustShaderAction | cosmetic | missing |
|  | event-driven prop animations (1 PlayAnimationAction; triggers: StartMap x1, AdoraSunGodDarkMap x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| ancientportal | Portals: 2 RegenRemovables + ToggleSplitter exits; click area bomb (EmitProjectile, bloons-popped counter) | RegenRemovable.Remove @1812b0420, ToggleSplitterAction @180f90c00, OnMapLoadedWithActiveRegenRemovableTrigger | gameplay | works (portal_tw MATCH); bomb projectile partial |
|  | event-driven prop animations (16 PlayAnimationAction; triggers: OnMapLoadedWithActiveRegenRemovable x2, Repeatable x2) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| anotherbrick | 2 purchasable obstacle(s), cost 1000 (total 2000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale scripts exported (anim/effect/sound/delay); not looked at yet |
|  | obstacle-sold visuals: hide 2, animation 2, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
|  | 27 tap-reactive props (PlayAnimationOnClick 18, PlayEffectOnClick 9, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
|  | 9 SwapEventObject (event swaps props) | (not decompiled) | cosmetic | missing |
| ascent | 4 tap-reactive props (PlayAnimationOnClick 1, PlayEffectOnClick 3, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| bazaar | 4 purchasable obstacle(s), cost 500 (total 2000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works (worker/anim, effect, sounds, hide delay; obstacle_all_maps 2026-12-18) |
|  | obstacle-sold visuals: hide 4, animation 8, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
|  | 3 tap-reactive props (PlayAnimationOnClick 3, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| blons | 14 tap-reactive props (PlayAnimationOnClick 7, PlayEffectOnClick 7, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| bloodypuddles | 3 purchasable obstacle(s), cost 500/1000 (total 2000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (2 PlayAnimationAction; triggers: RemoveableSold x2) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 1 tap-reactive props (PlayAnimationOnClick 1, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| bloonariusprime | 1 tap-reactive props (PlayAnimationOnClick 1, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| candyfalls | 8 tap-reactive props (PlayAnimationOnClick 8, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| cargo | 2 purchasable obstacle(s), cost 500 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale scripts exported (anim/effect/sound/delay); not looked at yet |
|  | obstacle-sold visuals: hide 2, animation 2, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
|  | event-driven prop animations (1 PlayAnimationAction; triggers: AfterRound x1, PreBloonSpawn x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 1 SwapEventObject (event swaps props) | (not decompiled) | cosmetic | missing |
| carved | 2 tap-reactive props (PlayAnimationOnClick 1, PlayEffectOnClick 1, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| castlerevenge | Engine RegenRemovable (LinearRoundBasedCost), EmitProjectile click area after 75 s | Map.SellRegenRemovable @18129dfb0, LinearRoundBasedCost @1812a5360 | gameplay | ported, no recording |
|  | event-driven prop animations (3 PlayAnimationAction; triggers: scene) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| chutes | 2 purchasable obstacle(s), cost 350 (total 700) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (2 PlayAnimationAction; triggers: RemoveableSold x2) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| cornfield | 13 purchasable obstacle(s), cost 350/500/700/1000/1500 (total 9300) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works (worker/anim, effect, sounds, hide delay; obstacle_all_maps 2026-12-18) |
|  | obstacle-sold visuals: hide 13, animation 14, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| coveredgarden | CycleAreasAction windows each round (+ CycleAnimationsAction) | CycleAreasAction @180f7b680 | gameplay | sim works; CycleAnimationsAction R1move..R4move driven (2026-12-18, map_logic CycleAnim) |
|  | event-driven prop animations (1 PlayAnimationAction; triggers: StartMap x1, AfterRound x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 7 SwapEventObject (event swaps props) | (not decompiled) | cosmetic | missing |
| cracked | 1 purchasable obstacle(s), cost 1000 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works (worker/anim, effect, sounds, hide delay; obstacle_all_maps 2026-12-18) |
|  | obstacle-sold visuals: hide 1, animation 1, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| darkcastle | 4 purchasable obstacle(s), cost 1000 (total 4000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works (worker/anim, effect, sounds, hide delay; obstacle_all_maps 2026-12-18) |
|  | obstacle-sold visuals: hide 4, animation 4, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| darkdungeons | Fire traps (click, 60 s cooldown), statue gizmo (CreateTowerAction, 30000), light upgrade | MapGizmo.OnInteract @1812a6810, CreateTowerAction.PerformAction @1812bac50 | gameplay | works (fire/statue/upgrade/sell MATCH) |
|  | event-driven prop animations (5 PlayAnimationAction; triggers: InteractableClick x2, SimTimeElapsed x2, DarkDungeonsStatueActive x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 1 tap-reactive props (PlayAnimationOnClick 1, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| darkpath | 8 purchasable obstacle(s), cost 250/500/1000 (total 5500) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (10 PlayAnimationAction; triggers: RemoveableSold x8) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| downstream | 2 purchasable obstacle(s), cost 350 (total 700) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works (worker/anim, effect, sounds, hide delay; obstacle_all_maps 2026-12-18) |
|  | obstacle-sold visuals: hide 2, animation 2, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| enchantedglade | event-driven prop animations (6 PlayAnimationAction; triggers: scene) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| encrypted | EncryptedTrigger easter egg (temple + tower sacrifice, CreateTowerAction) | EncryptedTrigger CheckStep1 @1812bc5f0, OnTempleCreated @1812bcfc0, OnTowerSacrificed @1812bd1c0 | gameplay (free tower) | missing |
|  | 4 purchasable obstacle(s), cost 250 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (6 PlayAnimationAction; triggers: RemoveableSold x4, Encrypted x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 10 tap-reactive props (PlayAnimationOnClick 6, PlayEffectOnClick 4, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| erosion | Land erodes by AfterRound (areas destroyed / created) | AfterRoundTrigger.CheckIfTriggered @180f79f20, DestroyAreaAction @180f7bc30 | gameplay | sim works; terrain / prop visual change unverified (terrain.png static) |
|  | event-driven prop animations (13 PlayAnimationAction; triggers: StartMap x1, OnMapCreated x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| firingrange | 1 purchasable obstacle(s), cost 1000 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); effect + sound; its animationPrefab is active in the scene (Instantiate clone path, not handled) |
|  | obstacle-sold visuals: hide 1, animation 1, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| floodedvalley | Secret button combo, then 5000 plate floods the valley (section 3) | InteractableClickSequence.InteractableClicked @181827310 / Update @181827a90, InteractableClickSequenceTrigger.SeqComplete @1812c3900, Map.SellRemoveable @180f5e810, CreateAreaAction @180f7b0d0, DestroyAreaAction @180f7bc30 | gameplay (water + placement) | sim works (flood_tw MATCH); taps stand-in radius; no button/gate/flood visuals, no sounds |
|  | obstacle-sold visuals: hide 0, animation 1, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
|  | event-driven prop animations (4 PlayAnimationAction; triggers: InteractableClickSequence x1, RemoveableSold x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction.PerformAction @181829480 / GotoPostAction @1818293f0 | cosmetic | works (2026-12-18, transform tracks): hatches EverythingOff, gate RevealGate, GateFloodSequence Flood -> GateOpening; hatch taps ButtonReveal (PlayAnimationOnClick @180525090) |
| frozenover | Cave monkey: 5 projectile hits then a free tower | OnProjectileHitTrigger (not decompiled), CreateTowerAction @1812bac50 | gameplay (free tower) | missing |
|  | event-driven prop animations (3 PlayAnimationAction; triggers: OnProjectileHit x4) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 4 SwapEventObject (event swaps props) | (not decompiled) | cosmetic | missing |
| geared | Gear areas rotate each round, towers ride them | RotateAreaAction @180f8d600 | gameplay | sim works; gear visuals not driven |
|  | event-driven prop animations (1 PlayAnimationAction; triggers: StartMap x1, AfterRound x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| glacialtrail | ApplyTowerFreeze every 10 rounds | ApplyTowerFreeze @18125a710 / @18125b080 | gameplay | works (MATCH) |
| haunted | 2 purchasable obstacle(s), cost 500 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale scripts exported (anim/effect/sound/delay); not looked at yet |
|  | obstacle-sold visuals: hide 2, animation 2, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| hedge | 1 tap-reactive props (PlayAnimationOnClick 0, PlayEffectOnClick 0, RotateObjectOnClick 1) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| highfinance | 15 purchasable obstacle(s), cost 350/500/750/1000/1500 (total 12550) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works up to the burst; CreateObjectOnRemoveableSold (what replaces the building) missing |
|  | obstacle-sold visuals: hide 15, animation 25, create-object 15 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
|  | 1 tap-reactive props (PlayAnimationOnClick 0, PlayEffectOnClick 0, RotateObjectOnClick 1) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| infernal | 47 CustomMoveAnimator props | (not decompiled) | cosmetic | unverified (not in map_motion) |
| kartsndarts | 2 purchasable obstacle(s), cost 500 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | obstacle-sold visuals: hide 2, animation 0, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
|  | event-driven prop animations (2 PlayAnimationAction; triggers: RemoveableSold x2) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| lastresort | 1 purchasable obstacle(s), cost 1000 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (1 PlayAnimationAction; triggers: RemoveableSold x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| logs | 24 tap-reactive props (PlayAnimationOnClick 12, PlayEffectOnClick 12, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| lotusisland | 5 lotus trees (click, EmitProjectile), temple platforms TowerInArea | EmitProjectileAction, TowerInAreaTrigger (not decompiled) | gameplay | trees ported, no probe; TowerInArea missing |
|  | event-driven prop animations (10 PlayAnimationAction; triggers: InteractableClick x5, SimTimeElapsed x5, TowerInArea x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 1 tap-reactive props (PlayAnimationOnClick 1, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| luminouscove | Cave: 3 Mermonkey tier-5 paths placed + Debris click opens DoorClick; blocker + area destroyed | TowerPlacedTrigger.CheckTower @1812d0940 | gameplay | sim works (cave_tw MATCH); visuals missing |
|  | event-driven prop animations (7 PlayAnimationAction; triggers: TowerPlaced x6, InteractableClick x3) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 1 tap-reactive props (PlayAnimationOnClick 0, PlayEffectOnClick 1, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| mesa | 3 purchasable obstacle(s), cost 500 (total 1500) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works (worker/anim, effect, sounds, hide delay; obstacle_all_maps 2026-12-18) |
|  | obstacle-sold visuals: hide 3, animation 3, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| midnightmansion | CycleAreasAction fire blockers every 2 rounds; 2 removables | CycleAreasAction @180f7b680 | gameplay | sim works; CycleAnimationsAction On / Off every 2 rounds driven (2026-12-18) |
|  | 2 purchasable obstacle(s), cost 250 (total 500) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (3 PlayAnimationAction; triggers: StartMap x1, RemoveableSold x2, AfterRound x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| mushroomgrotto | 4 mushroom obstacles (CustomMushroomGrottoRemoveable), dark-track lighting | CustomMushroomGrottoRemoveable (not decompiled) | gameplay | zones exact; mushrooms as plain removeables |
|  | 4 purchasable obstacle(s), cost 250 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (10 PlayAnimationAction; triggers: RemoveableSold x5, StartMap x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 36 tap-reactive props (PlayAnimationOnClick 18, PlayEffectOnClick 18, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| onetwotree | event-driven prop animations (24 PlayAnimationAction; triggers: AfterRound x23) | MapEvent.Trigger @1812c68e0, PlayAnimationAction.PerformAction @181829480 | cosmetic | works (2026-12-18): Remove plays ObjectsRemove with its m_IsActive / colour curves; the plot stays removed in ObjectsRemoved (map_anim2_after.png) |
|  | 24 tap-reactive props (PlayAnimationOnClick 24, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| patspond | 4 purchasable obstacle(s), cost 500 (total 2000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works (worker/anim, effect, sounds, hide delay; obstacle_all_maps 2026-12-18) |
|  | obstacle-sold visuals: hide 4, animation 4, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| peninsula | 3 purchasable obstacle(s), cost 500 (total 1500) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale sound + hide only: RemovableSurfer anim / effects sit on child objects (dispatch to children unproven) |
|  | obstacle-sold visuals: hide 3, animation 3, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
|  | 1 SwapEventObject (event swaps props) | (not decompiled) | cosmetic | missing |
| polyphemus | Eye RegenRemovable lid; water towers suspended; 9 tree obstacles | RegenRemovable.Remove @1812b0420, SuspendTowersOnAreaAction @1812cfcf0 | gameplay | works (timing exact) |
|  | 9 purchasable obstacle(s), cost 500/1000 (total 5000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale scripts exported (anim/effect/sound/delay); not looked at yet |
|  | obstacle-sold visuals: hide 0, animation 8, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
|  | event-driven prop animations (10 PlayAnimationAction; triggers: RemoveableSold x8, AfterRound x1, OnMapLoadedWithActiveRegenRemovable x2, Repeatable x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| quad | 4 purchasable obstacle(s), cost 1500 (total 6000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works (worker/anim, effect, sounds, hide delay; obstacle_all_maps 2026-12-18) |
|  | obstacle-sold visuals: hide 4, animation 4, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| quarry | 3 crack-sequences (head/tail/body, 3 clicks, 10 s) toggle objects; 3 more click handlers | InteractableClickSequence @181827310 | cosmetic (no sim action) | sim click path works; visuals missing |
|  | event-driven prop animations (2 PlayAnimationAction; triggers: AfterRound x1, PreBloonSpawn x1, InteractableClick x6, StartMap x1, InteractableClickSequence x3) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 10 tap-reactive props (PlayAnimationOnClick 1, PlayEffectOnClick 9, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| quietstreet | 7 purchasable obstacle(s), cost 250/500 (total 2250) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (7 PlayAnimationAction; triggers: RemoveableSold x7) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| rake | 1 purchasable obstacle(s), cost 1000 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale scripts exported (anim/effect/sound/delay); not looked at yet |
|  | obstacle-sold visuals: hide 1, animation 1, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
|  | 1 SwapEventObject (event swaps props) | (not decompiled) | cosmetic | missing |
| ravine | event-driven prop animations (1 PlayAnimationAction; triggers: InteractableClick x2) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 3 tap-reactive props (PlayAnimationOnClick 3, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| resort | 4 tap-reactive props (PlayAnimationOnClick 4, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| sanctuary | 8 MovingPlatformActions on StartRound (areas + towers move) | MovingPlatformAction @180f88600 / Process @180f88680 | gameplay | sim works (default on); platform visuals follow the model clips only |
|  | event-driven prop animations (6 PlayAnimationAction; triggers: StartRound x8) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| scrapyard | Crusher (click, EmitProjectile) + UnlockEasterEggSequence (3 dirt-pile clicks, 2 s) -> TriggerMapActionsAction | TriggerMapActionsAction @1812d1230 | gameplay | crusher works (MATCH); sequence wired, visuals missing |
|  | event-driven prop animations (6 PlayAnimationAction; triggers: SimTimeElapsed x1, InteractableClick x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 9 tap-reactive props (PlayAnimationOnClick 3, PlayEffectOnClick 6, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| scrapyardderby | 6 purchasable obstacle(s), cost 500 (total 3000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); effect (useGameObjectPosition) + sound + hide delay exported; not looked at |
|  | obstacle-sold visuals: hide 6, animation 0, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| shipcapture | 1 purchasable obstacle(s), cost 1000 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (1 PlayAnimationAction; triggers: RemoveableSold x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| skates | 1 purchasable obstacle(s), cost 500 (total 500) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | obstacle-sold visuals: hide 4, animation 0, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
|  | event-driven prop animations (4 PlayAnimationAction; triggers: RemoveableSold x1, InteractableClick x3) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 3 tap-reactive props (PlayAnimationOnClick 3, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| skulltweak | Rad click sequence (4 clicks) activates a Removeable that toggles the path splitter | InteractableClickSequenceTrigger.SeqComplete @1812c3900, ToggleSplitterAction @180f90c00 | gameplay (re-routes bloons) | ported, reachable via taps; no visuals / no recording of the full egg |
|  | 1 purchasable obstacle(s), cost 0 (total 0) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (2 PlayAnimationAction; triggers: RemoveableSold x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 4 tap-reactive props (PlayAnimationOnClick 0, PlayEffectOnClick 4, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| spapits | Cave-door click sequence (3 doors, 999 s) -> Removeable -> splitter toggle + areas | same as SkullTweak | gameplay | sequence_tw MATCH; visuals missing |
|  | 1 purchasable obstacle(s), cost 0 (total 0) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (5 PlayAnimationAction; triggers: scene) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 8 tap-reactive props (PlayAnimationOnClick 4, PlayEffectOnClick 4, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| spiceislands | 1 purchasable obstacle(s), cost 1000 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale scripts exported (anim/effect/sound/delay); not looked at yet |
|  | obstacle-sold visuals: hide 1, animation 2, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| spillway | 4 purchasable obstacle(s), cost 2000 (total 8000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works (worker/anim, effect, sounds, hide delay; obstacle_all_maps 2026-12-18) |
|  | obstacle-sold visuals: hide 4, animation 8, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| streambed | 1 purchasable obstacle(s), cost 1000 (total 1000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); sale flow works (worker/anim, effect, sounds, hide delay; obstacle_all_maps 2026-12-18) |
|  | obstacle-sold visuals: hide 1, animation 1, create-object 0 (+effects/sounds) | HideObjectOnRemoveableSold / PlayAnimationOnRemoveableSold (not decompiled) | cosmetic | wrong: only the hide is done (hide_parts); no sell animation, effect or sound |
| sulfursprings | Geyser click sequence (4 geysers, 3 s) -> MorseCode animation | InteractableClickSequence | cosmetic | sim path works; visual / sound missing |
|  | event-driven prop animations (1 PlayAnimationAction; triggers: InteractableClickSequence x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 4 tap-reactive props (PlayAnimationOnClick 0, PlayEffectOnClick 4, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| sunkencolumns | 2 purchasable obstacle(s), cost 1000 (total 2000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (2 PlayAnimationAction; triggers: RemoveableSold x2) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| sunsetgulch | event-driven prop animations (1 PlayAnimationAction; triggers: AfterRound x1, PreBloonSpawn x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| thecabin | Cabin / bridge / axe sequence reveals an obstacle (500) | InteractableClickSequence, EnableGameObjectAction @181824100 | gameplay (unlocks removeable) | sim wired; visuals missing |
|  | 1 purchasable obstacle(s), cost 500 (total 500) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (1 PlayAnimationAction; triggers: RemoveableSold x1, InteractableClickSequence x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 7 tap-reactive props (PlayAnimationOnClick 7, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| threeminesaround | 6 RoundRemoveables (ore appears per round, mined for a price) | ShowObjectOnRoundRemoveableStarted (not decompiled) | gameplay | missing |
| tinkerton | Missile (click, EmitProjectile); reverse-mode textures | EmitProjectileAction, ScrollTextureChangeAction | gameplay / cosmetic | missile MATCH; scroll-texture change missing |
|  | event-driven prop animations (1 PlayAnimationAction; triggers: ReverseMode x1, InteractableClick x2) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
|  | 6 tap-reactive props (PlayAnimationOnClick 6, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| towncentre | 3 SwapEventObject (event swaps props) | (not decompiled) | cosmetic | missing |
| treestump | 21 tap-reactive props (PlayAnimationOnClick 15, PlayEffectOnClick 6, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
| trickytracks | 4 train gizmos (2500 + 2500/use, 60 s cooldown) | MapGizmo.OnInteract @1812a6810 | gameplay | works (train_tw MATCH) |
|  | event-driven prop animations (9 PlayAnimationAction; triggers: scene) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| underground | 8 tap-reactive props (PlayAnimationOnClick 8, PlayEffectOnClick 0, RotateObjectOnClick 0) | OnClickHandler.OnSceneHit @180524a30, OnActivate @1805244a0 | cosmetic | missing (no tap target, no reaction) |
|  | 2 SwapEventObject (event swaps props) | (not decompiled) | cosmetic | missing |
| waterpark | event-driven prop animations (1 PlayAnimationAction; triggers: StartMap x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| workshop | Power core + reverse motor gizmos; belts reverse | WorkshopPowerCore @1812b8c40, WorkshopReverseMotor @1812d1480 | gameplay | works (MATCH); belt scroll-texture reverse missing |
|  | event-driven prop animations (5 PlayAnimationAction; triggers: ReverseMode x1, AfterRound x1, PreBloonSpawn x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |
| xfactor | 1 purchasable obstacle(s), cost 2000 (total 2000) | Map.SellRemoveable @180f5e810, Removeable.Initialise @180f70fa0, SetActiveRemovables @180f5ecd0 | gameplay (cash, areas, towers sold) | works (areas/events); purchase UI see section 2 |
|  | event-driven prop animations (4 PlayAnimationAction; triggers: RemoveableSold x1) | MapEvent.Trigger @1812c68e0, PlayAnimationAction (not decompiled) | cosmetic | missing (only default looping clips play, map_motion.rs) |

Not listed above because they have no interactables: maps whose only scene logic is paths / splitters / areas
(see MAP_FEATURES.md).

## 2. The obstacle purchase UI

- **Game:** `UnityToSimulation.GetSelection @1807dc7b0` turns a tapped removeable into `RemovableToSimulation` (a
  Removeable, not in editing mode), `RemoveablePropToSimulation` (a prop with a removeable, not Sandbox),
  `RegenRemovableToSimulation` or `MapGizmoToSimulation`; the selection goes through the in-game selection menu
  (TowerSelectionMenu family, `SelectTower @180ed4bc0`). The label is the localized `Removables/Removable Cost`
  = "Remove for ${0}". Removeable fields `menuName`, `menuDescription`, `textKey` (custom popups),
  `denySellIfStackedTowers`, `useRemovealCostIncreaseModifier` exist; the sim sell is `Map.SellRemoveable @180f5e810`.
  The ToSimulation classes and the menu code that shows them are NOT decompiled: what the game draws (title /
  description, layout, side, hover highlight, cost colour, sound, the stacked-towers refusal popup) is unverified.
- **Real popup (58.2, recordings `obstacle_ui_{open,buy,poor,cancel}`, Cracked rock, tap frame 120, press 180):**
  `UI_New.InGame.Removables.RemovablePanel` (prefab RemovablePanel, under InGame/UIRect). OnSelectionChanged
  @0x180e57c70 puts panelRect (PanelAnim) at `InGame.GetUIFromWorld(selection point)` and calls ShowPanel(true).
  Its Background (Image 0.0688/0.0802/0.0882 a 0.498, the whole UIRect: HUD and the tapped rock too; the
  screen-edge frame is not tinted) is on from frame 121 and off on 181. PanelAnim follows RemovableAnim Open
  (scale 0 -> 1.1 @0.167 s -> 1.0 @0.25 s) / Close (1.1 -> 0 in 0.167 s). Confirm without the cash takes
  GlobalButtonAnimation's Disabled pose; pressing it closes the panel, cash unchanged ("interactable 0").
  On sale (Cracked's CrackedRemovableRock): PlayAnimationOnRemoveableSold spawns RemovablePickAxe (a worker
  monkey in a hard hat, clipLength 3.0 at (-26, 8, -7.5), rot y 66), HideObjectOnRemoveableSold hides the rock
  after delay 3.0, PlayEffectOnRemoveableSold plays an effect at (-22.2, 5, -10.6) after 3.0, plus a sound.
  All display-side (Unity map scripts on the OnRemoveableSold message): the sim's `Map.SellRemoveable @0x180f5e810`
  calls DestroyRemoveable at once, so towers can go on the area right after Confirm. PlayAnimationOnRemoveableSold
  (PerformAction @0x181829630, Update @0x181829ad0): animationPrefab is the scene's inactive `RemovablePickAxe`
  (under Environment, its LOD_1 a skinned mesh with a PlayableAnimatorSimple clip, CAB-6b7916f8... id
  8629006808087444467), used in place (Instantiate only when active), moved to position / Euler rotation,
  clip from 0, SetActive(false) once Time.time - trigger > clipLength (3.0).
- **Clone (2026-12-18): matches the popup** (`removable_panel.rs`, prefab + Animators exported by ingame_ui step 9):
  tint, position, Open / Close scale, text "Remove for $1,000", disabled Confirm, Cancel. Autotest:
  `RRBTD6_OBSTACLE_TEST=x,y,tapframe,pressframe,confirm|cancel` (clone y = game y negated), shots with
  `RRBTD6_PRESENT_SHOTS`. The rock stays 3 s after the sale (map.json removeable `hide_delay`, map_mechanics 25;
  main.rs `hide_pending`, on the speed-scaled map clock). **Sale scripts (2026-12-18, rounds_maps 9, map_props 5,
  map_mechanics 26, particles 16):** export_model.py keeps a removeable's inactive PlayAnimationOnRemoveableSold
  animationPrefab (parts "inactive", hidden at load); motion.json gives its rig "sold" (root path, parent in the
  root's space); map.json removeables get `sold_anims` (path, world pos, Euler as quaternion, clipLength) and
  `sold_fx` (PlayEffectOnRemoveableSold: `map_<key>_fx<script id>`, pos, delay; export_particles.py scene job).
  main.rs plays them on the sale (map_motion `play_sold` / `stop_sold`, particles `spawn_scene`). Cracked's effect
  is RemoveableRockExplosion (Explosion, Dust, DirtChunks, DirtChunksFront, StarBurst). Only
  useGameObjectPosition 0 and in-place (inactive) prefabs are handled; triggerId / animator (Bazaar "Fall") not.
  **Sale sounds (2026-12-18, audio 9 / map_mechanics 27):** PlaySoundOnRemoveableSold uses the
  PlayInteractableAudio (comp 2850): UIClick01 at 0 s, UIPick (scene sharedAssets id 28) at 0.5 s .. 2.5 s
  every 0.5 s, RemovableEarth (id 27, 2.01 s) at 3.0 s. map.json removeables carry `sold_sounds`
  ({file, id, delay}); export_audio.py exports those map scenes' clips and writes audio/map_sounds.json
  ("<map key>/<removeable id>": [[clip, delay]]); main.rs plays them on the sale through `queue_ui_sound`
  (SFX volume, real-time delays). **All maps (2026-12-18, map_mechanics 28):** a removeable's sale
  scripts are those on its removeableObject plus the unity actions of MapEvents with a
  RemoveableSoldTrigger naming it (Mesa, Polyphemus: MapEvent.Trigger @0x1812c68e0);
  useGameObjectPosition places at the script's own GameObject's world pose (PerformAction
  @0x181829630 / PlayEffectOnRemoveableSold.PerformAction @0x181829e60). triggerId ("Fall",
  "RemoveObject") is only used when the prefab has neither a MonkeyAnimationController nor a
  PlayableAnimatorSimple (GetComponentInChildren) and `animator` is set: SetTrigger(triggerId); every
  exported prefab has a PlayableAnimatorSimple, so Bazaar's palms just play their clip from 0. Model
  re-export needed export_map_pair.py per map (rounds_maps skips maps already exported).
  Check: `sh tools/obstacle_shots.sh <out.png> <maps>` (RRBTD6_OBSTACLE_TEST=first,..., speed 1,
  shots -0.3/+0.5/+2/+3.2/+4 s, cropped at the tap; `<map>@x,y` taps that clone point; OB_TAP /
  OB_PRESS / OB_SHOTS / OB_REF=1 for the recording comparison, which adds the real frames as a row).
  **Four maps settled (2026-12-18, recordings `obstacle_buy_{cornfield,firingrange,highfinance,
  peninsula}`, tap 120, confirm 180, shots 150..440; obstacle_4maps_compare.png):**
  Cornfield: the flat scarecrow (ScarecrowAnim's end pose) stays in the game too: correct.
  Peninsula: the game plays the surfer (RemovableSurfer, useGameObjectPosition on child
  RemovableAnimation) and splash (child RemovableEffects); the rock stays in the game too. Sale
  scripts are now those on the removeableObject or below it (export_map_mechanics `sold_scripts`;
  the dispatch itself is not decompiled, the recording shows it); the map's model was re-exported.
  The splash only lands on the kelp with the script's rotation (its systems sit offset in the prefab):
  sold effects now spawn with map.json `sold_fx.rot` as the prefab root's rotation (particles
  `spawn_scene`; PerformAction @0x181829e60 stores it, the Instantiate in Update is not decompiled).
  High Finance: Removeable.textKey "Build Map Object" (English.xml: "Build for ${0}") is the panel
  text, else "Removable Cost" (map.json `text_key`, hud `removeable_text`; RemovablePanel.UpdateText is
  not decompiled); CreateObjectOnRemoveableSold shows its inactive obj (BuildingDone6, exported
  "inactive" by export_model `created_roots`) after its delay 3.0 (map.json `show` / `show_delay`,
  main.rs `show_pending`): the finished roof replaces the hole. Still open: High Finance's two
  PlayAnimationOnRemoveableSold scripts share one inactive RemovableHammer; PerformAction
  @0x181829630 instantiates when the prefab is activeInHierarchy, so the second script clones it (two
  workers in the game, one here); Firing Range's animationPrefab FiringRangeExplosion (a MAD rocket
  drop, active in the scene) is likewise instantiated; not visible in any reference frame (the
  explosion at +1.0 s covers it). Both need an instantiate path (a second copy of a rig's parts).
  Timing: the real frames run ~8-10 frames ahead of a fixed 1/60 s clock after the first post-sale
  shot (Time.time-driven delays; SimRecorder takes real-time screenshots, which likely stall a few
  frames; the .fx files carry no time lines to prove it), so effects look late here by that much. Compared (obstacle_removal_compare.png, one autotest run
  per frame): worker pose, place and swing, the burst (dust, chunks, sparkles) and the pool after match; the
  autotest's map/particle clock was real frame time (ours burst ~10-20 frames early); it now advances a fixed
  1/60 s a frame (main.rs `clock_dt`), the delay stays 3.0 (HideObjectOnRemoveableSold.delay / effect delay
  as serialized; no other value in the decomp), the burst frame vs the recording's ~352 not re-compared
  (the one-tap autotest harness, towers placed and cash spent, did not reproduce the sale in time);
  poor-case Close runs one frame later than the recording; the Lightbox click behaviour (tap outside) and the
  buttons' Pressed pose are unverified (a map tap elsewhere still deselects as before). Map machines
  (MapGizmoToSimulation) still use the TowerSelectionMenu RemoveBtn.

## 3. Flooded Valley: the secret flood (from the decomp + mechanics.json)

Nodes: `ButtonSequence1 (1)` = InteractableClickSequence 1633 (syncToSimulation 1, `timeToBreakSequence` 5.0 s,
real time); MapEventReveal 1624; MapEventFlood 1664; RemovablePlate (Removeable 1638).

1. **Combination (in this order, each step within 5 s of the previous one, else back to step 0; a tap on any other
   handler of the sequence also resets it):** (a) hatch `ButtonHatchLH` (go 3) tapped **5 times** (animation trigger
   `ButtonReveal`); (b) `ButtonHatchRH` (go 78) **5 times** (`ButtonReveal2`); (c) the revealed `Button` under the left
   hatch (go 95, near clone (-43.9, 156.1)) **once** (`ButtonClick`); (d) the revealed `Button` under the right hatch
   (go 47, near clone (-34.4, -114.0)) **once**. Hatch clone positions: LH (-17.1, 63.4), RH (-15.2, -20.1). Logic:
   `InteractableClickSequence.InteractableClicked @181827310` (expected step -> next, timer reset; last step ->
   completes, tells the sim, sequenceCompleted so later taps only play the regular sound), `Update @181827a90`
   (timer expiry -> 0), each handler `OnClickHandler.OnSceneHit @180524a30`.
2. **On completion** the sim gets click name `ButtonSequence1 (1)` -> `InteractableClickSequenceTrigger.SeqComplete
   @1812c3900` -> MapEventReveal (one-time): `RemovableActiveAction.PerformAction @180f8b980` makes the
   RemovablePlate buyable (it starts `isActive` 0, cost **5000**, `setActiveToo`); Unity actions: hatches
   `EverythingOff` (go 78, go 3), gate `RevealGate` (go 71, `GateRevealSequence`).
3. **Buying the plate** (`Map.SellRemoveable @180f5e810`, 5000 cash, `destroyArea` its own area 1639) fires
   MapEventFlood (RemoveableSold trigger, one-time): `CreateAreaAction` **WaterLeft** (area 1640, type water, height
   35, disabled until now: water placement for the left bank), `DestroyAreaAction` on: **Blocking-Dam** 1643
   (blocker, height 29: line of sight opens), **Land** 1671, **NonPlace-Rocks (1)** 1619, **NonPlace-Rocks3** 1627,
   **LandPlatform3** 1655 and **(1)** 1641. Towers standing on destroyed areas that CanPlace now refuses are sold
   (P-AREASELL / P-AREASELLMAIN). Unity actions: `GateFloodSequence` animator (go 46) `Flood` -> `Flooded`; the plate
   plays its sold animation (2 s), effect (delay 2 s, 6 s) and sound.
4. **Sim:** only areas change (water appears, dam blocker + land / rock areas go); bloon paths and the
   BloonTagOnlySplitter spawner are untouched. **Clone:** logic is in map.json (`clicks`, removeable 1638, event 1664);
   `map_floodedvalley_flood_tw` MATCHES. Hatch / gate / flood animations play (map_motion.rs Driver, 2026-12-18; live
   play reaches `GateOpening` via Flood, `Flooded` -> GateOpened only from GotoPostAction on load). Missing: click sounds, the plate's
   sell animation, the water rising on screen; taps rely on the 14-unit stand-in radius.

## 4. Fix list (shared systems first)

| Batch | Item | Maps | Real recording to verify? |
|---|---|---|---|
| 1 | **Triggered prop animation driver**: controller state machine (map_clips.json states / transitions / params) driven by PlayAnimationAction (round / event), PlayAnimationOnRemoveableSold, PlayAnimationOnClick, CycleAnimations; reset-label / post-trigger-label semantics. **DONE 2026-12-18** for PlayAnimationAction + PlayAnimationOnClick (decompiled: SetTrigger(triggerLabel) on Trigger, postTriggerLabel only via GotoPostAction at MatchReady / caught-up events, resetLabel only via SetToOriginalState(mapEventActive)). **DONE 2026-12-18** too: clips' m_IsActive / m_Enabled / material curves (map_props 4); CycleAnimationsAction (map_mechanics 24): currentRound comes from MapLoader.UpdateRound (@0x181811dd0, each MapUnityAction's vslot 0x1d8): at load GameModel.startRound (_LoadGameEnumerator_d__8 @0x180841fd0, with SetStartRound), at InGame.RoundEnd (@0x180dddb60) highestCompletedRound + 2 via UI.UpdateRoundForMap (@0x18084c2f0), isSet false; Simulation.RoundEnd (@0x180bf7d60) fires the map's AfterRound triggers (PerformActions synchronous, MapEvent.Trigger @0x1812c68e0) before its (round, highestCompletedRound) event, so PerformAction sees the previous value (that event = InGame.RoundEnd by its signature: the one link not traced by address). Open: InGame.OnSetRound (sandbox Set Round, UpdateRoundForMap(value, true)) not wired (value's base unchecked); PlayAnimationOnRemoveableSold (prefab instance, @181829630); PPtr curves; write-defaults-off states (none in the exported maps) | ~55 (all event / round / sold rows above) | Visual: real-game capture of 3 maps (Flooded Valley, One Two Tree, Cornfield); no sim recording |
| 2 | **Obstacle purchase UI + sold effects**: decompile RemovableToSimulation family + TSM branch; fix popup content; play sold animation / effect / sound; hide + CreateObjectOnRemoveableSold (High Finance) | ~35 with obstacles | Screenshot / capture of the real popup (Cornfield, High Finance); no sim recording |
| 3 | **Tap targets + click feedback**: real prop colliders (replace 14-unit stand-in), PlayEffectOnClick / sound on tap, hover, sequence sounds | all click maps (Flooded Valley, Quarry, Scrapyard, Sulfur Springs, The Cabin, Skates, SkullTweak, SpaPits, Candy Falls, Logs, TreeStump, Underground, Anotherbrick, OneTwoTree ...) | Real tap hit-boxes need a capture; sim already MATCHes |
| 4 | **Missing sim eggs**: Encrypted EncryptedTrigger (free tower), Frozen Over cave monkey (OnProjectileHit x5), Three Mines Around RoundRemoveable, Lotus TowerInArea, Mushroom Grotto custom removeable, Castle Revenge / Lotus probes | 6 | Yes (map_*_tw probes via `# mapclicked`; SimRecorder map_actions) |
| 5 | **Event-object visuals**: SwapEventObject, EnableEventObjects (seasonal sets), ScrollTextureChangeAction (Workshop / Tinkerton reverse), terrain / prop change for destroyed areas (Erosion, Flooded Valley water, Dam), AdoraSunGodDarkMap shader | ~20 | Visual capture only |
| 6 | **Moving areas visuals**: Sanctuary platforms, Geared gears, Covered Garden / Midnight Mansion cycles follow the sim | 4 | Visual capture; sim exact |
| 7 | Stale MAP_FEATURES.md rows; CustomMoveAnimator props (Infernal 47, High Finance, Cornfield ...) into map_motion | docs / 12 | No |
