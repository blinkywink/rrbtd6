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
- Content Set roots outside towers/tower_tiers/bloons/modes/start/rounds/round_sets/freeplay:
  `heroes` (UEV, HGE), `power_towers` (CRY) and `power_projectiles` (AMT). Blocks 4. Needs those roots
  added to `validate` in renderer/src/mod_content.rs, and to SET_ROOTS in the importer. compile()
  deserializes into GameData, so the values are type-checked.
- Types build_game_data.py doesn't read: DamageStateModel removal (GSP) and ApplyModModel (VXM).
  Blocks 2.
