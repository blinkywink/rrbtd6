# RustTD6's Mod Editor

The game's whole mod maker against ours, screen by screen, and the gaps in order: `docs/dev/research/mod-maker-ui.md`.

Windows checks (2026-12-11). The manifest's change tiles open the edited target.
Tower upgrades use icons where available. Weapons and Abilities group their own
selectors and expose boolean parameters. Check a multi-weapon tower by changing
one weapon, switching tabs, reopening that weapon and resetting only its value.
The importer reads compressed decoded tables. A draft with no changes stays
editable but cannot be enabled. The content browser stores local favourites in
`community_favourites.json`. Hearts do not update a Ninja Kiwi account.


BTD6 58.0's Creator Hub has a Mod Editor (docs/dev/OFFICIAL_MODS.md has its file format and how
RustTD6 imports what it saves). RustTD6 has the same editor, built from the game's own screens, so
a player can make a mod inside RustTD6: Mods page > **Create Mod**, or **Edit Mod** on a mod made
there. What it saves is a ModPackageModel exactly as BTD6's editor writes one; the importer
(tools/assets/official_mods.py) turns it into an ordinary RustTD6 mod, which lists, switches on
and travels to co-op rooms like any other.

Code: `renderer/src/mod_package.rs` (the data model: catalog, draft, package JSON, the import
report), `renderer/src/mod_editor.rs` (the screens), `renderer/src/official_mods.rs` (runs the
catalog and the import in the background), `renderer/src/mod_browser.rs` (Create Mod / Edit Mod).

## Phase 1 (built)

**Screens** (prefabs dumped by setup's `menu_additions` step, version 6:
`Assets/UI - New/Prefabs/GameEditor/*.prefab` into `local_extracted/ui/prefabs`):

| Screen | Prefab | What RustTD6 uses |
| --- | --- | --- |
| The mod's page | ModPackageView | name (ModNameInput), description, the edited entities (ModContentPreview / ModPackageItemDisplay), Edit Mod, Save, Delete |
| The editor's frame | GameEditorEntityView | Home (back to the mod's page), Mod List (side panel), title, Reset (this entity's changes), Save, the breadcrumb's Back |
| Entity browser | ComponentGameView | rail Monkeys / Bloons / Monkey Knowledge / Powers with each one's modded count, the filters (tower sets, bloon groups, knowledge categories), search, sections of tiles (modded mark) |
| Bloon view | ComponentBloonView | name, variant label (TypeLabel), icon, variant chips (BloonViewModel.RebuildVariantOptions / RebuildBossVariantOptions: trait combinations or Elite + tiers 1..5), the same edits column |
| Entity view | ComponentTowerView | portrait, name, tier; base / paragon / path buttons (crosspaths when the game has them) or hero levels; Stats sliders, Properties tags, a tab per weapon / ability with its parameters and the Effects (seeds) |
| Value editor | ParameterEditorPanel | OG value, the typed value, Mod OP (Set / Add / Mul), Link type (Cascade All / Direct / Isolate), the result, reset; the toggle view for true / false fields |
| Summary | ModEditorSidePanel | this mod's changes; what the import made of them (each compiled value before and after), or why it can't apply |

**Fields** are the ones BTD6's view models show (decompiled; the catalog section of
official_mods.py names the methods): towers cost, range, size (displayScale) and the global range
/ block selling / ignore blockers / ignore stun flags; a tier's own upgrade's cost and XP cost; per
weapon the attack's range, the weapon's rate, the projectile's pierce / max pierce / radius / size,
its DamageModel's damage, TravelStraitModel speed / lifespan or ArriveAtTargetModel travel time; per
ability cooldown, activations per round, extra charges; bloons speed, health, leak damage, danger,
radius, slow immunity, follow-path rotation; Powers cost (refused by the import: its setter reads
the store) and between-rounds use; Monkey Knowledge cost and investment.

**Catalog**: `official_mods.py catalog <local_extracted>` writes
`local_extracted/game_model/mod_editor/catalog.json` (towers, bloons, Powers, Knowledge, the
seeds) and `towers/<baseId>.json` (each family's tiers with their fields, weapons, abilities and
upgrades), from the decoded model. Each field names its node's guid, the trail from its entity
(member + guid per step, as `CascadeAuthoring.SlimSegments` leaves it) and, when the import can't
take a change to it, why (the same checks `RuleEngine.resolve` makes: guessed field names,
property setters not ported). The editor runs it in the background on opening (instant when the
data key is unchanged).

