# Mod versions and updates (BTD6 58.2 decompiles)

Addresses are 58.2 (`research/dumps/update/methods-58.2.jsonl`; the 58.0 list's differ). Decompiles
in `research/dumps/decomp/{ModRegistry,ModVersions,RuntimeModService,ModPanel,ModItemViewModel,
ModManagerViewModel,ModPackageViewModel,GameEditorHelpers,PipEventChecker}` and the `_<Name>Async_d__N`
folders. Implemented in `renderer/src/mod_updates.rs` (see the end).

## Versions

- Every published version of a mod is its own content id (share code). `PlayerContentInfo`:
  `+0x10` id, `+0xb4` version index, `+0xb1` / `+0x5b` deleted / hidden flags; `GetVersionIds` the
  mod's version ids in order (`ModVersions.VersionIds @0x18058bf00`). The package manifest's `id`
  is the same for all versions of a mod (ModRegistry keys `ModInfo` by it; `FindByContentId`
  takes the group id, then the id); `version` is the version number. The 522 indexed NK packages
  (`research/dumps/community/packages`, newest versions only) have versions 1..7.
- `ModInfo` (subscribed entry, kind `+0x18` == 2): `+0x30` installed version id, `+0x38` its index,
  `+0x40` NewerVersion (a PlayerContentInfo), `+0x48` the newer version id already seen.

## Finding newer versions (never installed automatically)

- Start: `<CheckAndPruneAsync>d__55 @0x1805958e0` (registry init, when server time is known) ->
  `CheckSubscriptionsOnlineAsync` (`d__62 @0x180596590`): one batched `ContentBrowserQueries.
  GetSubscriptionRecords`, `DeletedIdsIn` / `ForgetDeleted @0x180584860` (forgets a deleted
  subscription only when nothing is installed: an installed copy of a deleted mod stays),
  `FirstVersionsIn`, then `FindNewerVersionsAsync` (`d__58 @0x180596f90`): per subscribed mod
  `ModVersions.NewestAfter @0x18058bd30` (newest version id after the installed one that is not
  deleted / hidden and passes the take filter) -> `SetNewerVersion @0x1805870f0` (fires
  OnVersionChanged). Next check time = UtcNow + `ModRegistry..cctor @0x1805894e0`
  `TimeSpan.FromMinutes(1.0)` (registry `+0xc0`).
- Mod Manager open: `ModManagerViewModel.SetService @0x1806754d0` -> `CheckSubscriptionsAsync`
  (`d__61 @0x1805962d0`: only once the first check finished, with server time, and UtcNow >= next
  check time) and `MarkNewerVersionsSeen @0x180585f60`.
- A card shown: `ModPanel.ShowVersionState @0x180cd5450` -> `NoteLiveVersion @0x180586180` (the
  card's version is a subscribed mod's, not the installed one, and `IsTakeableAfter
  @0x180585d40`: index above the installed one's, not deleted / hidden, take filter) ->
  SetNewerVersion. Then `RelationOf @0x180586a80`: 1 installed version, 2 the noted newer version,
  3 another version, 0 none; `updateAvailablePip` on 2, `installedIcon` on 1.
- Pip: CommonForeground's Mod Manager button `UpdatePip` has `PipEventChecker` pipEvent 8
  (`CheckEvent @0x180c2cb60`: `get_HasUnseenNewerVersion @0x180589ea0`, NewerVersion id != seen id),
  checked every second.

## Taking a version (player's choice)

- Mod Manager row (`SubscribedModItem`): `UpdateMod` group bound to HasNewerVersion (`ModItemView.
  OnBound @0x1806729e0`); its button `OpenNewerVersion @0x180671cf0` -> `CreationHubService.
  ShowNewerVersionAsync`: the newer version's page.
- The page (`ModPackageView`): `PublishedModActions.<RunAddActionAsync>d__75 @0x180790690` by
  relation: Subscribe (Add), `UpdateAsync @0x1805887a0` (relation 2 only), `SelectVersionAsync
  @0x180586ea0` (relation 3 only), both -> `TakeVersionAsync` (`d__76 @0x18059bf60`):
  `InstallSubscribedAsync` of that version, `ModInfo +0x38` = its index, then
  `PlayerContentManager.DeleteCachedMod(old version)`. Button text `ModPackageView.ShowAddAction
  @0x180775eb0` (addBtnTxt by AddAction 0/1/2: keys `Add` "Add", `ModUpdate` "Update", `Select`
  "Select"; an older ShowAddAction file at 0x180765980 is a 58.0 address, not this method). Loc: `ModUpdated`
  "Successfully updated!" (the AddBtn's UpdatedPopUpPanel / TimedInfoPopup), `ModVersionFailed`
  "Could not get this version. Try again later."
- Old versions: not kept. TakeVersion deletes the old copy; at start `CheckAndPruneAsync` calls
  `PlayerContentManager.PruneModCache` with the versions in use (each subscription's installed
  version and stored versions).
- Saves and challenges stamp a version and fetch exactly it on demand (OFFICIAL_MODS.md "Mods in a
  challenge": `VersionsToFetch @0x18061c700`, `PublishedVersion @0x18061b5a0` -> 
  `FindSubscribedVersion @0x180584440`, else the fetched published versions).

## Showing the version

- `GameEditorHelpers.ModVersionLabel(int, string) @0x180ad9e50`: `VX` "v{0}", or `VXGameX`
  "v{0}, {1}" when the game version is set; the string overload `@0x180ada060` parses first.
- Used by `ModPackageViewModel.RefreshFromPackage @0x18076d690` (the mod page's
  `PlayModeStuff/PlayerContentInfo/VersionTxt`: published version number and the package's
  gameVersion), `RefreshPublishState @0x18076e5c0` (own published mod, number only),
  `RuntimeModService.ModLines @0x18061ab80` (blocked-run lines), `ModContentPreviewViewModel..ctor`.
  The Content Browser card (ContentBrowserModPanel) and Mod Manager row show no version.

## RustTD6 (mod_updates.rs)

- Catalogue mods (installed from blinkywink/rusttd6-mods, marked `.catalog.json`): index.json is
  fetched at start (Frontend::new) and on Mod Manager open if a minute passed; a different
  version is a newer version (row Update installs the zip, size + SHA-256 checked, old folder
  replaced).
- NK downloads: no public version list exists (the game's check is a signed LiNK query), so newer
  versions are noted as NoteLiveVersion notes them: a Content Browser card / page whose package has
  the same manifest id and a higher version (and no newer BTD6 than the data); at start the
  preview cache on disk is gone through again (no requests). Update / Select on the page downloads
  the version, then `community_mods::retire` deletes the old package; the import rewrites
  mods/btd6-<id> from the new one (on / off and order kept).
- Notes and "seen" in `<install>/mods/.mod_updates.json`; the Mod Manager button's pip shows unseen
  ones. Hand-made mods (mods_btd6_created, local folders without the marker) are never checked.
- Auto-update Mods (ours, Advanced, on by default; DEVIATIONS.md 7): `auto_update` in
  mod_updates.rs, started from the main loop's `set_state` 5 s after launch and on Mod Manager open
  (once a minute); NK candidates from the mods index's newest chunks (same name), fetched one at
  a time 1 s apart; stops between files when a match / co-op room starts.
- Open: the take filter's exact test (we require gameVersion <= the data's major.minor); version
  history / older-version pages (OldVersionPanel, All Versions) are not built.
