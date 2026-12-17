# Settings > Accessibility (BTD6 58.2)

What each option of AccessibilitySettingsUI does in the game, and where the clone applies it.
All display-only: none reaches the simulation. Addresses are the 58.2 Steam build
(`tools/il2cpp/decompile.py "<Type>::<Method>"`, dumps in research/dumps/decomp/).

AccessibilitySettings fields (Models.Profile, player profile +0x528): categoryFilter u16 +0x10
(ctor 0xffff), categoryScales Dictionary<DisplayCategory, float> +0x18, stereoEnabled +0x20,
stereoScale +0x24, rangeCircleTexture +0x28, rangeCircleOutline +0x30, ambientMapEffectsEnabled
+0x38 (ctor true), towerPlacementSnappingEnabled +0x39, abilityTimersEnabled +0x3a,
rangeCircleMode int +0x3c.

## Effects Scale

- EffectScaleControl.OnSliderChanged @0x18083ab20: SetScaleForCategory(Effect 0x20, v/100) and
  (Projectile 0x10, v/100). OnSliderToggle @0x18083abe0 toggles both categories' filter bits.
- SetScaleForCategory @0x181421a10: below 0.005 stores 0 and clears the filter bit; from 0.995
  removes the entry; else stores it and sets the bit. GetScaleForCategory @0x181421950: 0 if the
  filter lacks the category, else the stored scale (1.0 without one). Constants @0x1843f0568 0.005,
  @0x1843f056c 0.995, @0x1843efc30 1.0.
- Scene.PresentModels @0x181879930: node scale = DisplayBehavior.Scale x GetScaleForCategory(
  DisplayBehavior.category +0x90); 0 when the node is Fullscreen (+0x48) and the scale is below 1,
  or tagged BinaryEffectScale and below 1; exactly 1 when tagged NoEffectScale or 3DMoab.
- Scene.PresentThrowawayEffects @0x18187a750: GetScaleForCategory(0x20); none created at 0.
- Scene.PresentText @0x18187a220: text displays below scale 1 are not shown.
- Categories (DisplayCategory u16): Simulation.SpawnEffect is given 0x20 by all 113 decompiled
  callers (pops, CreateEffect*, ...). CreateTextEffect: 23 callers pass Default (1); Damage.Collide
  (crit text) and ShowTextOnHit pass 0x20. Tower dumps: projectile DisplayModels 16, tower 4,
  some attached displays 32 / 1.
- Clone: `particles::display_scale` (RRBTD6_NO_EFFECT_SCALE); Particles instances carry a category
  (Effect unless set; tower / pet attached particle systems Tower / Pet, text effects Default,
  map ambient effects None), applied when drawn; projectiles drawn through
  `render3d::ScaledAbout`; pop flipbooks and bursts scaled, crit text hidden below 1.
- Open: the BinaryEffectScale (20016) / NoEffectScale (20017) / 3DMoab (20013) GameObject tags
  of effect prefabs are not exported, so those few prefabs scale as plain effects.

## Ambient Map Effects

- AmbientMapEffects.AmbientMapEffectsToggled @0x1808a9c30 writes +0x38 and calls
  MapLoader.ToggleAllAmbientFx @0x181811c70; InGame's match setup (@0x180dc9ae8) calls it with
  the saved value. Off: every GameObject tagged AmbientMapFxToggle (TagManager index 15, m_Tag
  20015) is SetActive(false) (kept in inactiveMapAmbientFx); on: SetActive(true) again. With a
  boss's ambient fx (bossAmbientFx) only that object is toggled.
- Clone: export_particles.py scene:<map> marks each ambient effect "toggle" when it or an ancestor
  has the tag (113 of 855 effects over 91 maps: Dust, Leaves, Rain, Fog, Firefly...);
  Particles::spawn_ambient leaves them out when off, toggle_ambient on a change in game
  (RRBTD6_NO_AMBIENT_TOGGLE). extract_all particles step 14.
- Open: the boss branch (bossAmbientFx) is not modelled.

## Stereoscopic

- StereoScaleControl.OnSliderChanged @0x18083daa0 sets stereoScale and stereoEnabled (>0).
  Read only by Stereoscope.SetStereoScale @0x18083ef50 (the stereo rig's _head localScale.x, the
  eye separation); the rig (Stereoscope, eyes, render targets) exists only for stereo output
  (Stereoscope.get_Exists @0x1808404d0: its static instance). On a mono display it changes
  nothing, so the clone has nothing to apply.

## Tower Range Circle style

- AccessibleRangeCircles.OnAccessibleRangeCircleSelected @0x1808a9ae0 sets rangeCircleMode
  (None 0, Default 1, HighContrast 2, ColorBlind 3, HighContrastColorBlind 4).
- Scene.UpdateRangeCircle @0x18187af00: CheckRangeCircleMode @0x1814216d0 (None -> Default); on a
  change loads AccessibilityData.rangeCircleTextures[mode].fill (+0x18) as the RangeProject
  projector's _MainTex (b__44_0 @0x18187ad20) and .outline (+0x10) as RangeProjectOverlay's
  (b__44_1 @0x18187ae10).
- Data (game_data bundle, GameData.accessibilityData): modes 1-4 have fill only (outline empty):
  0eba43af.. Range.png, dff7158d.. RangeHighContrast.png, 523e009c.. RangeColourBlind.png,
  ffa1df54.. RangeCBHighContrast.png (catalog.bin lists the GUIDs in that path order).
- Clone: render3d::range_colours samples each 16x16 texture as Range.png was (invalid fill /
  rim, valid fill / rim) for range_disc and the 2D placement preview (RRBTD6_NO_RANGE_STYLE).

## Tower Placement Snapping

- InputManager.Update @0x180dbf520 (setting on): a valid entityPositionWorld becomes
  lastValidPosition (+0x148); more than TowerSnappingData.towerSnappingDistance (GameData
  .towerSnappingData: 40) from it clears it. UpdateSnappingGraphicPosition @0x180dbf170 shows
  towerSnappingGraphics (a second CreateTowerGraphicsAsync copy of the tower in hand,
  EnterPlacementMode) at lastValidPosition while the spot is invalid (activated once the cursor
  moves).
- TryPlace @0x180dbe8f0: canPlace at entityPositionWorld first; then a lastValidPosition at least
  1e-10 (squared) away moves entityPositionWorld there and plays snapSound (UISnap, volume 1); an
  invalid try places nothing. CursorUp @0x180db73c0 then rests the tower at lastValidPosition.
- Clone: main.rs place_last_valid / snap_place / snap_ghost (RRBTD6_NO_TOWER_SNAPPING).
- Open: the ghost appears at once (the game waits for a cursor move); touch (nudge disabled)
  branch not used on PC.