**Changes** (`mod_package.rs`, as `CascadeAuthoring.BuildRule` / `TowerFilters` write them):

- Cascade All: a modifier rule, `cascade: AllDescendants`, towers `{"ids": [baseId], "minTiers":
  tiers}`, bloons `{"ids": [baseId]}`.
- Direct: towers `{"ids": [baseId], "crosspathTiers": tiers}` (0 = any tier, so Direct on the base
  tower reaches every tier, as in the game); bloons `{"guids": [guid]}`; upgrades, Powers, Knowledge
  `{"ids": [name]}`.
- Isolate: a patch on the field's own node (selector guid, the field as the path).
- One operation per rule: `op` Inc / Mul (Set is the default, left out, as Newtonsoft writes it),
  the field as `path`, `segments` from the entity, `authoredOnGuid` the entity, `label` its name.
- Seeds (Effects): structural Add / Remove rules on a projectile's or weapon's `behaviors`, Retype
  on a weapon's `emission` (one emission at a time), `{"seed": id, "version": 1}`. A seed the slot
  already holds is offered as a Remove.
- Rules go in one modifier bundle, `"RustTD6 Mod Editor"`, rooted on the GameModel. Anything else a
  loaded package holds (another bundle, rules or patches of other shapes, manifest members) is kept
  and written back unchanged.

**Saving**: `<install>/mods_btd6_created/<id>.json` (plain ModPackageModel JSON; id 32 hex digits,
Guid "N"); the version goes up by one per save of a changed mod. The importer reads that folder
beside BTD6's own (`created_sources`), so the mod becomes `mods/btd6-<id>` and lists on the Mods
page (or greyed with the reasons). The report (`mods/.btd6_official_import.json`) now lists each
import's changes, `[path, before, after]` (up to 200), also for an unchanged source; the summary
panel shows those, or the reasons it was left out. An import compiles the game data twice (about
45 s on 58.0): the panel says "Checking with the importer..." meanwhile.

**Tests**: `cargo test -j 2 --bin btd6-game mod_package` builds a package from
`tools/tests/data/mod_editor_catalog` (official_mods.py's catalog of the synthetic world in
test_official_mods.py `EditorTests`) and compares it with `tools/tests/data/mod_editor_package.json`;
`python -I tools/tests/test_official_mods.py` checks that catalog and imports that package on the
synthetic model (every change lands where the game puts it). `RRBTD6_BLESS=1` rewrites either file.

**Screenshots**: `RRBTD6_AUTOTEST=<png> RRBTD6_FRONT=mods RRBTD6_MOD_EDITOR=<screen>` with
`manifest | browse | tower | param | summary` (`RRBTD6_MOD_EDITOR_SOURCE=<file>` for the summary's
import report).

## Later phases (not built)

1. **Icon Studio** (IconStudio prefab, already dumped; `IconStudioView`, `IconStudioViewModel`,
   `ModIconModel { Aspect, background, backgroundShade, backgroundPattern, backgroundArt, layers:
   [ModIconLayer] }`): the manifest's `icon`, layered stickers / words / colours over a background,
   rendered by `ModIconRenderer` / `ModIconBakeService`. Plan: draw ModIconModel in the Mods page
   and co-op cards first (community mods carry icons too), then the editor with the prefab's
   workspace, sticker shelf (StickerIndex / IconStudioCatalog) and colour board.
2. **Custom models / looks**: the editor's display pickers (`DisplayPicker`, `PickerSeeds`, the
   `look.part` / `look.attackPart` seeds, `DisplayModel` swaps, `TowerLook`). Needs the importer to
   carry display changes (today they change nothing RustTD6 compiles) and the renderer to draw a
   swapped display by guid (models are exported per display already).
3. **Painting over models**: 58.0 has no paint tool (visual states, `ModEditorVisualStatesCard`, swap
   displays); RustTD6 would add one as its own feature (DEVIATIONS.md), writing texture overrides
   into the mod's own folder, not the package.
4. More of the game's editor: linked changes (`ParameterModListPanel`, the cascade filter strip's
   excluded upgrades as `exclude` filters), clamps and priority, sub-towers and support tabs,
   adding weapons / attacks (`weapon.dart` / `attack.dart` seeds), Knowledge links, bloon children
   and visual states, round sets (RoundSetComponentView), new towers (TowerFamilyModel roots), and
   Logic rules, each as the importer learns to reproduce it.
