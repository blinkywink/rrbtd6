# Size modes (Extras: Big / Small Bloons, Big / Small Monkeys, Small Bosses)

BTD6 58.2, decompiles in research/dumps/decomp/ (addresses are 58.2's, from
tools/il2cpp/methods_of.py; methods-58.0.jsonl's differ).

## Where they're switched on

- Settings > Extras button (SettingsUI `Panel/Buttons/ExtraSettingsButton`, label `OptionsExtras`)
  opens ExtraSettingsUI (namespace UI_New.ChallengeEditor, but not part of the Challenge Editor's
  rules). Panels in order: DoubleCash, FastTrack, BigBloons, SmallBloons, BigMonkeys, SmallMonkeys,
  SmallBosses (prefab layout; `ExtraSettingsScreen` fields doubleCash +0x50 ... fastTrack +0x80).
- ExtraSettingsScreen.Open @0x180cefec0: each ExtraSettingsPanel's GameObject is shown iff
  `ProfileModel.unlocked<Mode>`, its Toggle shows `<mode>Active`. Toggle* (@0x180cf0540 BigBloons,
  @0x180cf06c0 SmallBloons, @0x180cf05a0 BigTowers, @0x180cf0780 SmallTowers, @0x180cf0720
  SmallBosses) only store the bool in the local profile.
- ProfileModel fields: seen/unlocked/active for bigBloons 0x361-0x363, smallBloons 0x364-0x366,
  bigTowers 0x367-0x369, smallTowers 0x36a-0x36c, smallBossesActive 0x36d (seen 0x36e, unlocked
  0x36f). Unlocks come from store loot (BigBloonsModeLoot etc.) / achievements; RustTD6 treats
  them all as unlocked.
- Names / icons (loc keys): BigBloonsMode "Big Bloons" (BigBloonModeIcon), SmallBloonsMode
  (SmallBloonModeIcon), BigTowersMode "Big Monkeys" (BigMonkeysModeIcon), SmallTowersMode "Small
  Monkeys" (SmallMonkeysModeIcon), SmallBossesMode "Small Bosses" (SmallBossModeIcon). All in the
  extracted ExtraSettingsUI prefab and sprites/Ui; no export change needed.
- Not in the Challenge Editor and not part of challenge codes.

## The scales

- UI.LoadGameEnumerator MoveNext @0x180841fd0, only when not a replay (`replay` +0x40 null), from
  the LOCAL player's profile (`btd6Player`), also in co-op (not the room's):
  - GameModel.globalBloonScale (+0x198) = (smallBloons ? 0.5 : 1) x (bigBloons ? 2 : 1)
  - GameModel.globalTowerScale (+0x1a0) = (smallTowers ? 0.5 : 1) x (bigTowers ? 2 : 1)
  - GameModel.globalBossBloonScale (+0x19c) = smallBosses ? 0.4 : 1
  (constants 0x1843efc3c 2.0, 0x1843efc28 0.5, 0x1843efd10 0.4; Constants.bigBloonsScale ...).
  Both Big and Small on: 1.0.
- Bloon.Initialise @0x1812f2300: Bloon.globalBloonScale = BloonModel.isBoss or tag Miniboss (bit
  0x8000) ? globalBossBloonScale : globalBloonScale. MOAB-class use the bloon scale.
- Tower.SetGlobalScale @0x180d13be0: the tower's display node scaled uniformly by
  globalTowerScale. InputManager.CreateTowerGraphicsAsync @0x180db62a0 reads big/smallTowers too
  (the tower in hand).
- Owner confirmed (2026-12-16): display only; no sim effect looked for.

## RustTD6

- advanced.rs: big_bloons ... small_bosses (the toggles) and bloon_scale / boss_scale / tower_scale
  (our sliders, 0.25..3, DEVIATIONS.md "Size sliders"); toggle_extra puts the slider at the game's
  value. frontend.rs Screen::Extras (ExtraSettingsUI, Toggle controller ends, wheel scroll).
- main.rs draws: anim::set_display_scale (models and shadows about their position) for towers and
  the tower in hand; per bloon for models (no GPU instancing when scaled) and sprites / overlays.
  Test game::mod_event_tests::size_sliders_never_change_the_simulation.
- Child displays (VERIFIED-DECOMP, no code change needed): DisplayBehavior.Process @0x181366be0
  puts a node at its entity transform's position + positionOffset (offset NOT scaled);
  get_Scale @0x1813671a0 = transform scale x ScaleOffset. A tower's attack displays, tier extras
  and Trophy props therefore keep their DisplayModel offsets and scale their meshes: what main.rs
  does (anim scale about each display's spot). Attack.Initialise @0x1810d8430 gives each attack
  entity a TransformBehavior parented to the tower's with parentPositionOffset = AttackModel
  offsetX/Y/Z; UpdatePositionFromParent @0x181378d80 copies the parent's scale and adds
  offset x parent scale (then turns it). The clone draws no AttackModel offset, so nothing to scale.
- Great White / Jungle Vines held bloons: their own display entities (GreatWhiteEffect
  bloonDisplayEntity, JungleVineEffect.getNewDisplay), not the bloon's transform; no reader of
  Bloon.globalBloonScale (+0x204: only Bloon.SetPath / SetSaveData; SetPath sets the bloon
  transform's scale = globalBloonScale x path point scale x baseScale) or GameModel's scales in
  them. Unscaled in the game, as in the clone.
- NOTE (not ported, owner said display only): the attack transform's world position moves with
  globalTowerScale for attacks with an AttackModel offset (offset x scale), which the sim may read
  (Attack.CheckFromOffset). Only matters with Big / Small Monkeys on; recordings use 1.
