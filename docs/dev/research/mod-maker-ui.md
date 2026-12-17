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
| Tower view: ComponentTowerView (TowerComponentView, ModEditorUpgrade, ModEditorHeroUpgrade, ModEditorTowerUpgradesPanelView) | mod_editor.rs | built; SideItems (sub-towers / support), rename, visual-state cards missing |
| Bloon view: ComponentBloonView (BloonComponentView) | mod_editor.rs | **built 2026-12-17** (was the tower view): name, variant label, icon, variant chips (RebuildVariantOptions / RebuildBossVariantOptions). Still missing: its fields cashForPop, isCamo / isGrow / isFortified, the four immunity flags (bloonProperties 1/2/4/8) that BloonViewModel.OnBind wires (catalog ED_BLOON has speed, health, leak, danger, radius, slow immunity, follow path only); children (ModEditorChildrenContainer / ModEditorChildCard, AddChild); visual states (ModEditorVisualStatesContainer / Card) |
| Round set view: ComponentRoundSetView (RoundSetComponentView, RoundRow) | none | gap (prefab not dumped; the importer reads round-set mods) |
| Advanced editor: ComponentAdvancedView, GameEditorBehaviorBrowserView, BehaviorBrowserLineItemView, Variable* (Data, Display, Dropdown, Image, Object, ObjectList, SwitchableObject, Toggle, BehaviorListItem), ComplexListItemPrefab, VariableComplexList | none | gap (generic field tree; Logic rules) |
| Powers / Knowledge views (PowerViewModel / KnowledgeViewModel on which prefab: CreationHubService.ShowEntityView -> ViewFactory, not read) | tower view layout | gap, prefab choice unverified |
| Value editor: ParameterEditorPanel (ParameterEditorPanelView, ValueFieldEditorView, ToggleFieldEditorView, ModEditorStepperView, ModEditorTypeFieldView) | mod_editor.rs | built: OG value, typed value, Set / Add / Mul, Cascade All / Direct / Isolate, result, reset, toggles. Missing: cascade filter strip (CascadeFilterStrip / CascadeFilterView = `exclude` filters), clamps, priority, stepper, type field |
| Linked changes: ParameterModListPanel (ParameterModListPanelView), LinkEditorPanel, LinkedModTemplate (LinkedModRowView), ModEditorLinkedField | none | gap |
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
9. Round set view (ComponentRoundSetView: dump it in extract_all MOD_EDITOR_PREFABS first).
10. Bloon children and visual states; tower SideItems.
11. Icon Studio editor; Display picker; Advanced editor.
