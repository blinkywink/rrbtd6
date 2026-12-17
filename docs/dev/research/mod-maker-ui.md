# The game's mod maker (58.x) against RustTD6's: screens and gaps

2026-12-17. Inventory from `local_extracted/all_container_paths.json` (every GameEditor / CreatorHub /
ModManager asset) and the view classes in `research/dumps/update/methods-58.0.jsonl`
(`Assets.Scripts.Unity.GameEditor.*`). Ours: `renderer/src/mod_editor.rs` (editor),
`mod_browser.rs` (Mod Manager popup, Content Browser, Creator Hub, mod page), `community_mods.rs`,
`mod_icon.rs` (icon rendering). What is left out on purpose: DEVIATIONS.md section 7.

## Screens

| Game screen (prefab / view class) | Ours | State |
| --- | --- | --- |
| Creator Hub: CreatorHubUI.unity, CreatorHubRailRow (CreationKindRowView), CreatorHubDraftCell (CreationDraftCellView), CreationThumbnailView | mod_browser.rs | built; Challenges / Odyssey / Maps kinds dimmed; thumbnails are the loading image (no Icon Studio bake); draft More / Delete / Duplicate / meta popup missing |
| UnlockCreatorHubPopup | none | intended (everything unlocked) |
| ModEditorInfoPopup (the hub's info button), NotSyncedPopup | none | gap (info text only) |
| Mod page: ModPackageView, ModPackageItemDisplay, ModEditorContentPreview (ModContentPreviewView) | mod_editor.rs (draft), mod_browser.rs (published) | built; share (ModSharePanel), stats (ModStatsPopup), version history, accolades, duplicate, thumbnail edit hidden (NK account) |
| Editor frame: GameEditorEntityView (EntityView), BreadcrumbBtn | mod_editor.rs | built; Play / Sandbox, rename (EditNameBtn), info (InfoBtn) hidden; breadcrumbs cut to one crumb (game: RebuildBreadcrumbs, one per pushed panel) |
| Entity browser: ComponentGameView (GameModelComponentView, GameBrowserSection/TileView, GameRailButtonView) | mod_editor.rs | built for Monkeys / Bloons / Knowledge / Powers; Round sets / Quests / Advanced rails hidden; the add buttons (OfferAdds: new tower family, new round set) missing; bloon tiles list every variant (the game's grouping, GameBrowserViewModel.GroupsOf / GetBloonsTree, not yet read) |
| Tower view: ComponentTowerView (TowerComponentView, ModEditorUpgrade, ModEditorHeroUpgrade, ModEditorTowerUpgradesPanelView) | mod_editor.rs | built; SideItems stay hidden (get_SideItems is null for towers); the sub-tower tab and rename missing |
| Bloon view: ComponentBloonView (BloonComponentView) | mod_editor.rs | **built 2026-12-17** (was the tower view): name, variant label, icon, variant chips (RebuildVariantOptions / RebuildBossVariantOptions). Still missing: its fields cashForPop, isCamo / isGrow / isFortified, the four immunity flags (bloonProperties 1/2/4/8) that BloonViewModel.OnBind wires (catalog ED_BLOON has speed, health, leak, danger, radius, slow immunity, follow path only); children (ModEditorChildrenContainer / ModEditorChildCard, AddChild); visual states (ModEditorVisualStatesContainer / Card) |
| Round set view: ComponentRoundSetView (RoundSetComponentView, RoundRow) | mod_editor.rs | read-only 2026-12-17 (gap 9): rounds rail and group list; timeline and edits missing |
| Advanced editor: ComponentAdvancedView, GameEditorBehaviorBrowserView, BehaviorBrowserLineItemView, Variable* (Data, Display, Dropdown, Image, Object, ObjectList, SwitchableObject, Toggle, BehaviorListItem), ComplexListItemPrefab, VariableComplexList | none | gap (generic field tree; Logic rules) |
| Powers / Knowledge views (PowerViewModel / KnowledgeViewModel on which prefab: CreationHubService.ShowEntityView -> ViewFactory, not read) | tower view layout | gap, prefab choice unverified |
| Value editor: ParameterEditorPanel (ParameterEditorPanelView, ValueFieldEditorView, ToggleFieldEditorView, ModEditorStepperView, ModEditorTypeFieldView) | mod_editor.rs | built: OG value, typed value, Set / Add / Mul, Cascade All / Direct / Isolate, result, reset, toggles. Missing: cascade filter strip (CascadeFilterStrip / CascadeFilterView = `exclude` filters), clamps, priority, stepper, type field |
| Linked changes: ParameterModListPanel (ParameterModListPanelView), LinkEditorPanel, LinkedModTemplate (LinkedModRowView), ModEditorLinkedField | mod_editor.rs | built read-only 2026-12-17 (gap 8); link editing / exclude missing |
| Side panel: ModEditorSidePanel (ModEditorSidePanelView, ModLayerRow, ModLayerButton) | mod_editor.rs | built (changes + import result); layers missing |
| Display picker (DisplayPicker), CosmeticMarkerIcon / Tag | none | gap (needs display swaps in the importer) |
| Icon Studio: IconStudio.prefab (IconStudioView, StickerShelf, ColorBoardView, IconLayerRowView, TextEditPanelView, StickerStylePanelView) | mod_icon.rs renders ModIconModel; no editor | gap |
| Mod Manager: ModManagerUI, SubscribedModItem (ModItemView), ModPartsView / ModPartRow | mod_browser.rs | built; parts list (per-part switches) missing |
| ModListPopup | mod_browser.rs | built |
| Content Browser: ContentBrowserUI + Mod / Challenge / Map panels | mod_browser.rs, community_index.rs, custom_maps.rs | built (DEVIATIONS 7) |

## Gaps in order (value for the effort)

1. Bloons on ComponentBloonView with variant chips. **Done 2026-12-17.**
2. Bloon view fields. **Done 2026-12-17:** cash per pop (DistributeCashModel.cash) and the four
   immunity switches (bloonProperties bits 1 / 2 / 4 / 8, BloonViewModel.OnBind; catalog kind
   "bits", one Set of the whole value with the game's `valueType` label "BloonProperties:Lead, ...";
   an editor package setting Red's to 9 imports to every Red variant). The catalog's engine now gets
   the enum names (enum fields were wrongly marked unsupported). Left: camo / regrow / fortified,
   because the game's switches also toggle the "Camo" / regrow / "Fortified" tag (BindTagFollows ->
   VariableListExtensions.TogglePresence on `tags`) and SyncGrowModel adds / removes the GrowModel;
   the regrow tag string isn't read yet, and isGrow / isFortified aren't read by build_game_data.py.
3. Breadcrumbs: one crumb per panel (EntityView.RebuildBreadcrumbs / WireCrumb), Back pops one.
   **Checked 2026-12-17:** our editor has one panel level (the entity), so its one crumb (the
   entity's name) and Back are what the game shows there; more crumbs come with nested panels
   (weapon / projectile drill-down, gap 10 and later).
4. Frame's rename (EditNameBtn) and info (InfoBtn -> ModEditorInfoPopup); the hub's info popup.
   **Rename done 2026-12-17:** EntityViewModel.HandleEditNameClicked @0x18074f760 ->
   PopupScreen.ShowSetNamePopup(GetText("Name"), GetText("SetName"), ok, the mod's name, cancel);
   OK renames (RenameTo @0x18076f090 ignores a blank name). The prefab's InputField limit (20) is
   kept (HYPOTHESIS: ShowSetNamePopup's init lambda wasn't read). ModPackageView's own name field
   (OnEditNameClicked @0x180774920: activates the modName input) was already ours. Left: InfoBtn,
   whose ModEditorInfoPopup prefab isn't dumped (add it to extract_all MOD_EDITOR_PREFABS first).
5. Browser grouping of bloon variants (GameBrowserViewModel.GroupsOf / IsTestBloon /
   GameModelViewModel.GetBloonsTree): today every variant is its own tile.
   **Done 2026-12-17:** GetBloonsTree -> SimpleViewTrees.BuildBloons @0x1807ce570 (decompiled with
   BaseType, IsBossFamily, IsSpecialBloon, GetColorKey, BuildGroupNodes, SortStandardMembers,
   BossLeaves, AddTile's "TestBloon" skip). Sections Bloons / MOABs / Bosses / Special, one tile per
   group (40 tiles instead of 235); the importer writes each bloon's place (catalog "browse").
   HYPOTHESIS left: group order inside a section (GroupBy's OrderBy lambdas only partly read) and
   BuildSpawnToBossMap read as "bloon ids named under a boss's behaviors".
6. Powers / Knowledge view prefab (read ViewFactory / ViewBindings registration).
   **Checked 2026-12-17:** no Power / Knowledge prefab exists (GameEditor has 5 Component*View
   prefabs: Game, Tower, Bloon, RoundSet, AdvancedEditor/ComponentAdvancedView, which carries
   GenericComponentView). PowerComponentViewModel and KnowledgeComponentViewModel extend
   TowerComponentViewModel (types.jsonl), so they bind to TowerComponentView, i.e.
   ComponentTowerView, as ours. Left: their CreateHeader overrides (@0x180709d90 / @0x1806f6810:
   their own header view models, not read).
7. Value editor: cascade filter strip (`exclude`), clamps, priority.
   **Read 2026-12-17:** these live on the Link Type Editor, LinkEditorPanel.prefab (not dumped
   yet; add it to extract_all MOD_EDITOR_PREFABS with a menu_additions bump): LinkTypeToggles
   (Cascade All / Direct / Isolate / Filter), ModOPToggles (ADD / Set / Mul), OtherSettings
   (Priority / Clamp Min / Clamp Max steppers) and CascadeFilters (CascadeFilterView: "Tap
   Upgrades to exclude"). LinkEditorPanelView.ShowAvailability @0x18072cc70 keeps Filter and Mul
   unavailable, and nothing activates OtherSettings (inactive in the prefab), so priority and
   clamps can't be set in 58.2's editor. **Done:** our op button no longer offers Mul. Left: the
   panel itself (reach + op toggles, cascade filter strip writing `exclude`).
8. Linked changes panel (ParameterModListPanel / LinkEditorPanel).
   **Done 2026-12-17 (read-only):** the value editor's LinkBtn opens ParameterModListPanel (from
   GameEditorEntityView): the field on top (label, now, OG, tier path, link type), "{0} mod(s) on this
   parameter." / "No mods on this parameter." (BuildPreview), one LinkedModTemplate row per change
   landing on it (its own, plus a Cascade All change on a lower tier of the family / another variant of
   the bloon base): FieldLabel, ValueX of OpText ("= v", "x v", "+ v" / "- v", @0x1807a7870),
   amount, TierPath ("2-0-0", Paragon "5-5-5", @0x1806f17d0). Row click opens its entity
   (JumpToSource), row reset takes it back. Left: EditLinkTypeBtn (LinkEditorPanel), Exclude /
   Include (SetExcluded, the `exclude` filters), BuildFormula's preview formula.
9. Round set view (ComponentRoundSetView: dump it in extract_all MOD_EDITOR_PREFABS first).
   **Done 2026-12-17 (read-only):** extract_all MOD_EDITOR_PREFABS now has ComponentRoundSetView,
   LinkEditorPanel, ModEditorChildrenContainer / ChildCard, ModEditorVisualStatesContainer / Card
   (menu_additions 13). The Rounds rail lists the default rounds and every shipped round set
   (game.json, read in the background); a tile opens ComponentRoundSetView: name, round count,
   the rail of rounds, the selected round's groups (bloon xcount, start - end) and its length. Left:
   RBE / income tiles, the lane timeline (BindLane / PlaceCap), the inspector, every round edit,
   a mod's own round sets.
10. Bloon children and visual states; tower SideItems.
   **Children done 2026-12-17 (read-only):** the catalog's bloons carry SpawnChildrenModel.children;
   the bloon view ends with ModEditorChildrenContainer, one ModEditorChildCard per child bloon (icon,
   name, how many in EditAmountLayout/AmountText); AddChild, +/-, delete and undo hidden (no child
   edits in the draft yet).
   **Visual states done 2026-12-17 (read-only):** BloonViewModel.ExtractVisualStates (@0x1806d6f10)
   -> BuildVisualStateData (@0x1806d6900) makes a card per `damageDisplayStates` entry (its
   `displayPath`, `healthPercent`); BindVisualStateCard (@0x1806e3570) writes AmountText as
   `{0:F0}%` of healthPercent x 100. The catalog's bloons carry `states` (display prefab, health,
   the 2D sprite Bloons/<display minus "State"> when one exists; 3D MOAB states show the bloon's
   icon, the game's StateIcon source not read). AddStateButton, SwitchVisualButton, +/-, delete,
   undo hidden.
   **Tower SideItems: nothing to build.** TowerViewModel's IEntityHeaderViewModel.get_SideItems is
   the shared `return 0` stub (@0x180533230), so BindSideItems (@0x18071a130) hides the tower
   view's SideItems root. Sub-towers are instead a tab: TowerViewModel.BuildTabsIfApplicable
   (@0x180743840) builds a SecondaryItemListGroup from TowerCatalogService.GetSubTowers, one
   AddSubTowerItem (@0x180734510) per sub-tower (name, DisplayIconFor icon, JumpTo). Left: that
   sub-tower tab.
11. Icon Studio editor; Display picker; Advanced editor.
   **Scoped 2026-12-17, not built (each is more than a 45-minute job):** the Advanced editor's
   behaviour picker is reflection-driven: BehaviorBrowserViewModel.CollectAllTypes (@0x1806d1ea0),
   GetDerivedTypes (@0x1806d22a0), InferFromFields (@0x1806d2330), ResolveType (@0x1806d28b0) list
   every Model subtype assignable to the slot, and the field tree uses the Variable* prefabs per
   field type. It needs (a) the Advanced prefabs in MOD_EDITOR_PREFABS (ComponentAdvancedView,
   GameEditorBehaviorBrowserView, BehaviorBrowserLineItemView, the Variable* set, ComplexListItemPrefab,
   VariableComplexList; not extracted yet), (b) a catalog of model types / fields / subtype lists
   (the importer's field_info and chains hold most of it) and (c) a per-entity node tree in the
   catalog. Icon Studio (IconStudio.prefab is extracted; decompiles under IconStudioWorkspace /
   IconStudioSession) needs the sticker shelf, layer list, colour board and text panels over
   mod_icon.rs's ModIconModel, plus writing the edited icon back into the draft.
