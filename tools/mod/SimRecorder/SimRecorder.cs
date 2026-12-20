// SimRecorder: a MelonLoader mod that plays one scripted scenario in the real BTD6 and records the
// simulation frame by frame, so the clone can be compared against it (tools/mod/README.md).
//
// Reads <game>/UserData/SimRecorder/scenario.json, starts that map from the main menu, places the
// towers, starts the round and, every Simulation.Simulate, writes the state to
// <game>/UserData/SimRecorder/<name>.rec. Quits the game when done.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.Json;
using HarmonyLib;
using Il2CppAssets.Scripts;
using Il2CppAssets.Scripts.Simulation;
using Il2CppAssets.Scripts.Simulation.Bloons;
using Il2CppAssets.Scripts.Simulation.Towers;
using Il2CppAssets.Scripts.Simulation.Towers.Projectiles;
using Il2CppAssets.Scripts.Simulation.Towers.Weapons;
using Il2CppAssets.Scripts.Unity;
using Il2CppAssets.Scripts.Unity.UI_New;
using Il2CppAssets.Scripts.Unity.UI_New.InGame;
using MelonLoader;
using UnityEngine;

[assembly: MelonInfo(typeof(SimRecorder.Recorder), "SimRecorder", "1.0.0", "rrbtd6")]
[assembly: MelonGame("Ninja Kiwi", "BloonsTD6")]
[assembly: MelonGame("Ninja Kiwi", "BloonsTD6-Epic")]

namespace SimRecorder;

public class TowerSpec
{
    public string id { get; set; } = "DartMonkey";
    public float x { get; set; }
    public float y { get; set; }
    /// Targeting mode to set after placing ("First", "Last", "Close", "Strong"); empty keeps the default.
    public string target { get; set; } = "";
    /// A hero's level, set after placing (Hero.UpgradeToLevel); 0 keeps the level it is placed at.
    public int level { get; set; } = 0;
    /// Camo priority on (TargetCamo.prioritiseCamo on the tower's attacks).
    public bool camo { get; set; } = false;
    /// Throws with the left hand (the Boomerang's "UseLeftHand" tower-menu action, FlipFollowPath).
    public bool flip { get; set; } = false;
    /// Target point for TargetSelectedPoint attacks (Mortar, Dartling, Skywarden...): [x, y];
    /// empty keeps the default. Set again after each upgrade.
    public List<float> point { get; set; } = new();
    /// Upgrades bought between recorded frames: after frame `frame`, path `path` (0-2); a path
    /// already at tier 5 with the paragon's towers placed buys the paragon.
    public List<UpgradeSpec> upgrades { get; set; } = new();
    /// Placed between recorded frames instead of at the start: after frame `place_frame`
    /// (InputManager.CreateTowerAt, as at the start; -1 = at the start). List such towers last
    /// (the upgrade indices count placed towers in creation order).
    public int place_frame { get; set; } = -1;
    /// Beast Handler merges (the TSM "MergeButton" / "MergeButtonSecond" input): after frame
    /// `frame`, this handler's leash slot `slot` beast goes into handler `into` (both counted among
    /// the placed towers that aren't sub-towers, in creation order).
    public List<MergeSpec> merges { get; set; } = new();
    /// Sold between recorded frames: after frame `sell_frame` (UnityToSimulation.SellTower, the
    /// sell button's call), counted among the placed non-sub towers in creation order at that
    /// time; -1 never.
    public int sell_frame { get; set; } = -1;
    /// Placed at a round's start instead of a frame: after the first recorded frame whose round
    /// (the F line's, GetCurrentRound + 1 = the round number the game shows) is >= `place_round`;
    /// 0 never. Written to the body as "# place k frame" when done (the harness reads it anywhere).
    public int place_round { get; set; } = 0;
    /// Sold at a round's start (as place_round); 0 never. Always this spec's own tower; written as
    /// "# sell <its index among the non-sub towers then> frame" when done.
    public int sell_round { get; set; } = 0;
    /// This tower's own abilities, each after its frame or at its round's start (AbilitySpec);
    /// always this spec's tower. Each use writes "# tability <non-sub index> <ability model name>
    /// <frame> <force 0/1> <ok>" (the harness activates that tower's ability after the frame).
    public List<AbilitySpec> abilities { get; set; } = new();
    /// Placed through the game's own placement check: InputManager.CreateTowerAt with
    /// ignorePlacementChecks false (param_7 = 0: CanPlaceTowerAt(pos, model, .., isTryPlacing 1) first,
    /// VERIFIED-DECOMP @0x1812c6880), at the start, place_frame or place_round. Writes
    /// "# checked k frame ok cash C" (frame -1: at the start); refused, "# refused k" (never forced:
    /// forcePlace leaves it out), so the harness leaves that tower out too.
    public bool @checked { get; set; } = false;
}

public class UpgradeSpec
{
    public int frame { get; set; }
    public int path { get; set; }
    /// > 0: bought at that round's start instead of at `frame` (see TowerSpec.place_round), on this
    /// spec's own tower; written as "# upgrade <non-sub index then> path frame" when done.
    public int round { get; set; } = 0;
}

/// One tower's ability (TowerSpec.abilities): after recorded frame `frame` (-1: not by frame) or
/// at round `round`'s start (> 0), the `index`-th of this tower's abilities (UnityToSimulation
/// .GetAllAbilities' order, this tower's only), or the first whose model name contains `name`
/// when given. `force`: Ability.Activate(true), cooldown ignored (as Scenario.ability); false:
/// only when IsReady and CanUseAbility, then Activate(false) (as ability_auto).
public class AbilitySpec
{
    public int frame { get; set; } = -1;
    public int round { get; set; } = 0;
    public int index { get; set; } = 0;
    public string name { get; set; } = "";
    public bool force { get; set; } = true;
    /// A targeted use (Portable Lake Pro's Hovercraft: DoorGunner picks up a tower, Deploy drops it
    /// at a point): `target` = another spec tower (its index in `towers`, -1 none) and/or `point`
    /// [x, y] (game coordinates) go into a CustomInputData (objectIdValue = that tower's Id,
    /// vector2Value = the point) and the bridge's UnityToSimulation.ApplyAbilityCustomInputData, the
    /// input-data action, whose _Impl calls Ability.ApplyCustomInputData then ActivateAbility
    /// (VERIFIED-DECOMP @0x1807d3930); `force` is not used. Writes "# tabilityat <non-sub index>
    /// <model> <frame> <target's non-sub index or -1> <x> <y> <ok>", ok = activationsThisGame went up.
    public int target { get; set; } = -1;
    public List<float> point { get; set; } = new();
    /// With `target` / `point`: do the game UI's own checks first and send nothing when they refuse,
    /// as a player's click there does nothing. The target must be in the ability's CIData
    /// validTowerIds (Ability.GetCustomInputData: RedeployCIData / OverclockCIData / DoorGunnerCIData /
    /// BloodSacrificeCIData / TechBotCIData / BeastHandlerCIData; RedeployInput.CursorDown
    /// @0x180e0b1c0 selects only a listed tower). With a target and a point (Support Chinook's
    /// Redeploy), the point must pass the drop's placement check: RedeployInput.Update
    /// (@0x180e0b860) enters placement mode with a Duplicate of the tower's model with AreaType ice (4)
    /// and waterMermonkey (6) removed (ArrayExt Remove @0x181aad5e0) and isPrimedForRedeploy set, the
    /// picked tower's own Id ignored; InputManager.TryPlace (@0x180dbe8f0) -> UnityToSimulation
    /// .CanPlaceTowerAt -> TowerPlacementSuccess (@0x180e0b730) -> ApplyCustomInputData(tower Id, point).
    /// Always written (ui or not): "# tabilityat_ui <non-sub index> <model> <frame> valid <0/1/-> place
    /// <0/1/-> list <the valid towers' non-sub indices, comma-separated, or ->", and with `ui` and a
    /// refusal "# tabilityat_refused <non-sub index> <model> <frame>" instead of the input.
    public bool ui { get; set; } = false;
}

/// A map interaction after recorded frame `frame` (Scenario.map_actions). The map's candidates are
/// listed at the start as "# mapitem ..." header lines.
/// kind "click": the `index`-th OnClickHandler whose GameObject is named `name` gets OnActivate(inputId),
/// as OnSceneHit does when the player's tap passes its click count / lock (VERIFIED-DECOMP
/// OnClickHandler.OnActivate @0x1805244a0: onActivated(inputId, gameObject) -> InteractableClick.OnClick
/// @0x181827c00 -> UnityToSimulation.InteractableClicked(inputId, gameObject.name) -> Map.InteractableClicked
/// -> OnInteractableClicked -> InteractableClickTrigger). A `name` that is an InteractableClickSequence's
/// GameObject (InteractableClickSequence) activates each handler of its `sequence` in order instead (the
/// sequence sends its GameObject name when complete, @0x181827310). A handler that is `locked` is skipped (a tap does nothing).
/// kind "buy": a gizmo named `name` (Map.gizmos, MapGizmoModel.name: Workshop power core / reverse motor,
/// Tricky Tracks trains, Dark Dungeons statue) -> UnityToSimulation.OnInteractWithGizmo(inputId, gizmo);
/// else the `index`-th RemoveableModel / RegenRemovableModel named `name` in the map model: the player's
/// click at its position (Simulation.GetSelection(position, 20), InputManager.CursorUp's radius
/// @0x1843efc48) -> UnityToSimulation.SellRemoveable / SellRegenRemovable(inputId, it).
/// kind "theme" / "sell": the `index`-th live tower whose baseId is `name` (a map-made tower: Dark
/// Dungeons' DungeonStatue): its TSM theme button (PerformTsmThemeAction) / its sell button
/// (InGame.SellTower); see MapActions.TowerAction.
/// kind "select": the player's tap at `point` without buying: InputManager.CursorUp (@0x180db73c0)
/// takes UnityToSimulation.GetSelection(cursorPositionWorld, 20) and InputManager.SetSelected(it),
/// which opens the selection menu (a removeable's purchase popup). "# mapselect frame type".
/// kind "press": the visible Button whose GameObject is named `name` (the `index`-th), its onClick as
/// a click; "# mappress name frame found interactable" (not found: the button list as list_buttons).
/// kind "panel": the obstacle purchase popup, RemovablePanel (UI_New.InGame.Removables, shown by
/// OnSelectionChanged @0x180e57c70 for the selected MapInteractable): `name` "confirm" / "cancel"
/// presses its confirmBtn / cancelBtn (onClick -> OnConfirmClicked @0x180e575f0: the interactable's
/// purchase with the player's input id, then the selection cleared; OnCancelClicked @0x180e57420).
/// "# mappanel name frame shown costTxt interactable path".
/// kind "list_buttons": every active Button, "# button frame interactable path x y w h" (screen rect).
public class MapActionSpec
{
    public int frame { get; set; } = 0;
    public string kind { get; set; } = "click";
    public string name { get; set; } = "";
    public int index { get; set; } = 0;
    /// buy: the player's click point [x, y] (game coordinates) for a removeable / regen instead of its
    /// model's position brought to the ground (y - z / tan 60: Cracked's rock model (-22.2, 58.9, 100)
    /// -> (-22.2, 1.2), the centroid of its area). Map.GetDistanceFromRemovable /
    /// GetDistanceFromRegenRemovable (@0x181298cb0 / @0x181298b70) test the linked areas with
    /// AreaModel.IsPointInside, so any point inside the area selects it.
    public List<float> point { get; set; } = new();
}

public class MergeSpec
{
    public int frame { get; set; }
    public int into { get; set; }
    public int slot { get; set; }
}

/// A Power used at a frame (UnityToSimulation.ActivatePower at the point, game coordinates).
public class PowerSpec
{
    public string id { get; set; } = "";
    public int frame { get; set; } = 0;
    public float x { get; set; } = 0;
    public float y { get; set; } = 0;
}

/// A Geraldo shop item bought at a frame (UnityToSimulation.PurchaseGeraldoItem: the player's input
/// id, the point in game coordinates, the GameModel's GeraldoItemModel by name; a Geraldo must be placed).
public class GeraldoSpec
{
    public string item { get; set; } = "";
    public int frame { get; set; } = 0;
    public float x { get; set; } = 0;
    public float y { get; set; } = 0;
}

public class Scenario
{
    public string name { get; set; } = "scenario";
    public string map { get; set; } = "Tutorial";
    public string difficulty { get; set; } = "Easy";
    public string mode { get; set; } = "Standard";
    public int round { get; set; } = 1;
    public int frames { get; set; } = 1800;
    public double cash { get; set; } = -1;
    public List<TowerSpec> towers { get; set; } = new();
    /// Powers used after their frame (as `ability`): "# power frame id x y".
    public List<PowerSpec> powers { get; set; } = new();
    /// Geraldo items bought after their frame: "# geraldo frame item x y".
    public List<GeraldoSpec> geraldo { get; set; } = new();
    /// Map interactions after their frame (MapActionSpec): clicks on map interactables and map
    /// purchases (removeables, RegenRemovables, gizmos), through the player's own path.
    public List<MapActionSpec> map_actions { get; set; } = new();
    public bool quit { get; set; } = true;
    public bool fast { get; set; } = true;
    /// A long recording past the last round: at the blocked victory, what the victory screen's
    /// Freeplay button does (VictoryScreen.FreeplayClick -> NetworkedUnityToSimulation
    /// .EnterFreeplay_Impl @0x18159d240: InGame.StartFreePlay, then Simulation.blockAutoPlay = true
    /// and matchJustWon = false, the bridge's allowFreeplay / allowContinueOrRestart cleared), then
    /// pressed on the next OnUpdate (outside Simulation.Simulate, as a click is), StartRound the update
    /// after; game time is unpaused if anything pauses it; a VictoryScreen that opens anyway is
    /// pressed (FreeplayClick) for 20 s. Writes "# freeplay frame" (the victory's frame) to the body.
    public bool freeplay { get; set; } = false;
    /// Monkey Knowledge: write every field where the game's modded tower models (Simulation.model,
    /// GameModel.CreateModded with this game's knowledge) differ from Game.instance.model's, to
    /// <name>.mkdump ("MD tower path base modded" / "MS tower path baseCount moddedCount").
    public bool mkdump { get; set; } = false;
    /// Play with the owner's acquired Monkey Knowledge even while the profile has it switched off
    /// (`ActiveKnowledgePatch`; the profile is never changed).
    public bool mk { get; set; } = false;
    /// With `mk`: the knowledge masks to play with (six hex masks, comma-separated, one per
    /// category; KnowledgeModel idx is the bit; tools/rec/mk_subset.py), instead of the owner's set.
    public string mk_masks { get; set; } = null;
    /// Monkey Knowledge by node: these KnowledgeModel names (GameModel.allKnowledge, case ignored)
    /// and no others; the masks are built from each model's category (the mask) and idx (the bit)
    /// and used as `mk_masks` (implies `mk`). An unknown name ends the run ("error: unknown
    /// knowledge"). The masks are in the "# knowledge" header as always.
    public List<string> mk_nodes { get; set; } = new();
    /// Towers by spec index: the frame-timed `upgrades` and `sell_frame` act on the tower that
    /// spec made (not the n-th tower in creation order), so several sells / upgrades after sells
    /// work. Each is then written to the body when done, as "# upgrade <non-sub index then> path
    /// frame" / "# sell <non-sub index then> frame" (no header lines for them). Round-timed
    /// actions and TowerSpec.abilities always work this way.
    public bool spec_index { get; set; } = false;
    /// A tower the placement UI refuses (CHIMPS: Banana Farm) is made by TowerManager.CreateTower.
    public bool forcePlace { get; set; } = true;
    /// A boss event game: BossType name (Bloonarius, Lych, Vortex, Dreadbloon, Phayze,
    /// Blastapopoulos), empty for none. InGameData.gameType = BossBloon with a BossGameData whose
    /// spawnRounds are BossGameData.DefaultSpawnRounds (Spawner.Init makes the BossBloonManager).
    public string boss { get; set; } = "";
    /// A Ninja Kiwi community map by its code (with "map": "CustomMap"), played as the Content
    /// Browser's Play does (MapEditorScreen.StartNewGame @0x180e9c070): the game's own download,
    /// PlayerContentManager.DownloadContentData(code, Map, false) (one CDN request for
    /// appdocs/11/es/maps/<code>, its DecompressAndDeserialise and CleanupMapModel), then
    /// InGameData.CreateNewInstance, SetupMapEditorPlayMode(customMapModel, mode, difficulty,
    /// challengeType, null) (@0x180e00f20: a default editor DailyChallengeModel carrying the map,
    /// gameType 0, subGameType 7), UI.LoadGame. The header gets " custom_map=<CODE>"; the map dump
    /// goes to CustomMap_<CODE>.map.
    public string custom_map { get; set; } = "";
    /// BTD6 Mod Maker mods to play with, by content code (share code; one version of a mod): the
    /// game's own download, PlayerContentManager.DownloadContentData(code, Mod, false), and its
    /// package put in InGameData.modPackage (+0xe8) before UI.LoadGame. RuntimeModService
    /// .ResolveRunMods (@0x18061b6f0) then plays exactly that package (`Whole`), not the Mod
    /// Manager's enabled list, when the Mod Manager is on and the game type allows mods (no boss
    /// games: RunsNoMods). One mod only (modPackage holds one). The header gets " btd6_mods=<CODE>".
    public List<string> btd6_mods { get; set; } = new();
    public bool boss_elite { get; set; } = false;
    /// Double Cash / Fast Track for the run (docs/dev/research/double-cash-fast-track.md): the
    /// profile's ProfileModel.inGameSettings.doubleCash / fastTrackActive set before the game
    /// loads (LoadGameEnumerator builds the PlayerInfo from them), put back once it has loaded.
    /// "# double_cash" / "# fast_track" give what the match has.
    public bool double_cash { get; set; } = false;
    public bool fast_track { get; set; } = false;
    /// "<doubleCash 0|1> <fastTrack 0|1>": the owner's own profile values, written to
    /// UserData/SimRecorder/profile_extras_owner.txt before the run (the values every run puts back).
    /// Normally empty (a missing file means both off).
    public string owner_profile_extras { get; set; } = "";
    /// The run's hero (a hero id, "Quincy"): ProfileModel.primaryHero for the run, which
    /// PlayerInfoExtensions.CreatePlayerInfo (58.2 @0x181493ea0) makes PlayerInfo.hero, which
    /// Simulation.DistributeInventory (@0x180bf03d0) -> StockStandardTowerInventory stocks: a hero
    /// that isn't it isn't in the TowerInventory, and CreateTowerAt refuses it mid-game
    /// (extras_fast_hero_late: "# place_check Quincy ... inventory False"). The owner's is put back
    /// as Double Cash / Fast Track are. "# profile_hero <hero> were <owner's>".
    public string hero { get; set; } = "";
    /// Every Pro power's upgrades unlocked for the run (default on): ProfileModel.powersProSaveData
    /// .dataByPower[id].unlockedTier (a KonFuze) set to 3, the max (PowersProDataHelper
    /// .IsMaxTierUnlockedForPowerPro 58.2 @0x1814539d0: unlockedTier > 2), so a Pro tower's tier
    /// 2-3 upgrades aren't refused ("PortableLakePro-100 -> PortableLakePro-100"). The owner's tiers
    /// are put back with Double Cash / Fast Track. "# profile_pro_unlock <id>:<was> ...".
    public bool pro_unlock { get; set; } = true;
    /// After this many recorded frames every ability is activated (Ability.Activate(true): cooldown
    /// ignored); -1 never.
    public int ability { get; set; } = -1;
    /// With `ability`: only abilities whose model name contains this (empty: all).
    public string ability_only { get; set; } = "";
    // Every frame (after it, as `ability`), Activate(false) on every ability: each goes off whenever
    // its cooldown allows (to record cooldown effects such as Submerge's).
    public bool ability_auto { get; set; }
    /// Recorded frames [first, last] to log the bloon grid's buckets for (GB lines).
    public int[] gridlog { get; set; }
    /// GameModel.randomSeed to start the simulation with (Simulation.Initialise seeds syncedRandom
    /// from it), to replay a recording's game; -1 leaves the game's own.
    public long seed { get; set; } = -1;
    /// Recorded frames [first, last] whose synced NextDouble draws (R d lines) also list their
    /// native callers (GameAssembly RVAs + 0x180000000).
    public int[] rstack { get; set; }
    public bool bloonfactory { get; set; }
    /// Effect capture (<name>.fx): every rendered frame while fx_from <= recorded frames <= fx_to,
    /// the camera and each active particle system (with its particles), sprite and TextMeshPro
    /// text whose hierarchy path contains one of fx_filter (all when empty). Use with fast false.
    public bool fx { get; set; } = false;
    public int fx_from { get; set; } = 0;
    public int fx_to { get; set; } = 600;
    public List<string> fx_filter { get; set; } = new();
    /// Screenshots (<name>_<frame>.png) at these recorded frames.
    public List<int> shots { get; set; } = new();
    /// Screenshots (<name>_pre_<n>.png) while the map settles before the round starts, at these milliseconds after the simulation appeared.
    public List<int> pre_shots { get; set; } = new();
    /// Screenshot resolution multiple (ScreenCapture superSize): close detail without a camera zoom.
    public int shot_scale { get; set; } = 1;
    /// At recorded frame paragon_investment_frame, every Paragon's investmentInfo.totalInvestment
    /// becomes this and ParagonTower.UpdateDegree runs (its degree and display level); negative never.
    public double paragon_investment { get; set; } = -1;
    public int paragon_investment_frame { get; set; } = -1;
    /// Also each particle (ParticleSystem.GetParticles; off by default: suspected of crashing the
    /// game when the interop's Particle layout differs from the engine's).
    public bool fx_particles { get; set; } = false;
    /// Log every Targetting.CanHitMoab call (CM lines).
    public bool canhitmoab { get; set; } = false;
    /// "# cg" lines: each BloonModel's collisionGroup array pointer.
    public bool cgprobe { get; set; } = false;
    // PathManager.targets each frame: "PMT key bloonId distanceTraveled PercThroughMap".
    public bool pmprobe { get; set; } = false;
    /// RotateToTarget.ApplyRotation probe (RP / RQ lines).
    public bool rotprobe { get; set; } = false;
    /// Read-only: log Attack.GetPathSegmentsInRangeFast's PathSegmentInRange flags between
    /// recorded frames segprobe_from..segprobe_to (SG lines).
    public bool segprobe { get; set; } = false;
    /// Read-only: map area changes and the tower re-check they run (AZ / ACP / AC lines).
    public bool areaprobe { get; set; } = false;
    /// Read-only: each bloon's scales and Radius every recorded frame (BS lines).
    public bool bloonscale { get; set; } = false;
    /// Read-only: at the start of recorded frames proclist_from..proclist_to, Simulation.process
    /// in order (PR lines: "PR index type id destroyed").
    public int proclist_from { get; set; } = -1;
    public int proclist_to { get; set; } = -1;
    public int segprobe_from { get; set; } = 0;
    public int segprobe_to { get; set; } = 0;
    /// "victory" / "defeat": at recorded frame end_frame open that end screen as InGame does
    /// (OnVictory: ShowVictoryScreen(GetVictorySceneName, GetVictoryScreenData); Lose:
    /// MenuManager.QueueMenu(GetDefeatSceneName, GetDefeatSceneData)) without their rewards,
    /// stats or saves, then screenshot it (<name>_end_<ms>.png) at end_shots seconds after.
    public string end { get; set; } = "";
    public int end_frame { get; set; } = 60;
    public List<double> end_shots { get; set; } = new() { 0.25, 0.5, 1, 2, 4 };
    /// Seconds after opening the end screen to press its Next button (SummaryScreen.OnNextClicked);
    /// negative never. Shots are timed from the open either way.
    public double end_next { get; set; } = -1;
    /// Defeat: the cause-of-defeat entries to show ([bloon id, damage], ...), in display order
    /// (BloonCauseOfDefeat.FinalizeDeath's: ascending damage, at most three).
    public List<List<string>> end_leaks { get; set; } = new();
    /// A menu to open from the main menu instead of playing (MenuManager.OpenMenu(menu, null)),
    /// screenshot (<name>_menu_<ms>.png) at menu_shots seconds after; no game is started.
    public string menu { get; set; } = "";
    public List<double> menu_shots { get; set; } = new() { 1, 2, 4 };
    /// Objects to press one second after the menu opens, by GameObject name (its Button's
    /// onClick, else its Toggle switched on), in order, half a second apart.
    public List<string> menu_clicks { get; set; } = new();
    /// Performance run: once `perf_after` frames are recorded (towers placed, upgrades and the
    /// paragon investment done), every patch of this mod comes off (each patched call crosses into
    /// managed code: with thousands of bloons that alone would slow the game), the frame cap and
    /// vsync go, and <name>.perf gets a line per rendered frame, CPU / RAM once a second and an FPS
    /// summary at the end (format: docs/dev/research/recording-rules.md "Perf file format").
    /// InGame.OnVictory / Lose stay blocked (re-patched alone; `freeplay` still continues).
    /// `perf_spawn` (a BloonModel id) x `perf_spawn_count` is sent at once
    /// (UnityToSimulation.SpawnBloons, what the sandbox's send does) `perf_spawn_frame` frames in;
    /// the run ends 60 frames after they are all popped, after `perf_frames` frames, or once the
    /// round shown reaches `perf_until_round` (> 0).
    public bool perf { get; set; } = false;
    public int perf_after { get; set; } = 150;
    public int perf_frames { get; set; } = 3000;
    public string perf_spawn { get; set; } = "";
    public int perf_spawn_count { get; set; } = 0;
    public int perf_spawn_frame { get; set; } = 60;
    public int perf_until_round { get; set; } = 0;
    /// Outside perf: end the recording once round `until_round` (as shown) is finished.
    public int until_round { get; set; } = 0;
    /// A full game: ends ("defeat: lives") once lives reach 0 (Lose is blocked, so it would sit there).
    public bool end_on_defeat { get; set; } = false;
    /// Lives kept at this (Simulation.SetHealth, past the soft cap); negative leaves them.
    public double lives { get; set; } = -1;
    /// Saved games (ground truth for RustTD6's save / load, docs/dev/research/saved-games.md). At
    /// recorded frame `save_exit` (> 0) the game is left as the pause menu's Home does
    /// (InGame.QuitToMainMenu): "# save_exit" plus a snapshot of the live state ("# save_exit_*"
    /// lines) and whether the profile holds a save for the map (ProfileModel.HasSavedMap; the save
    /// is the one InGame.RoundEnd -> CreateMapSave wrote at the last round end).
    public int save_exit { get; set; } = 0;
    /// Or (> 0): leave at the first recorded frame after round `save_exit_round` (as shown) has
    /// ended, i.e. right after its RoundEnd wrote the save (rounds start on their own here).
    public int save_exit_round { get; set; } = 0;
    /// With save_exit_round: leave this many recorded frames after that round's end instead (a
    /// mid-round exit: the save is still the round end's, the round's progress since is lost).
    public int save_exit_delay { get; set; } = 0;
    /// After save_exit: back on the main menu, re-enter the map as its Continue does
    /// (ContinueGamePanel.ContinueClicked, VERIFIED-DECOMP 58.2 @0x180f783d0: InGameData.Editable
    /// .selectedDifficulty / selectedMode / gameType from the save's mapDifficulty / modeName /
    /// gameType, then UI.LoadGame(null, null, save, ...); the save from ProfileModel.GetSavedMap, as
    /// ContinueGamePanel.Initialise @0x180f784b0). "# save_continue" when it is pressed, then the
    /// loaded state ("# save_loaded*" lines: every tower with its ability cooldowns) at the loaded
    /// game's first frame, and recording goes on (frame numbers keep counting) to `frames`. Spec
    /// actions that name towers (upgrades, abilities by spec) belong before save_exit: the loaded
    /// towers are new objects. false: the recording ends on the main menu ("ok: exited").
    public bool save_continue { get; set; } = true;
    /// With save_continue: after the snapshot, start the next round (the save is between rounds).
    public bool save_start_round { get; set; } = true;
    /// With btd6_mods and save_continue: false leaves the package out of InGameData.modPackage on
    /// the continue (as the game's own Continue, which sets only map/mode/difficulty/gameType:
    /// ContinueGamePanel.ContinueClicked @0x180f783d0), true puts it back (ModLoadGamePatch).
    /// save_mod_between/mid (true) never loaded, 2026-12-17; the _nopkg variants try false.
    public bool save_mod_package { get; set; } = true;
    /// "continue" / "restart": once lives reach 0, InGame.Lose runs (only in these scenarios; it
    /// removes the map's save and opens the DefeatScreen), then that screen's button is pressed as
    /// its confirmation popup's OK does: DefeatScreen.RunContinue (VERIFIED-DECOMP 58.2 @0x180b73400:
    /// the bridge's ContinueAction; ContinueClick @0x180b72100's Monkey Money popup is skipped, so
    /// nothing is spent) / DefeatScreen.RunRestart (@0x180b73440). "# defeat" with a snapshot
    /// ("# defeat_*"), "# defeat_<action>" when pressed, the state that follows ("# defeat_after*")
    /// once a simulation runs again, then recording goes on to `frames` (a restart's new match
    /// keeps the frame numbers counting).
    public string defeat_action { get; set; } = "";
}

public class Recorder : MelonMod
{
    /// TargetSelectedPoint(OrDefault).SetTargetPosition on every point supplier of the tower.
    public static void SetPoint(Tower tw, TowerSpec spec, int k)
    {
        if (spec.point.Count != 2) return;
        var pos = new Il2CppAssets.Scripts.Simulation.SMath.Vector3(spec.point[0], spec.point[1], 0);
        var abs = tw.attackBehaviorsInDependants.list;
        int n = 0;
        for (int j = 0; j < abs.Count; j++)
        {
            var a = abs[j]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.TargetSelectedPoint>();
            if (a != null) { a.SetTargetPosition(pos, true); n++; continue; }
            var b = abs[j]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.TargetSelectedPointOrDefault>();
            if (b != null) { b.SetTargetPosition(pos, true); n++; }
        }
        MelonLogger.Msg($"tower {k} point {spec.point[0]},{spec.point[1]} on {n} suppliers");
    }

    internal static Scenario Sc;
    /// Set at the blocked victory of a `freeplay` scenario: the next frame starts the next round.
    internal static bool FreeplayKick;
    /// Freeplay entered (once per game); frames left to press a VictoryScreen's Freeplay button.
    internal static bool FreeplayEntered;
    internal static int FreeplayWatch;
    /// Set at the blocked victory: the Freeplay button's sequence runs on the next OnUpdate, outside
    /// Simulation.Simulate (the button is pressed between frames, never inside RoundEnd's OnVictory).
    internal static bool FreeplayPending;
    /// No-progress watchdog: a recording whose frame count stays put this many real seconds ends
    /// with "# end error: stuck" (diagnostics in the log) so one hang can't stall a batch.
    const float StuckSeconds = 60f;
    static int stuckFrame = -1;
    static float stuckSince;
    /// Spec index -> Tower.Id.Id of the tower that spec placed (start or late placement).
    internal static readonly Dictionary<int, int> SpecIds = new();
    /// Round-timed actions already done ("p k", "s k", "u k j", "a k j").
    internal static readonly HashSet<string> RoundDone = new();
    /// Result checks for queued bridge actions (ActivateAbility, SellRemoveable, OnInteractWithGizmo,
    /// InteractableClicked run when the simulation takes its input queue, after the call returns):
    /// each runs at the first SpecActions with Recorded >= due.
    internal static readonly List<(int due, Action act)> Later = new();

    /// The recorder's placement: InputManager.CreateTowerAt(pos, model, Invalid, insta false,
    /// ignoreInventoryChecks true, ignorePlacementChecks = !t.checked, editor false, -1, deductCash
    /// false, -1). (Unchecked or checked, it refuses when cash < cost: not an insta/editor tower.)
    internal static bool PlaceAt(Simulation sim, TowerSpec t, Il2CppAssets.Scripts.Models.Towers.TowerModel model)
    {
        int input = InGame.instance.bridge.GetInputId();
        bool ok = sim.GetInputManager(input).CreateTowerAt(new Il2CppAssets.Scripts.Simulation.SMath.Vector2(t.x, t.y), model, ObjectId.Invalid, false, true, !t.@checked, false, -1, false, -1);
        if (!ok && model != null)
        {
            // What InputManager.CreateTowerAt (@0x1812c1180) checks besides CanPlaceTowerAt: the player's
            // TowerInventory.HasInventory(model) (a hero not in the inventory is refused) and the cash.
            string inv = "?";
            try { inv = sim.GetTowerInventory(input)?.HasInventory(model).ToString() ?? "none"; } catch (Exception e) { inv = "err:" + e.GetType().Name; }
            Out?.WriteLine($"# place_check {t.id} {Recorded} inventory {inv} cash {sim.GetCash(-1)} cost {model.cost} hero {(model.IsHero() ? 1 : 0)}");
            MelonLogger.Msg($"SimRecorder placement {t.id} at {t.x},{t.y} frame {Recorded}: CreateTowerAt false; inventory {inv}, cash {sim.GetCash(-1)}, cost {model.cost}");
        }
        return ok;
    }

    /// A checked placement's "# checked k frame ok cash C" line (null for an unchecked one).
    internal static string CheckedLine(Simulation sim, int k, TowerSpec t, int frame, bool ok)
    {
        if (!t.@checked) return null;
        var line = $"# checked {k} {frame} {(ok ? 1 : 0)} cash {sim.GetCash(-1)}";
        MelonLogger.Msg($"SimRecorder checked placement {t.id} at {t.x},{t.y} frame {frame}: {(ok ? "accepted" : "refused")}, cash {sim.GetCash(-1)}");
        return line;
    }

    /// A spec id's TowerModel in this match's model. "X-000" is the base tower, whose model is
    /// named "X" (GetTowerFromId("DartMonkey-000") is null: CreateTowerAt(null) threw the
    /// NullReferenceException that ended every x_int_* / lg_* / rt_* scenario with a 0-0-0 tower
    /// at the start, and a late 0-0-0 placement was silently skipped).
    internal static Il2CppAssets.Scripts.Models.Towers.TowerModel ModelFor(Simulation sim, string id)
    {
        var m = sim.model.GetTowerFromId(id);
        if (m == null && id.EndsWith("-000")) m = sim.model.GetTowerFromId(id.Substring(0, id.Length - 4));
        if (m == null) MelonLogger.Error($"SimRecorder: no tower model {id}");
        return m;
    }

    internal static List<Tower> AllTowers(Simulation sim)
    {
        var l = sim.factory.GetFactory<Tower>().up.list;
        var r = new List<Tower>();
        for (int j = 0; j < l.Count; j++)
        {
            var tw = l[j];
            if (tw != null && !tw.IsDestroyed) r.Add(tw);
        }
        return r;
    }

    /// The placed towers that aren't sub-towers, in creation order (what "# sell" / "# upgrade" /
    /// "# merge" indices count, in the harness too).
    internal static List<Tower> Mains(Simulation sim)
    {
        var r = new List<Tower>();
        foreach (var tw in AllTowers(sim))
            if (tw.towerModel != null && !tw.towerModel.isSubTower) r.Add(tw);
        return r;
    }

    /// AbilitySpec.ui: the ability's CIData validTowerIds (null for an ability without a tower
    /// list): ("1"/"0" whether `target` is listed, or "-" with no target or no list; the listed
    /// towers' non-sub indices, or "-").
    internal static (string, string) UiValidTargets(Simulation sim, Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Abilities.Ability ab, Tower target)
    {
        var cid = ab.GetCustomInputData();
        if (cid == null) return ("-", "-");
        Il2CppSystem.Collections.Generic.List<ObjectId> ids = null;
        var r = cid.TryCast<Il2CppAssets.Scripts.Models.Towers.RedeployCIData>();
        if (r != null) ids = r.validTowerIds;
        var o = cid.TryCast<Il2CppAssets.Scripts.Models.Towers.OverclockCIData>();
        if (o != null) ids = o.validTowerIds;
        var d = cid.TryCast<Il2CppAssets.Scripts.Models.Towers.DoorGunnerCIData>();
        if (d != null) ids = d.validTowerIds;
        var b = cid.TryCast<Il2CppAssets.Scripts.Models.Towers.BloodSacrificeCIData>();
        if (b != null) ids = b.validTowerIds;
        var t = cid.TryCast<Il2CppAssets.Scripts.Models.Towers.TechBotCIData>();
        if (t != null) ids = t.validTowerIds;
        var h = cid.TryCast<Il2CppAssets.Scripts.Models.Towers.BeastHandlerCIData>();
        if (h != null) ids = h.validTowerIds;
        if (ids == null) return ("-", "-");
        var mains = Mains(sim);
        var parts = new List<string>();
        bool hit = false;
        for (int i = 0; i < ids.Count; i++)
        {
            int id = ids[i].Id;
            if (target != null && target.Id.Id == id) hit = true;
            int k = -1;
            for (int j = 0; j < mains.Count; j++) if (mains[j].Id.Id == id) { k = j; break; }
            parts.Add(k >= 0 ? k.ToString() : "id" + id);
        }
        return (target == null ? "-" : hit ? "1" : "0", parts.Count == 0 ? "-" : string.Join(",", parts));
    }

    /// AbilitySpec.ui: Support Chinook's drop check (see AbilitySpec.ui): CanPlaceTowerAt with a
    /// Duplicate of the picked tower's model, AreaType ice / waterMermonkey removed,
    /// isPrimedForRedeploy set, the tower itself ignored.
    internal static bool UiCanDrop(Tower tw, float x, float y)
    {
        if (tw == null) return false;
        var bridge = InGame.instance.bridge;
        var pm = tw.towerModel.Clone().Cast<Il2CppAssets.Scripts.Models.Towers.TowerModel>();
        var keep = new List<Il2CppAssets.Scripts.Models.Map.AreaType>();
        foreach (var at in pm.areaTypes)
            if (at != Il2CppAssets.Scripts.Models.Map.AreaType.ice && at != Il2CppAssets.Scripts.Models.Map.AreaType.waterMermonkey) keep.Add(at);
        pm.areaTypes = keep.ToArray();
        pm.isPrimedForRedeploy = true;
        return bridge.CanPlaceTowerAt(new UnityEngine.Vector2(x, y), pm, bridge.GetInputId(), tw.Id);
    }

    internal static int MainIndex(Simulation sim, Tower tw)
    {
        var m = Mains(sim);
        for (int i = 0; i < m.Count; i++)
            if (m[i].Id.Id == tw.Id.Id) return i;
        return -1;
    }

    internal static HashSet<int> TowerIds(Simulation sim)
    {
        var s = new HashSet<int>();
        foreach (var tw in AllTowers(sim)) s.Add(tw.Id.Id);
        return s;
    }

    /// Spec k's tower: the first new non-sub tower since `before`.
    internal static bool Remember(Simulation sim, int k, HashSet<int> before)
    {
        foreach (var tw in AllTowers(sim))
            if (!before.Contains(tw.Id.Id) && tw.towerModel != null && !tw.towerModel.isSubTower)
            {
                SpecIds[k] = tw.Id.Id;
                return true;
            }
        return false;
    }

    internal static Tower SpecTower(Simulation sim, int k)
    {
        if (!SpecIds.TryGetValue(k, out var id)) return null;
        foreach (var tw in AllTowers(sim))
            if (tw.Id.Id == id) return tw;
        return null;
    }

    /// The `knowledge` masks for Scenario.mk_nodes, from GameModel.allKnowledge.
    internal static string MasksOf(List<string> nodes)
    {
        var all = Game.instance.model.allKnowledge;
        var m = new ulong[6];
        foreach (var n in nodes)
        {
            Il2CppAssets.Scripts.Models.Knowledge.KnowledgeModel km = null;
            for (int i = 0; all != null && i < all.Length && km == null; i++)
                if (all[i] != null && string.Equals(all[i].name, n.Trim(), StringComparison.OrdinalIgnoreCase)) km = all[i];
            if (km == null) throw new Exception("unknown knowledge " + n);
            int c = (int)km.category;
            if (c < 0 || c >= m.Length || km.idx < 0 || km.idx > 63) throw new Exception($"knowledge {n}: category {c} idx {km.idx}");
            m[c] |= 1UL << km.idx;
            MelonLogger.Msg($"knowledge {km.name}: category {c} idx {km.idx}");
        }
        return string.Join(",", m.Select(x => x.ToString("x")));
    }
    /// Set once the mode is picked: ActiveKnowledgePatch replaces only the in-game knowledge.
    internal static bool MkArmed;
    internal static StreamWriter Out;
    internal static System.Collections.Generic.List<string> PreLines = new();
    public static System.Collections.Generic.List<string> LastAreas = new System.Collections.Generic.List<string>();
    internal static StreamWriter FxOut;
    /// `# herolevel` lines made while placing, written with the header.
    internal static readonly List<string> HeroLevelLines = new();
    static readonly HashSet<int> shotTaken = new();
    internal static readonly HashSet<string> weaponNamed = new();
    internal static int Recorded;
    static int phase, wait;
    /// Scenario.save_exit / defeat_action progress (phases 10-12).
    static bool saveExited, defeatSeen;
    /// save_exit: the pause menu is opened on purpose (NoPauseMenuPatch lets it through).
    internal static bool AllowPause;
    static IntPtr loadSim;
    static int loadWait;
    static double loadHealth;
    static int saveExitAt = -1;
    static IntPtr defeatSim;
    /// Setting up or recording a scenario (phases 1 and 2): no pause menu then (NoPauseMenuPatch).
    internal static bool Running => Sc != null && (phase == 1 || phase == 2);
    /// The simulation phase 1 is settling on, and since when (real seconds): a custom map's game
    /// replaces its first simulation after the scene loads, and with an unlimited frame rate the
    /// 180-frame settle took 0.4 s (custommap_zmywrov_bomb_040: towers placed into the first one,
    /// ids 31 / 54, none in the recording).
    static IntPtr settleSim;
    static float settleSince;
    /// Phase 2's first frame checks the placed towers are still in the simulation.
    static bool checkPlaced;
    /// PropsCreatedPatch: the map's props are in (custom maps place only after).
    internal static bool PropsCreated;
    internal static float PropsCreatedAt;
    static string dir;
    static readonly HashSet<int> preShotsDone = new();
    static bool menu, pressed;
    // Scenario.custom_map: the game's download task while it runs.
    static Il2CppSystem.Threading.Tasks.Task<Il2CppAssets.Scripts.Models.ContentBrowser.IContentBrowserData> customTask;
    static Il2CppSystem.Threading.Tasks.Task<Il2CppAssets.Scripts.Models.ContentBrowser.IContentBrowserData> modTask;
    static int modWait;
    /// The scenario's btd6_mods package (ModLoadGamePatch puts it in InGameData.modPackage).
    internal static Il2CppAssets.Scripts.Unity.GameEditor.Modding.ModPackageModel ModPackage;
    static int shots;
    /// Batch mode (record.sh RECORD_BATCH): no scenario.json, but UserData/SimRecorder/batch/*.json,
    /// played in name order in one launch. Each file is deleted once its recording is done; the next
    /// starts from the main menu (InGame.QuitToMainMenu) with the per-scenario state reset.
    static bool batch;
    static string batchFile;
    /// UserData/SimRecorder/speed.txt (record.sh RECORD_SPEED): TimeManager.replayTimeScaleMultiplier
    /// while recording (TimeManager.Update @0x180c09810: Time.timeScale = replayTimeScaleMultiplier x
    /// fast forward scale, clamped) and no frame cap. The simulation's own steps are unchanged; the
    /// recorder's timed actions run inside Simulation.Simulate by recorded frame.
    static double Speed = 1;

    public override void OnSceneWasInitialized(int buildIndex, string sceneName)
    {
        LoggerInstance.Msg($"scene {buildIndex} {sceneName}");
        if (sceneName == "MainMenuUi") menu = true;
        if (sceneName == "LoadingUI") pressed = true;
        if (sceneName == "DefeatUI" && phase == 2 && string.IsNullOrEmpty(Sc.end)) Done("defeat");
        // A won game (OnVictory blocked) still opens the rewards scene (insta monkey reward) and
        // pauses the game until the stuck check fires 60 s later: end the recording there.
        if (sceneName == "RewardsUI" && phase == 2 && string.IsNullOrEmpty(Sc.end) && !Sc.freeplay) Done("victory");
    }

    public override void OnInitializeMelon()
    {
        dir = Path.Combine(MelonLoader.Utils.MelonEnvironment.UserDataDirectory, "SimRecorder");
        Directory.CreateDirectory(dir);
        var path = Path.Combine(dir, "scenario.json");
        if (!File.Exists(path))
        {
            batch = NextBatchFile() != null;
            if (!batch)
            {
                LoggerInstance.Msg("no scenario.json; idle");
                phase = -1;
                return;
            }
        }
        try
        {
            var sp = Path.Combine(dir, "speed.txt");
            if (File.Exists(sp)) Speed = Math.Max(1, double.Parse(File.ReadAllText(sp).Trim(), CultureInfo.InvariantCulture));
        }
        catch (Exception e) { LoggerInstance.Msg("speed.txt: " + e.Message); }
        if (batch)
        {
            batchFile = NextBatchFile();
            Sc = JsonSerializer.Deserialize<Scenario>(File.ReadAllText(batchFile));
        }
        else
            Sc = JsonSerializer.Deserialize<Scenario>(File.ReadAllText(path));
        // Keep simulating while the window is in the background.
        Application.runInBackground = true;
        // Recording runs are silent (user's rule): AudioListener.volume is runtime only, the player's
        // saved BTD6 audio settings stay as they are. Not when idle (no scenario.json): normal play.
        AudioListener.volume = 0f;
        LoggerInstance.Msg($"scenario {Sc.name}: {Sc.map} {Sc.difficulty} round {Sc.round}, {Sc.towers.Count} towers, {Sc.frames} frames" + (batch ? " (batch)" : "") + (Speed > 1 ? $" speed {Speed}" : ""));
    }

    static string NextBatchFile()
    {
        var bd = Path.Combine(dir, "batch");
        if (!Directory.Exists(bd)) return null;
        var files = Directory.GetFiles(bd, "*.json");
        if (files.Length == 0) return null;
        Array.Sort(files, StringComparer.Ordinal);
        return files[0];
    }

    // The next batch scenario: everything one recording leaves behind goes, as a fresh launch has it.
    void ResetForNext()
    {
        FreeplayKick = false;
        FreeplayEntered = false;
        FreeplayWatch = 0;
        FreeplayPending = false;
        stuckFrame = -1;
        customTask = null;
        modTask = null;
        modWait = 0;
        ModPackage = null;
        SpecIds.Clear();
        checkPlaced = false;
        PropsCreated = false;
        saveExited = false;
        AllowPause = false;
        loadSim = IntPtr.Zero;
        saveExitAt = -1;
        defeatSeen = false;
        defeatSim = IntPtr.Zero;
        RoundDone.Clear();
        Later.Clear();
        MkArmed = false;
        Recorded = 0;
        PreLines.Clear();
        LastAreas.Clear();
        HeroLevelLines.Clear();
        shotTaken.Clear();
        weaponNamed.Clear();
        stageFailed.Clear();
        stageStarted.Clear();
        probe = true;
        baked = null;
        ending = false;
        shots = 0;
        perfStarted = perfSpawned = false;
        perfFrames = perfEmpty = 0;
        ZoneProbe.Done = false;
        HitStack.Count = 0;
        SimulatePatch.Reset();
        SyncedRandomLog.Reset();
        Il2CppAssets.Scripts.Simulation.TimeManager.FastForwardActive = false;
    }

    // Phase 40: out of the finished game to the main menu; phase 41: once there, the next scenario.
    void BatchStep()
    {
        if (phase == 40)
        {
            if (++wait < 30) return;
            menu = false;
            pressed = true;
            var ig = InGame.instance;
            if (ig != null)
            {
                var q = typeof(InGame).GetMethod("QuitToMainMenu");
                var ps = q.GetParameters();
                var args = new object[ps.Length];
                for (int k = 0; k < ps.Length; k++)
                    args[k] = ps[k].HasDefaultValue ? ps[k].DefaultValue : (ps[k].ParameterType.IsValueType ? Activator.CreateInstance(ps[k].ParameterType) : null);
                LoggerInstance.Msg("batch: QuitToMainMenu(" + string.Join(", ", ps.Select(x => x.ParameterType.Name)) + ")");
                // A throw here is logged as a batch line, not a second scenario result (Done already ran).
                try { q.Invoke(ig, args); }
                catch (Exception e) { LoggerInstance.Msg("batch: QuitToMainMenu threw " + (e.InnerException ?? e).GetType().Name + ": " + (e.InnerException ?? e).Message.Split('\n')[0]); }
            }
            phase = 41;
            wait = 0;
            return;
        }
        if (++wait > 60 * 120) { LoggerInstance.Msg("batch: no main menu; quitting"); Application.Quit(); phase = -1; return; }
        if (!menu || InGame.instance != null) return;
        ResetForNext();
        batchFile = NextBatchFile();
        if (batchFile == null) { Application.Quit(); phase = -1; return; }
        Sc = JsonSerializer.Deserialize<Scenario>(File.ReadAllText(batchFile));
        LoggerInstance.Msg($"scenario {Sc.name}: {Sc.map} {Sc.difficulty} round {Sc.round}, {Sc.towers.Count} towers, {Sc.frames} frames (batch)" + (Speed > 1 ? $" speed {Speed}" : ""));
        phase = 0;
        // (phase 0 waits 900 frames on the menu after a launch; the menu has settled by now.)
        wait = 600;
    }

    public override void OnUpdate()
    {
        if (phase < 0) return;
        Application.runInBackground = true;
        if (AudioListener.volume != 0f) AudioListener.volume = 0f;
        try
        {
            Step();
        }
        catch (Exception e)
        {
            LoggerInstance.Error("SimRecorder: " + e);
            // (The stack also to <name>.err: Latest.log is overwritten by the next launch.)
            try { File.WriteAllText(Path.Combine(dir, (Sc?.name ?? "scenario") + ".err"), e.ToString()); } catch (Exception) { }
            Done("error: " + e.GetType().Name + ": " + e.Message + " @ " + (e.StackTrace ?? "").Split('\n').FirstOrDefault()?.Trim());
        }
    }

    void Step()
    {
        if (phase >= 40) { BatchStep(); return; }
        if (phase == 2 && Speed > 1 && !Sc.fx && !Sc.perf)
        {
            Il2CppAssets.Scripts.Simulation.TimeManager.replayTimeScaleMultiplier = Speed;
            if (QualitySettings.vSyncCount != 0) QualitySettings.vSyncCount = 0;
            if (Application.targetFrameRate != -1) Application.targetFrameRate = -1;
        }
        // While waiting, a picture of the game's frame every 20 s (UserData/SimRecorder/wait_N.png).
        if (phase < 2 && Time.frameCount % 1200 == 0 && shots++ < 30)
        {
            // What's on screen: active objects named like popups / panels.
            var names = new List<string>();
            foreach (var t in UnityEngine.Object.FindObjectsOfType<RectTransform>())
            {
                var n = t.gameObject.name;
                if (t.gameObject.activeInHierarchy && (n.Contains("Popup") || n.Contains("Panel") || n.Contains("Screen")) && names.Count < 40)
                    names.Add(n);
            }
            LoggerInstance.Msg("on screen: " + string.Join(", ", names));
        }
        if (phase == 2 && !ending && Sc != null)
        {
            float now = Time.realtimeSinceStartup;
            // (A perf run's patches are off: Recorded stops; its rendered frames count instead.)
            int progress = perfStarted ? perfFrames : Recorded;
            if (progress != stuckFrame) { stuckFrame = progress; stuckSince = now; }
            else if (now - stuckSince > StuckSeconds)
            {
                LogStuck();
                Done("error: stuck");
                return;
            }
        }
        switch (phase)
        {
            case 0: // main menu up? Press Play on the title screen until it is.
                // The mod loader's startup popup (and similar notices) wait for Continue / OK.
                if (!menu && Time.frameCount % 120 == 0)
                {
                    foreach (var btn in UnityEngine.Object.FindObjectsOfType<UnityEngine.UI.Button>())
                    {
                        if (!btn.gameObject.activeInHierarchy || !btn.interactable) continue;
                        var label = btn.GetComponentInChildren<Il2CppTMPro.TMP_Text>();
                        var text = label == null ? "" : label.text.Trim().ToLowerInvariant();
                        if (text == "continue" || text == "ok")
                        {
                            LoggerInstance.Msg($"pressing '{label.text}' ({btn.gameObject.name})");
                            btn.onClick.Invoke();
                        }
                    }
                }
                if (!menu && ++wait % 180 == 0 && !pressed)
                {
                    var title = UnityEngine.Object.FindObjectOfType<Il2CppAssets.Scripts.Unity.Scenes.TitleScreen>();
                    if (title != null)
                    {
                        LoggerInstance.Msg("title screen: Play");
                        title.OnPlayButtonClicked();
                    }
                }
                // A mode's "first time" intro panel left over the main menu (a scenario that quit in
                // its first second, before the game it opened had loaded): the menu never counts as
                // ready under it. In a game it is harmless and stays untouched (InGame.instance set).
                if (Time.frameCount % 120 == 0 && InGame.instance == null)
                {
                    var ftp = UnityEngine.GameObject.Find("FirstTimePanel(Clone)");
                    if (ftp != null && ftp.activeInHierarchy)
                    {
                        var b = ftp.GetComponentsInChildren<UnityEngine.UI.Button>().FirstOrDefault(x => x.interactable && x.gameObject.activeInHierarchy);
                        LoggerInstance.Msg("first-time panel over the menu: " + (b != null ? "pressing " + b.gameObject.name : "hiding it"));
                        if (b != null) b.onClick.Invoke(); else ftp.SetActive(false);
                    }
                }
                if (!menu) return;
                if (UI.instance == null || InGame.instance != null || Game.instance == null || Game.instance.model == null) return;
                var mm = Il2CppAssets.Scripts.Unity.Menu.MenuManager.instance;
                if (mm == null || mm.IsTransitioning) return;
                // Main menu announcements (Frontier Legends etc.): their own Close buttons.
                if (Time.frameCount % 60 == 0) ClosePopups();
                if (++wait < 900) return;
                if (!string.IsNullOrEmpty(Sc.menu))
                {
                    Out = new StreamWriter(Path.Combine(dir, Sc.name + ".rec"), false, new UTF8Encoding(false));
                    Out.WriteLine("# SimRecorder " + Sc.name + " menu=" + Sc.menu);
                    LoggerInstance.Msg("opening " + Sc.menu);
                    mm.OpenMenu(Sc.menu, null, false);
                    phase = 30;
                    MelonCoroutines.Start(MenuShots());
                    return;
                }
                // A map given by any case (an export key such as "intheloop"): the game's own id.
                try
                {
                    var items = Il2CppAssets.Scripts.Data.GameData.Instance.mapSet.Maps.items;
                    for (int k = 0; items != null && k < items.Length; k++)
                        if (items[k] != null && string.Equals(items[k].id, Sc.map, StringComparison.OrdinalIgnoreCase)) { Sc.map = items[k].id; break; }
                }
                catch (Exception e) { LoggerInstance.Msg("map id lookup: " + e.Message); }
                // Before any load (mods, custom maps, bosses too): the scenario's Double Cash / Fast Track.
                SetProfileExtras();
                if (Sc.btd6_mods != null && Sc.btd6_mods.Count > 0 && ModPackage == null)
                {
                    if (Sc.btd6_mods.Count > 1) { Done("error: btd6_mods: one mod per recording (InGameData.modPackage holds one package)"); return; }
                    if (!string.IsNullOrEmpty(Sc.boss) || !string.IsNullOrEmpty(Sc.custom_map)) { Done("error: btd6_mods: not with boss or custom_map"); return; }
                    var code = Sc.btd6_mods[0].Trim();
                    if (modTask == null)
                    {
                        try
                        {
                            var ctT = typeof(Il2CppNinjaKiwi.GUTS.Models.ContentBrowser.ContentType);
                            var ct = (Il2CppNinjaKiwi.GUTS.Models.ContentBrowser.ContentType)Enum.Parse(ctT, "Mod", true);
                            LoggerInstance.Msg($"btd6 mod {code}: downloading (ContentType {ct})");
                            modTask = Il2CppAssets.Scripts.Unity.UI_New.ChallengeEditor.PlayerContentManager.DownloadContentData(code, ct, false);
                            modWait = 0;
                        }
                        catch (Exception e) { Done("error: btd6 mod download: " + e.Message); return; }
                    }
                    if (!modTask.IsCompleted)
                    {
                        if (++modWait % 600 == 0) LoggerInstance.Msg($"btd6 mod {code}: still downloading");
                        if (modWait > 60 * 90) Done("error: btd6 mod download timed out");
                        return;
                    }
                    if (modTask.IsFaulted || modTask.IsCanceled) { Done("error: btd6 mod download failed: " + (modTask.Exception?.ToString() ?? "canceled").Split('\n')[0]); return; }
                    try
                    {
                        var data = modTask.Result;
                        ModPackage = data?.TryCast<Il2CppAssets.Scripts.Models.ContentBrowser.ModContentModel>()?.modPackage
                            ?? data?.TryCast<Il2CppAssets.Scripts.Unity.GameEditor.Modding.ModPackageModel>();
                        if (ModPackage == null) { Done($"error: btd6 mod {code}: no package ({(data == null ? "null" : data.Cast<Il2CppSystem.Object>().GetIl2CppType().Name)})"); return; }
                        LoggerInstance.Msg($"btd6 mod {code}: package ({data.Cast<Il2CppSystem.Object>().GetIl2CppType().Name})");
                    }
                    catch (Exception e) { Done("error: btd6 mod package: " + e); return; }
                }
                if (!string.IsNullOrEmpty(Sc.custom_map))
                {
                    try
                    {
                        var ctT = typeof(Il2CppNinjaKiwi.GUTS.Models.ContentBrowser.ContentType);
                        var ct = (Il2CppNinjaKiwi.GUTS.Models.ContentBrowser.ContentType)Enum.Parse(ctT, "Map", true);
                        LoggerInstance.Msg($"custom map {Sc.custom_map}: downloading (ContentType {ct}; names {string.Join(",", Enum.GetNames(ctT))})");
                        customTask = Il2CppAssets.Scripts.Unity.UI_New.ChallengeEditor.PlayerContentManager.DownloadContentData(Sc.custom_map, ct, false);
                    }
                    catch (Exception e) { Done("error: custom map download: " + e.Message); return; }
                    phase = 6;
                    wait = 0;
                    break;
                }
                if (!string.IsNullOrEmpty(Sc.boss))
                {
                    // A boss event game as BossEventScreenPlayPanel.StartNewSinglePlayerGame (@0x1809be890)
                    // starts one: InGameData.CreateNewInstance, SetupBoss(eventId, bossType, elite,
                    // ranked, spawnRounds, DailyChallengeModel, scoringType) (@0x180a9c010), UI.LoadGame.
                    // The event's DailyChallengeModel comes from the server; here
                    // DailyChallengeModel.CreateDefaultEditorModel (every tower, no limits) with the
                    // scenario's map, difficulty and mode.
                    try
                    {
                        var bt = SetupBossGame(Sc.map, Sc.difficulty, Sc.mode);
                        var load = typeof(UI).GetMethod("LoadGame");
                        var lps = load.GetParameters();
                        LoggerInstance.Msg("LoadGame(" + string.Join(", ", lps.Select(x => x.ParameterType.Name + " " + x.Name)) + ")");
                        var largs = new object[lps.Length];
                        for (int k = 0; k < lps.Length; k++)
                        {
                            var t = lps[k].ParameterType;
                            // (StartNewSinglePlayerGame passes 0, 0, 0, false, true, 0.)
                            largs[k] = t == typeof(bool) ? (object)(k == 4) : (t.IsValueType ? Activator.CreateInstance(t) : null);
                        }
                        LoggerInstance.Msg($"boss game: {bt} elite {Sc.boss_elite} on {Sc.map} {Sc.difficulty} {Sc.mode}");
                        load.Invoke(UI.instance, largs);
                        phase = 1;
                        wait = 0;
                        break;
                    }
                    catch (Exception e) { Done("boss setup: " + e); return; }
                }
                if (Sc.mk_nodes != null && Sc.mk_nodes.Count > 0)
                {
                    try
                    {
                        Sc.mk_masks = MasksOf(Sc.mk_nodes);
                        Sc.mk = true;
                        LoggerInstance.Msg("mk_nodes masks " + Sc.mk_masks);
                    }
                    catch (Exception e) { Done("error: " + e.Message); return; }
                }
                var d = InGameData.Editable;
                d.selectedMap = Sc.map;
                d.selectedDifficulty = Sc.difficulty;
                if (Sc.save_exit > 0 || Sc.save_exit_round > 0) ClearMapSaves();
                LoggerInstance.Msg("opening ModeSelectUI for " + Sc.map + " " + Sc.difficulty);
                mm.OpenMenu("ModeSelectUI", null, false);
                phase = 5;
                wait = 0;
                break;
            case 6: // a custom map's document: then start it as the Content Browser's Play does
            {
                if (customTask == null) { Done("error: custom map: no download"); return; }
                if (!customTask.IsCompleted)
                {
                    if (++wait % 600 == 0) LoggerInstance.Msg($"custom map {Sc.custom_map}: still downloading");
                    if (wait > 60 * 90) Done("error: custom map download timed out");
                    return;
                }
                var task = customTask;
                customTask = null;
                if (task.IsFaulted || task.IsCanceled)
                {
                    Done("error: custom map download failed: " + (task.Exception?.ToString() ?? "canceled").Split('\n')[0]);
                    return;
                }
                try
                {
                    var data = task.Result;
                    var me = data?.TryCast<Il2CppAssets.Scripts.Models.ContentBrowser.MapEditorModel>();
                    var cmm = me?.customMapModel;
                    if (cmm == null) { Done($"error: custom map {Sc.custom_map}: no map document ({(data == null ? "null" : data.Cast<Il2CppSystem.Object>().GetIl2CppType().Name)})"); return; }
                    LoggerInstance.Msg($"custom map {Sc.custom_map}: '{me.name}' (document mode {me.mode}, difficulty {me.difficulty}); paths {cmm.PathData?.Count ?? -1}, areas {cmm.AreaData?.Count ?? -1}");
                    InGameData.CreateNewInstance();
                    var setup = typeof(InGameData).GetMethod("SetupMapEditorPlayMode");
                    var ps = setup.GetParameters();
                    LoggerInstance.Msg("SetupMapEditorPlayMode(" + string.Join(", ", ps.Select(x => x.ParameterType.Name + " " + x.Name)) + ")");
                    var args = new object[ps.Length];
                    int strs = 0;
                    for (int k = 0; k < ps.Length; k++)
                    {
                        var t = ps[k].ParameterType;
                        if (t == cmm.GetType()) args[k] = cmm;
                        else if (t == typeof(string)) args[k] = strs++ == 0 ? Sc.mode : Sc.difficulty;
                        else if (t.IsEnum) args[k] = Enum.ToObject(t, 0);
                        else args[k] = t.IsValueType ? Activator.CreateInstance(t) : null;
                    }
                    setup.Invoke(InGameData.Editable, args);
                    var load = typeof(UI).GetMethod("LoadGame");
                    var lps = load.GetParameters();
                    // (StartNewGame: LoadGame(null, null, null, false, false) for someone else's map.)
                    var largs = lps.Select(x => x.ParameterType == typeof(bool) ? (object)false : (x.ParameterType.IsValueType ? Activator.CreateInstance(x.ParameterType) : null)).ToArray();
                    LoggerInstance.Msg($"custom map game: {Sc.custom_map} selectedMap {InGameData.Editable.selectedMap} {Sc.difficulty} {Sc.mode}");
                    MkArmed = Sc.mk;
                    load.Invoke(UI.instance, largs);
                }
                catch (Exception e) { Done("error: custom map setup: " + e); return; }
                phase = 1;
                wait = 0;
                break;
            }
            case 5: // the mode screen: pick the mode as a click does
                var ms = UnityEngine.Object.FindObjectOfType<Il2CppAssets.Scripts.Unity.UI_New.Main.ModeSelect.ModeScreen>();
                if (ms == null || Il2CppAssets.Scripts.Unity.Menu.MenuManager.instance.IsTransitioning) { if (++wait > 60 * 60) Done("no mode screen"); return; }
                if (++wait < 120) return;
                LoggerInstance.Msg("mode " + Sc.mode);
                MkArmed = Sc.mk;
                ms.OnModeSelected(Sc.mode, false);
                phase = 1;
                wait = 0;
                break;
            case 1: // in game and simulating?
                if (++wait % 600 == 0)
                    LoggerInstance.Msg($"waiting for game: InGame={InGame.instance != null} bridge={InGame.instance?.bridge != null} sim={InGame.instance?.bridge?.simulation != null}");
                if (wait > 60 * 180) { Done("timeout waiting for the map"); return; }
                if (InGame.instance == null || InGame.instance.bridge == null || InGame.instance.bridge.simulation == null) return;
                if (wait < 180) wait = 180;
                if (InGame.instance.bridge.simulation.Pointer != settleSim)
                {
                    settleSim = InGame.instance.bridge.simulation.Pointer;
                    settleSince = Time.realtimeSinceStartup;
                    wait = 180;
                }
                // Before the round starts (track arrows): screenshots at pre_shots milliseconds after the
                // simulation appeared, each once; the round start waits for the last.
                {
                    int preMs = (int)((Time.realtimeSinceStartup - settleSince) * 1000f);
                    int last = 0;
                    foreach (var ps in Sc.pre_shots)
                    {
                        last = Math.Max(last, ps);
                        if (preMs >= ps && preShotsDone.Add(ps)) MelonCoroutines.Start(Shot(Path.Combine(dir, Sc.name + "_pre_" + ps + ".png")));
                    }
                    if (preMs < last + 300) { ++wait; return; }
                }
                if (++wait < 360) return;
                // (Custom maps: 3 s of the same simulation, whatever the frame rate, and 1 s past
                // PropManager.CreateProps: towers placed before the props went in were sold by their
                // areas at frame 0, custommap_zfuydad_dart_bomb_020 / custommap_zfgtgvp_sub_dart_020.)
                if (!string.IsNullOrEmpty(Sc.custom_map))
                {
                    if (Time.realtimeSinceStartup - settleSince < 3f) return;
                    if (!PropsCreated)
                    {
                        if (wait % 600 == 0) LoggerInstance.Msg("custom map: waiting for PropManager.CreateProps");
                        if (Time.realtimeSinceStartup - settleSince > 60f) { Done("error: custom map props never created"); return; }
                        return;
                    }
                    if (Time.realtimeSinceStartup - PropsCreatedAt < 1f) return;
                }
                var sim = InGame.instance.bridge.simulation;
                if (Sc.cash >= 0) sim.SetCash(Sc.cash, -1);
                // Plenty of lives so a leak doesn't end the recording; fast forward (the
                // simulation steps the same, just more per frame).
                sim.MaxHealth = 1000000f;
                sim.MaxSoftcapHealth = 1000000f;
                sim.SetHealth(1000000f, true);
                if (Sc.fast) Il2CppAssets.Scripts.Simulation.TimeManager.FastForwardActive = true;
                if (Sc.map_actions.Count > 0)
                    try { MapActions.List(sim, HeroLevelLines); }
                    catch (Exception e) { LoggerInstance.Error("map items: " + e); }
                for (int ti = 0; ti < Sc.towers.Count; ti++)
                {
                    var t = Sc.towers[ti];
                    if (t.place_frame >= 0 || t.place_round > 0) continue;
                    // This match's own (mutated) model, as the placement UI uses.
                    var model = ModelFor(sim, t.id);
                    if (model == null) { Done($"error: no tower model {t.id}"); return; }
                    var before = TowerIds(sim);
                    // (A throw in either placement call used to end the whole run as "error: ..."
                    // (a null model did: "X-000" ids, see ModelFor); now that tower alone is logged,
                    // "# placeerr k type", and left out ("# refused k") when no tower was made.)
                    string err = null;
                    bool ok = false;
                    try { ok = PlaceAt(sim, t, model); }
                    catch (Exception e) { err = e.GetType().Name; LoggerInstance.Error($"place {ti} {t.id}: {e}"); }
                    LoggerInstance.Msg($"placed {t.id} at {t.x},{t.y}: {ok}");
                    if (CheckedLine(sim, ti, t, -1, ok) is string cl) HeroLevelLines.Add(cl);
                    // CHIMPS refuses some towers in the UI's placement (Banana Farm: no income);
                    // the simulation's own TowerManager.CreateTower makes it anyway, as the clone's
                    // harness does.
                    // (Refused and not forced: the game has no such tower; "# refused k" so the harness
                    // leaves it out too.)
                    // (A checked placement the game refused is never forced.)
                    if (!ok && (!Sc.forcePlace || t.@checked)) HeroLevelLines.Add($"# refused {ti}");
                    if (!ok && Sc.forcePlace && !t.@checked)
                    {
                        // (The harness gives a forced tower Position.z 0 and no area: "# forced k".)
                        HeroLevelLines.Add($"# forced {ti}");
                        try
                        {
                            var made = sim.towerManager.CreateTower(model, new Il2CppAssets.Scripts.Simulation.SMath.Vector3(t.x, t.y, 0f), InGame.instance.bridge.GetInputId(), ObjectId.Invalid, ObjectId.Invalid, null, false, false, 0f, false, -1, -1);
                            LoggerInstance.Msg($"forced {t.id} at {t.x},{t.y}: {made != null}");
                        }
                        catch (Exception e) { err = e.GetType().Name; LoggerInstance.Error($"force {ti} {t.id}: {e}"); }
                    }
                    bool have = Remember(sim, ti, before);
                    if (err != null)
                    {
                        HeroLevelLines.Add($"# placeerr {ti} {err} {(have ? "made" : "none")}");
                        if (!have && Sc.forcePlace) HeroLevelLines.Add($"# refused {ti}");
                    }
                }
                // Targeting modes, in placement order (the factory's list keeps creation order).
                var placed = sim.factory.GetFactory<Tower>().up.list;
                // Read-only: where each start tower stands as the map sees it, "# placedarea k towerId
                // areaPlacedOn areaName z" (a forced tower has areaPlacedOn -1: no area buffs, no
                // suspension, it doesn't ride a moving area).
                try
                {
                    for (int k = 0; k < placed.Count; k++)
                    {
                        var pt = placed[k];
                        if (pt == null || pt.IsDestroyed) continue;
                        string an = "-";
                        try { an = AreaProbe.Name(pt.GetAreaTowerIsPlacedOn()); } catch (System.Exception e) { an = "err " + e.GetType().Name; }
                        HeroLevelLines.Add($"# placedarea {k} {pt.Id.Id} {pt.areaPlacedOn} {an?.Replace(' ', '_')} {Recorder.F(pt.Position.Z)}");
                    }
                }
                catch (System.Exception e) { HeroLevelLines.Add("# placedarea err " + e.GetType().Name); }
                // Each spec's own tower (placed[k] counted sub-towers too: a Beast Handler's beast
                // put every later spec one off, "tower k is not a hero"); null if it has none (yet).
                var specT = new Tower[Sc.towers.Count];
                for (int k = 0; k < Sc.towers.Count; k++) specT[k] = SpecTower(sim, k);
                // Hero levels: Hero.UpgradeToLevel(level, input, no effect, tiers counted).
                for (int k = 0; k < Sc.towers.Count; k++)
                {
                    if (Sc.towers[k].level <= 1 || specT[k] == null) continue;
                    Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Hero hero = null;
                    var tbs = specT[k].Behaviors.list;
                    for (int j = 0; j < tbs.Count && hero == null; j++)
                        hero = tbs[j]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Hero>();
                    if (hero == null) throw new Exception("tower " + k + " is not a hero");
                    bool up;
                    try { up = hero.UpgradeToLevel(Sc.towers[k].level, InGame.instance.bridge.GetInputId(), false, false); }
                    catch (Exception e) { LoggerInstance.Error($"hero level {k}: {e}"); HeroLevelLines.Add($"# herolevelerr {k} {e.GetType().Name}"); continue; }
                    LoggerInstance.Msg($"tower {k} hero level {Sc.towers[k].level}: {up} -> {specT[k].towerModel.name}");
                    HeroLevelLines.Add($"# herolevel {k} {Sc.towers[k].level} {specT[k].towerModel.name} xp {Recorder.F(hero.xp)}");
                }
                for (int k = 0; k < Sc.towers.Count; k++)
                {
                    var name = Sc.towers[k].target;
                    if (string.IsNullOrEmpty(name) || specT[k] == null) continue;
                    // The tower model's own TargetType whose id is the mode's name.
                    Il2CppAssets.Scripts.Models.Towers.TargetType tt = null;
                    var tts = specT[k].towerModel.targetTypes;
                    for (int j = 0; j < tts.Length; j++)
                        if (tts[j].id == name) tt = tts[j];
                    if (tt == null)
                    {
                        // A scenario error, not a recorder crash: the tower's own modes listed.
                        var have = new List<string>();
                        for (int j = 0; j < tts.Length; j++) have.Add(tts[j].id);
                        Done($"error: scenario: tower {k} {Sc.towers[k].id} has no target {name} (has {string.Join(",", have)})");
                        return;
                    }
                    specT[k].SetTargetType(tt);
                    LoggerInstance.Msg($"tower {k} target {name}");
                }
                // Camo priority: every TargetCamo supplier on the tower's attacks.
                for (int k = 0; k < Sc.towers.Count; k++)
                {
                    if (!Sc.towers[k].camo || specT[k] == null) continue;
                    var abs = specT[k].attackBehaviorsInDependants.list;
                    int n = 0;
                    for (int j = 0; j < abs.Count; j++)
                    {
                        var tc = abs[j]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.TargetCamo>();
                        if (tc == null) continue;
                        tc.prioritiseCamo = true;
                        n++;
                    }
                    LoggerInstance.Msg($"tower {k} camo priority on {n} suppliers");
                }
                // Left hand: the tower menu's theme action, as the hand button sends it.
                for (int k = 0; k < Sc.towers.Count; k++)
                {
                    if (!Sc.towers[k].flip || specT[k] == null) continue;
                    specT[k].OnTsmThemeAction("UseLeftHand", null);
                    LoggerInstance.Msg($"tower {k} left hand");
                }
                for (int k = 0; k < Sc.towers.Count; k++)
                    if (specT[k] != null) Recorder.SetPoint(specT[k], Sc.towers[k], k);
                DumpMap(sim);
                if (Sc.mkdump)
                {
                    try { ModelDiff.Dump(Game.instance.model, sim.model, Path.Combine(dir, Sc.name + ".mkdump")); }
                    catch (Exception e) { LoggerInstance.Msg("mkdump failed: " + e); }
                }
                // Each placed tower's own model (Tower.towerModel) against Simulation.model's by name:
                // what placement changes ("MD tower path model placed"), to <name>.mkplaced.
                if (Sc.mkdump || Sc.mk)
                {
                    try
                    {
                        var pl = new List<(Il2CppAssets.Scripts.Models.Towers.TowerModel, Il2CppAssets.Scripts.Models.Towers.TowerModel)>();
                        for (int k = 0; k < placed.Count; k++)
                            if (placed[k] != null && placed[k].towerModel != null)
                                pl.Add((sim.model.GetTowerFromId(placed[k].towerModel.name), placed[k].towerModel));
                        ModelDiff.DumpPairs(pl, Path.Combine(dir, Sc.name + ".mkplaced"));
                    }
                    catch (Exception e) { LoggerInstance.Msg("mkplaced failed: " + e); }
                }
                Out = new StreamWriter(Path.Combine(dir, Sc.name + ".rec"), false, new UTF8Encoding(false));
                Out.WriteLine($"# SimRecorder {Sc.name} map={Sc.map} difficulty={Sc.difficulty} round={Sc.round} mode={Sc.mode}" + (string.IsNullOrEmpty(Sc.custom_map) ? "" : $" custom_map={Sc.custom_map}")
                    + (Sc.btd6_mods == null || Sc.btd6_mods.Count == 0 ? "" : " btd6_mods=" + string.Join(",", Sc.btd6_mods.Select(c => c.Trim()))));
                // GameModel.randomSeed seeds Simulation.syncedRandom / unsyncedRandom
                // (Simulation.Initialise: two BufferedRandom(seed)).
                Out.WriteLine($"# seed {sim.model.randomSeed}");
                if (sim.model.goldenBloonActive) Out.WriteLine("# golden");
                // "# double_cash <0|1> allowed <0|1>" (Simulation.WasDoubleCashUsed: DistributeCash doubled
                // the start; GameModel.doubleCashAllowed) and "# fast_track <0|1> startRound <n> cash <c>"
                // (GameModel.wasFastTrackApplied, the start round and cash it left).
                try
                {
                    if (Sc.double_cash) Out.WriteLine($"# double_cash {(sim.WasDoubleCashUsed ? 1 : 0)} allowed {(sim.model.doubleCashAllowed ? 1 : 0)}");
                    if (Sc.fast_track) Out.WriteLine($"# fast_track {(sim.model.wasFastTrackApplied ? 1 : 0)} startRound {sim.model.startRound} cash {F((float)sim.model.cash)}");
                }
                catch (Exception e) { Out.WriteLine("# extras_error " + e.Message); }
                if (extrasLine != null) Out.WriteLine(extrasLine);
                RestoreProfileExtras();
                // A boss game: "# boss type elite spawnRounds" (InGameData.bossData as the match has it).
                try
                {
                    var bd = InGameData.CurrentGame?.bossData;
                    if (bd != null)
                    {
                        var sr = new List<string>();
                        for (int k = 0; bd.spawnRounds != null && k < bd.spawnRounds.Length; k++) sr.Add(bd.spawnRounds[k].ToString());
                        Out.WriteLine($"# boss {bd.bossBloon} {(bd.bossEliteMode ? 1 : 0)} {string.Join(",", sr)} gameType {sim.model.gameType}");
                    }
                }
                catch (Exception e) { LoggerInstance.Msg("boss header: " + e.Message); }
                SyncedRandomLog.Flush(sim);
                // Simulation.DistributeXp's inputs: the map difficulty's XP scale and the rating.
                var xs = Simulation.trackDifficultyXpScale;
                var xsl = new List<string>();
                for (int k = 0; xs != null && k < xs.Length; k++) xsl.Add(F(xs[k]));
                Out.WriteLine($"# xpscale {string.Join(",", xsl)} map {sim.model.map.mapDifficulty} rating {F(sim.model.selectedDifficultyRating)} endRound {sim.map.spawner.endRound}");
                // With cgprobe: "# cg bloonId arrayPointer": which BloonModels share one
                // collisionGroup array (CollisionGroupData.precalculatedOffset is per array).
                if (Sc.cgprobe)
                {
                    try
                    {
                        var bms = sim.model.bloons;
                        for (int q = 0; q < bms.Length; q++)
                        {
                            var bm = bms[q];
                            var cgm = bm?.collisionGroup;
                            if (cgm == null) continue;
                            var arr = cgm.collisionGroup;
                            Out.WriteLine($"# cg {bm.id} {cgm.Pointer.ToInt64():x} {(arr == null ? 0 : arr.Pointer.ToInt64()):x} {(arr == null || arr.Length == 0 ? 0 : arr[0].Pointer.ToInt64()):x}");
                        }
                    }
                    catch (Exception e) { Out.WriteLine($"# cg error {e.Message}"); }
                }
                foreach (var t in Sc.towers) Out.WriteLine($"# tower {t.id} {F(t.x)} {F(t.y)}");
                // segprobe lines from before the file was open (the towers' first segment lists).
                foreach (var l in PreLines) Out.WriteLine(l);
                PreLines.Clear();
                foreach (var l in HeroLevelLines) Out.WriteLine(l);
                // The map's areas as the simulation holds them: "# area index name active blocker height points".
                try
                {
                    var ars = sim.map.areas;
                    for (int k = 0; ars != null && k < ars.Count; k++)
                    {
                        var a = ars[k];
                        var am = a.areaModel;
                        var pts = am?.polygon?.points;
                        Out.WriteLine($"# area {k} {a.name} {a.isActive} {am?.isBlocker} {F(am != null ? am.height : 0f)} {(pts != null ? pts.Length : -1)} {(pts != null && pts.Length > 0 ? F(pts[0].x) + "," + F(pts[0].y) : "")}");
                        // (With areaprobe: the whole outline as the round starts, "# areapts k x,y ...",
                        // for picking spots on areas that move or appear by round: Sanctuary's
                        // platforms, One Two Tree's plots.)
                        if (Sc.areaprobe && pts != null)
                        {
                            var sbp = new StringBuilder($"# areapts {k}");
                            for (int q = 0; q < pts.Length; q++) sbp.Append($" {F(pts[q].x)},{F(pts[q].y)}");
                            Out.WriteLine(sbp.ToString());
                        }
                    }
                }
                catch (System.Exception e) { Out.WriteLine("# area err " + e.Message); }
                HeroLevelLines.Clear();
                for (int k = 0; k < Sc.towers.Count; k++)
                    if (!string.IsNullOrEmpty(Sc.towers[k].target)) Out.WriteLine($"# target {k} {Sc.towers[k].target}");
                if (Sc.ability >= 0) Out.WriteLine($"# ability {Sc.ability}");
                if (!string.IsNullOrEmpty(Sc.ability_only)) Out.WriteLine($"# ability_only {Sc.ability_only}");
                foreach (var pw in Sc.powers) Out.WriteLine($"# power {pw.frame} {pw.id} {Recorder.F(pw.x)} {Recorder.F(pw.y)}");
                foreach (var gi in Sc.geraldo) Out.WriteLine($"# geraldo {gi.frame} {gi.item} {Recorder.F(gi.x)} {Recorder.F(gi.y)}");
                if (Sc.ability_auto) Out.WriteLine("# ability_auto");
                for (int k = 0; k < Sc.towers.Count; k++)
                {
                    if (Sc.towers[k].camo) Out.WriteLine($"# camo {k}");
                    if (Sc.towers[k].flip) Out.WriteLine($"# flip {k}");
                    if (Sc.towers[k].point.Count == 2) Out.WriteLine($"# point {k} {F(Sc.towers[k].point[0])} {F(Sc.towers[k].point[1])}");
                    // (Round-timed ones, and all with spec_index, go in the body when done.)
                    foreach (var u in Sc.towers[k].upgrades) if (u.round <= 0 && !Sc.spec_index) Out.WriteLine($"# upgrade {k} {u.path} {u.frame}");
                    foreach (var m in Sc.towers[k].merges) Out.WriteLine($"# merge {k} {m.into} {m.slot} {m.frame}");
                    if (Sc.towers[k].place_frame >= 0) Out.WriteLine($"# place {k} {Sc.towers[k].place_frame}");
                    if (Sc.towers[k].sell_frame >= 0 && !Sc.spec_index) Out.WriteLine($"# sell {k} {Sc.towers[k].sell_frame}");
                }
                if (Sc.fx || Sc.shots.Count > 0)
                {
                    FxOut = new StreamWriter(Path.Combine(dir, Sc.name + ".fx"), false, new UTF8Encoding(false));
                    FxOut.WriteLine($"# SimRecorder effects {Sc.name}: U unityFrame recordedFrame time screenW screenH; C camera name depth cullingMask pos rot fov ortho orthoSize aspect; S path pos rot lossyScale count playing simSpace; q quad corners(4 x xyz) u0 v0 u1 v1 rgba (BakeMesh, world); m mesh-mode vertexCount triCount boundsMin boundsMax; R sprite path pos rot lossyScale sprite size color order; T text path pos rot lossyScale fontSize color text");
                }
                // Monkey Knowledge this game plays with (InGame.ActiveKnowledge's bit masks; all
                // zero when it's switched off): the clone has none, so recordings must have none.
                {
                    var ak = InGame.instance.ActiveKnowledge;
                    var bits = new List<string>();
                    if (ak != null && ak.masks != null)
                        for (int i = 0; i < ak.masks.Length; i++) bits.Add(ak.masks[i].ToString("x"));
                    LoggerInstance.Msg("knowledge masks: " + (ak == null ? "none" : string.Join(",", bits)));
                    Out.WriteLine("# knowledge " + (ak == null ? "none" : string.Join(",", bits)));
                }
                // (Nothing may hold the game paused at the start: custom maps' pause menu opened by the
                // bake's frame hitch left it at timeScale 0, "stuck 60s at frame 0".)
                if (Il2CppAssets.Scripts.Simulation.TimeManager.gamePaused)
                {
                    LoggerInstance.Msg("game paused before the round start; unpausing");
                    Il2CppAssets.Scripts.Simulation.TimeManager.gamePaused = false;
                }
                // Start lives (not perf, which keeps them topped up instead): set once before the
                // first round and written as `# lives` so the clone starts with the same.
                if (Sc.lives > 0 && !Sc.perf)
                {
                    sim.SetHealth((float)Sc.lives, true);
                    Out?.WriteLine("# lives " + Sc.lives.ToString("R", System.Globalization.CultureInfo.InvariantCulture));
                }
                InGame.instance.bridge.SetRound(Sc.round - 1, false);
                InGame.instance.bridge.StartRound();
                LoggerInstance.Msg($"round set {Sc.round - 1}, start requested; current {sim.GetCurrentRound()}");
                phase = 2;
                checkPlaced = true;
                break;
            case 13: // save_exit: the pause menu's Home (PauseScreen.QuitToMenu)
            {
                if (++wait > 60 * 60) { Out?.WriteLine($"# save_popup {PopupTexts()}"); Done("error: save_exit: no pause screen"); return; }
                var pz = UnityEngine.Object.FindObjectOfType<Il2CppAssets.Scripts.Unity.UI_New.Pause.PauseScreen>();
                // (MenuManager.OpenPauseMenu @0x181814c60 opens nothing while a menu or popup shows
                // (IsAnyMenuOrPopupShowing) or InGame.CanPause / OverrideOpenPauseMenu refuse: all 6
                // save_apop_* first recordings, "no pause screen". The open popup is logged, hints and
                // popups dismissed (as InGame.QuitToMainMenu: PopupScreen.DismissAllHints /
                // HideAllPopups) and the menu asked for again each second.)
                if ((pz == null || !pz.gameObject.activeInHierarchy) && wait % 60 == 0)
                {
                    if (wait == 60) Out?.WriteLine($"# save_exit_blocked {Recorded} {PopupTexts()}");
                    try
                    {
                        var ps = Il2CppAssets.Scripts.Unity.UI_New.Popups.PopupScreen.instance;
                        if (ps != null) { ps.DismissAllHints(); ps.HideAllPopups(); }
                    }
                    catch (Exception e) { LoggerInstance.Msg("SimRecorder: save_exit popups: " + e.Message); }
                    Il2CppAssets.Scripts.Unity.Menu.MenuManager.instance.OpenPauseMenu();
                    return;
                }
                if (pz == null || !pz.gameObject.activeInHierarchy || Il2CppAssets.Scripts.Unity.Menu.MenuManager.instance.IsTransitioning || wait < 60) return;
                Out?.WriteLine($"# save_exit_home {Recorded}");
                LoggerInstance.Msg($"SimRecorder: save_exit: PauseScreen.QuitToMenu");
                pz.QuitToMenu();
                phase = 10;
                wait = 0;
                return;
            }
            case 10: // save_exit: back on the main menu, then the map's Continue
            {
                if (++wait > 60 * 180) { Done("error: save_exit: no main menu"); return; }
                var mm2 = Il2CppAssets.Scripts.Unity.Menu.MenuManager.instance;
                if (InGame.instance != null || mm2 == null || mm2.IsTransitioning || UI.instance == null) return;
                if (wait < 300) return;
                AllowPause = false;
                {
                    string has = "?";
                    try { has = SavedMap(out _) != null ? "1" : "0"; } catch (Exception e) { has = "error_" + e.GetType().Name; }
                    Out?.WriteLine($"# save_menu has_save {has}");
                }
                if (!Sc.save_continue) { Done("ok: exited"); return; }
                SaveContinue();
                return;
            }
            case 11: // the continued game's first frame: its loaded state
            {
                if (++wait > 60 * 180)
                {
                    // (A modded save's mods come back from its stamps: RuntimeModService.ResolveRunMods ->
                    // FromStamps @0x180619c90 looks each up in ModRegistry / the fetched published versions
                    // and leaves out or blocks (RunBlock, ShowBlockedRun) what it can't find; the recorder's
                    // btd6_mods package is never installed. The open popup's text, if any.)
                    Out?.WriteLine($"# save_popup {PopupTexts()}");
                    Done("error: save_continue: the game never loaded");
                    return;
                }
                var b2 = InGame.instance?.bridge;
                if (b2?.simulation == null) return;
                // (The new match's sim exists a few frames before the save is put in it: the first
                // recordings' save_loaded read round 2, cash 650, no towers. Wait until its health is
                // the save's (the recorder's lives are never the mode's 100 there), at most 10 s.)
                {
                    var s2 = b2.simulation;
                    if (loadSim != s2.Pointer) { loadSim = s2.Pointer; loadWait = 0; }
                    if (Math.Abs(s2.Health - loadHealth) > 0.5 && ++loadWait < 600) return;
                    Out?.WriteLine($"# save_loaded_after {loadWait}");
                }
                WriteState("save_loaded");
                if (Sc.save_start_round)
                {
                    b2.StartRound();
                    Out?.WriteLine($"# save_start_round {Recorded}");
                }
                phase = 2;
                return;
            }
            case 12: // defeat_action: the DefeatScreen's button once it is up, then the state after
            {
                if (++wait > 60 * 180) { Done("error: defeat_action: no defeat screen / no game after it"); return; }
                if (wait == 1 || defeatSim != IntPtr.Zero)
                {
                    var ds = UnityEngine.Object.FindObjectOfType<Il2CppAssets.Scripts.Unity.UI_New.GameOver.DefeatScreen>();
                    if (ds == null || !ds.gameObject.activeInHierarchy || Il2CppAssets.Scripts.Unity.Menu.MenuManager.instance.IsTransitioning) return;
                    if (wait < 120) return;
                    Out?.WriteLine($"# defeat_{Sc.defeat_action} {Recorded}");
                    LoggerInstance.Msg($"SimRecorder: defeat screen: Run{(Sc.defeat_action == "continue" ? "Continue" : "Restart")} at frame {Recorded}");
                    if (Sc.defeat_action == "continue") ds.RunContinue(); else ds.RunRestart();
                    defeatSim = IntPtr.Zero;
                    wait = 1;
                    return;
                }
                var b3 = InGame.instance?.bridge;
                if (b3?.simulation == null || wait < 120) return;
                if (Sc.defeat_action == "continue" && b3.simulation.Health <= 0) return;
                WriteState("defeat_after");
                if (Sc.defeat_action == "restart") b3.StartRound();
                phase = 2;
                return;
            }
            case 2:
                if (checkPlaced && InGame.instance?.bridge?.simulation != null)
                {
                    // Towers placed but gone at the first recorded frame (a replaced simulation): an
                    // error, not a recording without them.
                    checkPlaced = false;
                    var now = TowerIds(InGame.instance.bridge.simulation);
                    var lost = SpecIds.Where(kv => !now.Contains(kv.Value)).Select(kv => kv.Key).ToList();
                    if (lost.Count > 0) { Done($"error: placed towers gone before recording: {string.Join(",", lost)}"); return; }
                }
                if (FreeplayPending && InGame.instance != null)
                {
                    FreeplayPending = false;
                    EnterFreeplay();
                    FreeplayKick = true;
                    FreeplayWatch = 1200;
                    if (!Sc.perf) break; // (a perf run still measures this frame)
                }
                // After freeplay is entered nothing may hold the game paused (TimeManager.Update
                // @0x180c09810: gamePaused -> Time.timeScale 0, the simulation stops stepping).
                if (FreeplayEntered && Il2CppAssets.Scripts.Simulation.TimeManager.gamePaused)
                {
                    LoggerInstance.Msg("SimRecorder: freeplay: TimeManager.gamePaused set; unpausing");
                    Il2CppAssets.Scripts.Simulation.TimeManager.gamePaused = false;
                }
                if (FreeplayKick && InGame.instance != null)
                {
                    FreeplayKick = false;
                    InGame.instance.bridge.StartRound();
                    LoggerInstance.Msg("SimRecorder: freeplay StartRound");
                }
                // A victory screen up after entering freeplay: its own Freeplay button.
                if (FreeplayWatch > 0)
                {
                    FreeplayWatch--;
                    if (FreeplayWatch % 30 == 0)
                    {
                        var vs = UnityEngine.Object.FindObjectOfType<Il2CppAssets.Scripts.Unity.UI_New.GameOver.VictoryScreen>();
                        if (vs != null && vs.gameObject.activeInHierarchy)
                        {
                            LoggerInstance.Msg("SimRecorder: VictoryScreen up; FreeplayClick");
                            try { vs.FreeplayClick(); } catch (Exception e) { LoggerInstance.Msg("FreeplayClick: " + e.Message); }
                        }
                        // The "continue to freeplay" confirmation (or any notice) that holds the game:
                        // its own button, as a click.
                        PressButtons(t => t == "ok" || t == "continue" || t.Contains("freeplay") || t.Contains("free play"));
                    }
                }
                if (Sc.perf && Recorded >= Sc.perf_after)
                {
                    PerfFrame();
                    break;
                }
                if (Recorded == 60 || Recorded == 600)
                {
                    var sim2 = InGame.instance.bridge.simulation;
                    int nb = 0, np = 0;
                    nb = Count(InGame.instance.bridge.GetAllBloons());
                    np = Count(InGame.instance.bridge.GetAllProjectiles());
                    LoggerInstance.Msg($"frame {Recorded}: round {sim2.GetCurrentRound()} bridge bloons {nb} projectiles {np} lives {sim2.Health}");
                }
                if (!saveExited && Sc.save_exit_round > 0 && saveExitAt < 0 && InGame.instance.bridge.simulation.GetCurrentRound() + 1 > Sc.save_exit_round)
                {
                    saveExitAt = Recorded + Math.Max(0, Sc.save_exit_delay);
                    Out?.WriteLine($"# save_round_ended {Sc.save_exit_round} {Recorded}");
                }
                if (!saveExited && ((Sc.save_exit > 0 && Recorded >= Sc.save_exit) || (saveExitAt >= 0 && Recorded >= saveExitAt)))
                {
                    SaveExit();
                    break;
                }
                if ((Sc.defeat_action == "continue" || Sc.defeat_action == "restart") && !defeatSeen && InGame.instance.bridge.simulation.Health <= 0)
                {
                    defeatSeen = true;
                    WriteState("defeat");
                    defeatSim = InGame.instance.bridge.simulation.Pointer;
                    phase = 12;
                    wait = 0;
                    break;
                }
                if (!string.IsNullOrEmpty(Sc.end))
                {
                    if (Recorded >= Sc.end_frame && !ending)
                    {
                        ending = true;
                        MelonCoroutines.Start(EndScreen());
                    }
                    break;
                }
                if (Recorded >= Sc.frames) Done("ok");
                // `until_round`: done once the round shown passes it (round `until_round` finished).
                else if (Sc.until_round > 0 && InGame.instance.bridge.simulation.GetCurrentRound() + 1 > Sc.until_round) Done("ok: round " + Sc.until_round);
                // A start-lives run that still runs out (Lose is blocked, so nothing would move again).
                else if ((Sc.lives > 0 || Sc.end_on_defeat) && !Sc.perf && InGame.instance.bridge.simulation.Health <= 0) Done("defeat: lives");
                break;
        }
    }

    public override void OnLateUpdate()
    {
        if (phase != 2 || Sc == null || FxOut == null) return;
        try
        {
            RecordFx();
        }
        catch (Exception e)
        {
            LoggerInstance.Error("SimRecorder fx: " + e);
            FxOut.WriteLine("# fx error " + e.Message);
            FxOut.Flush();
            FxOut.Dispose();
            FxOut = null;
        }
    }

    // A transform's names from its root ("Root/Child/..."), spaces as '_' (one token per field).
    static string PathOf(Transform t)
    {
        var names = new List<string>();
        for (; t != null; t = t.parent) names.Add(t.gameObject.name.Replace(' ', '_'));
        names.Reverse();
        return string.Join("/", names);
    }

    static bool Wanted(string path)
    {
        if (Sc.fx_filter.Count == 0) return true;
        foreach (var f in Sc.fx_filter)
            if (path.Contains(f)) return true;
        return false;
    }

    static string V(UnityEngine.Vector3 v) => $"{F(v.x)} {F(v.y)} {F(v.z)}";
    static string Q(Quaternion q) => $"{F(q.x)} {F(q.y)} {F(q.z)} {F(q.w)}";

    // What the effects look like this rendered frame (Scenario.fx), and the screenshots.
    void RecordFx()
    {
        int f = Recorded;
        if (Sc.shots.Contains(f) && shotTaken.Add(f))
            MelonCoroutines.Start(Shot(Path.Combine(dir, Sc.name + "_" + f + ".png")));
        if (!Sc.fx || f < Sc.fx_from || f > Sc.fx_to) return;
        var sb = new StringBuilder();
        sb.Append("U ").Append(Time.frameCount).Append(' ').Append(f).Append(' ').Append(F(Time.time)).Append(' ')
          .Append(Screen.width).Append(' ').Append(Screen.height).Append('\n');
        Stage("camera", () => FxCamera(sb));
        foreach (var ps in UnityEngine.Object.FindObjectsOfType<ParticleSystem>())
        {
            if (ps == null || !ps.gameObject.activeInHierarchy) continue;
            var path = PathOf(ps.transform);
            if (!Wanted(path)) continue;
            Stage("system", () => FxSystem(sb, ps, path));
            if (Sc.fx_particles) Stage("particles", () => FxParticles(sb, ps));
        }
        Stage("sprites", () => FxSprites(sb));
        Stage("texts", () => FxTexts(sb));
        FxOut.Write(sb.ToString());
    }

    // Each capture step in its own method: an interop member the runtime lacks fails when its
    // method is compiled, so only that step is lost (logged once) and the rest still records.
    static readonly HashSet<string> stageFailed = new();

    static readonly HashSet<string> stageStarted = new();

    void Stage(string name, Action a)
    {
        if (stageFailed.Contains(name)) return;
        // (Logged before a step first runs: a crash inside the game leaves its name last.)
        if (stageStarted.Add(name)) LoggerInstance.Msg("SimRecorder fx stage " + name + " first run");
        try
        {
            a();
        }
        catch (Exception e)
        {
            stageFailed.Add(name);
            LoggerInstance.Error("SimRecorder fx stage " + name + ": " + e);
            FxOut?.WriteLine("# fx stage " + name + " failed: " + e.GetType().Name + " " + e.Message);
        }
    }

    // Every enabled camera ("C name depth cullingMask pos rot fov ortho orthoSize aspect"):
    // BTD6 tags none MainCamera (Camera.main is null).
    static void FxCamera(StringBuilder sb)
    {
        foreach (var cam in Camera.allCameras)
        {
            if (cam == null || !cam.enabled) continue;
            var ct = cam.transform;
            sb.Append("C ").Append(cam.gameObject.name.Replace(' ', '_')).Append(' ').Append(F(cam.depth)).Append(' ').Append(cam.cullingMask).Append(' ')
              .Append(V(ct.position)).Append(' ').Append(Q(ct.rotation)).Append(' ').Append(F(cam.fieldOfView)).Append(' ')
              .Append(cam.orthographic).Append(' ').Append(F(cam.orthographicSize)).Append(' ').Append(F(cam.aspect)).Append('\n');
        }
    }

    // The camera that draws layer `layer` (its culling mask has it), the deepest of those.
    static Camera CameraFor(int layer)
    {
        Camera best = null;
        foreach (var cam in Camera.allCameras)
            if (cam != null && cam.enabled && (cam.cullingMask & (1 << layer)) != 0 && (best == null || cam.depth > best.depth))
                best = cam;
        return best;
    }

    static void FxSystem(StringBuilder sb, ParticleSystem ps, string path)
    {
        var t = ps.transform;
        sb.Append("S ").Append(path).Append(' ').Append(V(t.position)).Append(' ').Append(Q(t.rotation)).Append(' ').Append(V(t.lossyScale))
          .Append(' ').Append(ps.particleCount).Append(' ').Append(ps.isPlaying).Append(' ').Append((int)ps.main.simulationSpace).Append('\n');
    }

    static bool probe = true;
    static Mesh baked;

    // The particles as Unity draws them: ParticleSystemRenderer.BakeMesh (world space, this camera)
    // gives the rendered geometry, so every quad's corners, UVs and vertex colour are what's on
    // screen (GetParticles froze the game through the interop). "q" lines: 4 corners (x y z),
    // u0 v0 u1 v1, r g b a; a mesh-mode system writes "m" with its vertex and triangle counts and
    // its vertices' bounds instead.
    static void FxParticles(StringBuilder sb, ParticleSystem ps)
    {
        if (ps.particleCount <= 0) return;
        var pr = ps.GetComponent<ParticleSystemRenderer>();
        if (pr == null || !pr.enabled) return;
        bool first = probe;
        probe = false;
        if (baked == null) baked = new Mesh();
        if (first) MelonLogger.Msg("SimRecorder particles: BakeMesh");
        var cam = CameraFor(ps.gameObject.layer);
        if (cam == null) return;
        pr.BakeMesh(baked, cam, true);
        if (first) MelonLogger.Msg("SimRecorder particles: baked " + baked.vertexCount + " vertices");
        int vc = baked.vertexCount;
        if (vc == 0) return;
        var v = baked.vertices;
        var uv = baked.uv;
        var col = baked.colors32;
        if (pr.renderMode == ParticleSystemRenderMode.Mesh)
        {
            var lo = v[0];
            var hi = v[0];
            for (int i = 1; i < vc; i++)
            {
                lo = UnityEngine.Vector3.Min(lo, v[i]);
                hi = UnityEngine.Vector3.Max(hi, v[i]);
            }
            sb.Append("m ").Append(vc).Append(' ').Append(baked.triangles.Length / 3).Append(' ').Append(V(lo)).Append(' ').Append(V(hi)).Append('\n');
            // Small systems also each vertex ("mv x y z u v"), in the mesh's order: a Quad particle's
            // four corners give its full orientation (3D start rotation, alignment).
            if (vc <= 64)
                for (int i = 0; i < vc; i++)
                    sb.Append("mv ").Append(V(v[i])).Append(' ').Append(uv != null && i < uv.Length ? F(uv[i].x) + " " + F(uv[i].y) : "0 0").Append('\n');
            return;
        }
        for (int q = 0; q + 3 < vc; q += 4)
        {
            float u0 = float.MaxValue, v0 = float.MaxValue, u1 = float.MinValue, v1 = float.MinValue;
            for (int k = 0; k < 4 && uv != null && q + k < uv.Length; k++)
            {
                var t = uv[q + k];
                u0 = Math.Min(u0, t.x); v0 = Math.Min(v0, t.y); u1 = Math.Max(u1, t.x); v1 = Math.Max(v1, t.y);
            }
            var c = col != null && q < col.Length ? col[q] : new Color32(255, 255, 255, 255);
            sb.Append("q ").Append(V(v[q])).Append(' ').Append(V(v[q + 1])).Append(' ').Append(V(v[q + 2])).Append(' ').Append(V(v[q + 3])).Append(' ')
              .Append(F(u0)).Append(' ').Append(F(v0)).Append(' ').Append(F(u1)).Append(' ').Append(F(v1)).Append(' ')
              .Append(c.r).Append(' ').Append(c.g).Append(' ').Append(c.b).Append(' ').Append(c.a).Append('\n');
        }
    }

    static void FxSprites(StringBuilder sb)
    {
        foreach (var sr in UnityEngine.Object.FindObjectsOfType<SpriteRenderer>())
        {
            if (sr == null || !sr.enabled || !sr.gameObject.activeInHierarchy || sr.sprite == null) continue;
            var path = PathOf(sr.transform);
            if (!Wanted(path)) continue;
            var t = sr.transform;
            var sz = sr.sprite.bounds.size;
            var c = sr.color;
            sb.Append("R ").Append(path).Append(' ').Append(V(t.position)).Append(' ').Append(Q(t.rotation)).Append(' ').Append(V(t.lossyScale)).Append(' ')
              .Append(sr.sprite.name.Replace(' ', '_')).Append(' ').Append(F(sz.x)).Append(' ').Append(F(sz.y)).Append(' ')
              .Append(F(c.r)).Append(' ').Append(F(c.g)).Append(' ').Append(F(c.b)).Append(' ').Append(F(c.a)).Append(' ').Append(sr.sortingOrder).Append('\n');
        }
    }

    static void FxTexts(StringBuilder sb)
    {
        foreach (var tm in UnityEngine.Object.FindObjectsOfType<Il2CppTMPro.TextMeshPro>())
        {
            if (tm == null || !tm.enabled || !tm.gameObject.activeInHierarchy) continue;
            var path = PathOf(tm.transform);
            if (!Wanted(path)) continue;
            var t = tm.transform;
            var c = tm.color;
            sb.Append("T ").Append(path).Append(' ').Append(V(t.position)).Append(' ').Append(Q(t.rotation)).Append(' ').Append(V(t.lossyScale)).Append(' ')
              .Append(F(tm.fontSize)).Append(' ').Append(F(c.r)).Append(' ').Append(F(c.g)).Append(' ').Append(F(c.b)).Append(' ').Append(F(c.a)).Append(' ')
              .Append((tm.text ?? "").Replace('\n', ' ')).Append('\n');
        }
    }

    // A screenshot once the frame is drawn (WaitForEndOfFrame): CaptureScreenshotAsTexture, its
    // pixels written as a PNG here (ScreenCapture.CaptureScreenshot's file name can't be passed:
    // the runtime lacks the span method that string marshalling needs).
    static System.Collections.IEnumerator Shot(string path)
    {
        yield return new WaitForEndOfFrame();
        Texture2D tex = null;
        try
        {
            tex = ScreenCapture.CaptureScreenshotAsTexture(Math.Max(1, Sc.shot_scale));
            int w = tex.width, h = tex.height;
            var px = tex.GetPixels32();
            var rgba = new byte[w * h * 4];
            for (int y = 0; y < h; y++)
            {
                // Unity's rows run bottom up.
                int src = (h - 1 - y) * w, dst = y * w * 4;
                for (int x = 0; x < w; x++)
                {
                    var c = px[src + x];
                    rgba[dst + x * 4] = c.r;
                    rgba[dst + x * 4 + 1] = c.g;
                    rgba[dst + x * 4 + 2] = c.b;
                    rgba[dst + x * 4 + 3] = 255;
                }
            }
            File.WriteAllBytes(path, Png(w, h, rgba));
            MelonLogger.Msg("SimRecorder shot " + path);
        }
        catch (Exception e)
        {
            MelonLogger.Error("SimRecorder shot: " + e);
        }
        if (tex != null) UnityEngine.Object.Destroy(tex);
    }

    // RGBA8 -> PNG (filter 0 rows, zlib).
    static byte[] Png(int w, int h, byte[] rgba)
    {
        var raw = new MemoryStream();
        using (var z = new System.IO.Compression.ZLibStream(raw, System.IO.Compression.CompressionLevel.Fastest, true))
        {
            for (int y = 0; y < h; y++)
            {
                z.WriteByte(0);
                z.Write(rgba, y * w * 4, w * 4);
            }
        }
        var o = new MemoryStream();
        o.Write(new byte[] { 137, 80, 78, 71, 13, 10, 26, 10 });
        var ihdr = new byte[13];
        BE(ihdr, 0, (uint)w);
        BE(ihdr, 4, (uint)h);
        ihdr[8] = 8;
        ihdr[9] = 6;
        Chunk(o, "IHDR", ihdr);
        Chunk(o, "IDAT", raw.ToArray());
        Chunk(o, "IEND", Array.Empty<byte>());
        return o.ToArray();
    }

    static void BE(byte[] b, int i, uint v)
    {
        b[i] = (byte)(v >> 24);
        b[i + 1] = (byte)(v >> 16);
        b[i + 2] = (byte)(v >> 8);
        b[i + 3] = (byte)v;
    }

    static uint[] crcTable;

    static void Chunk(Stream o, string type, byte[] data)
    {
        if (crcTable == null)
        {
            crcTable = new uint[256];
            for (uint n = 0; n < 256; n++)
            {
                uint c = n;
                for (int k = 0; k < 8; k++) c = (c & 1) != 0 ? 0xEDB88320u ^ (c >> 1) : c >> 1;
                crcTable[n] = c;
            }
        }
        var len = new byte[4];
        BE(len, 0, (uint)data.Length);
        o.Write(len);
        var td = Encoding.ASCII.GetBytes(type);
        o.Write(td);
        o.Write(data);
        uint crc = 0xFFFFFFFFu;
        foreach (var x in td) crc = crcTable[(crc ^ x) & 0xFF] ^ (crc >> 8);
        foreach (var x in data) crc = crcTable[(crc ^ x) & 0xFF] ^ (crc >> 8);
        var cb = new byte[4];
        BE(cb, 0, crc ^ 0xFFFFFFFFu);
        o.Write(cb);
    }

    // Il2Cpp IEnumerable<T>: its enumerator's MoveNext lives on the non-generic interface.
    static int Count<T>(Il2CppSystem.Collections.Generic.IEnumerable<T> xs)
    {
        if (xs == null) return -1;
        var e = xs.GetEnumerator().Cast<Il2CppSystem.Collections.IEnumerator>();
        int n = 0;
        while (e.MoveNext()) n++;
        return n;
    }

    // The map as the simulation has it: world bounds, and each path's spawn / leak distance and
    // model points (with their per-point modifiers), to UserData/SimRecorder/<map>.map.
    void DumpMap(Simulation sim)
    {
        var mapFile = string.IsNullOrEmpty(Sc.custom_map) ? Sc.map : "CustomMap_" + Sc.custom_map;
        using var m = new StreamWriter(Path.Combine(dir, mapFile + ".map"), false, new UTF8Encoding(false));
        m.WriteLine($"world {F(Il2CppAssets.Scripts.Constants.worldXMin)} {F(Il2CppAssets.Scripts.Constants.worldXMax)} {F(Il2CppAssets.Scripts.Constants.worldZMin)} {F(Il2CppAssets.Scripts.Constants.worldZMax)}");
        m.WriteLine($"cache {F(Il2CppAssets.Scripts.Simulation.Track.Path.CacheDistance)} {F(Il2CppAssets.Scripts.Simulation.Track.Path.MaxSegmentSize)}");
        var paths = sim.map.pathManager.paths;
        for (int i = 0; i < paths.Count; i++)
        {
            var pa = paths[i];
            var pts = pa.def.points;
            m.WriteLine($"path {pa.def.pathId} active={pa.isActive} hidden={pa.isHidden} spawn={F(pa.spawnDist)} leak={F(pa.leakDist)} untilLeak={F(pa.maximumDistanceUntilLeak)} points={pts.Length}");
            for (int k = 0; k < pts.Length; k++)
            {
                var q = pts[k];
                // Last: disablePathTargeting (PathSegment.GatherPathInfoData: a segment whose
                // centre falls on such a point can't be targeted).
                m.WriteLine($"p {F(q.point.x)} {F(q.point.y)} {F(q.point.z)} {F(q.distance)} {F(q.bloonSpeedMultiplier)} {q.bloonsInvulnerable} {q.moabsInvulnerable} {F(q.bloonScale)} {q.disablePathTargeting} {F(q.moabScale)}");
            }
            // Path.pointInfos: the point every CacheDistance along the path that a distance is
            // looked up in (Path.DistanceToPointInfo).
            var qs = pa.pointInfos;
            var qb = new StringBuilder();
            qb.Append("quick ").Append(qs.Length);
            for (int k = 0; k < qs.Length; k++)
            {
                var q = qs[k];
                qb.Append("\nq ").Append(q.pointIndex).Append(' ').Append(F(q.point.x)).Append(' ').Append(F(q.point.y)).Append(' ').Append(F(q.point.z)).Append(' ').Append(F(q.rotation));
            }
            m.WriteLine(qb.ToString());
            // PathSegment state as the simulation has it: min, max, centre and the targeting flags.
            var segs = pa.segments;
            for (int k = 0; k < segs.Length; k++)
            {
                var sg = segs[k];
                m.WriteLine($"seg {k} {F(sg.min)} {F(sg.max)} {F(sg.centre)} {sg.canTargetSegment} {sg.bloonsInvulnerable} {sg.moabsInvulnerable} {F(sg.point.x)} {F(sg.point.y)} {sim.map.IsPointOnMap(sg.point, 0f)}");
            }
        }
        // Map.areas in order: what blocker rebounds bounce off (their polygons and holes).
        var ars = sim.map.areas;
        for (int k = 0; k < ars.Count; k++)
        {
            var am = ars[k].areaModel;
            m.WriteLine($"area {k} {am.isBlocker} {F(am.height)} {(int)am.type} {am.isDisabled} {ars[k].isActive} {ars[k].name}");
            m.WriteLine($"areaflags {k} prohibitTrackPlacement {am.prohibitTrackPlacement} ignoreZAxisTowerCollision {am.ignoreZAxisTowerCollision} renderHeightOffset {F(am.renderHeightOffset)}");
            var pb = new StringBuilder("poly");
            var pts = am.polygon.points;
            for (int j = 0; j < pts.Length; j++) pb.Append(' ').Append(F(pts[j].x)).Append(',').Append(F(pts[j].y));
            m.WriteLine(pb.ToString());
            if (am.holes == null) continue;
            for (int h = 0; h < am.holes.Length; h++)
            {
                var hb = new StringBuilder("hole");
                var hp = am.holes[h].points;
                for (int j = 0; j < hp.Length; j++) hb.Append(' ').Append(F(hp[j].x)).Append(',').Append(F(hp[j].y));
                m.WriteLine(hb.ToString());
            }
        }
        // Map.blockers: what stops projectiles (CollisionChecker's MapBlockerGrid).
        var bl = sim.map.blockers;
        for (int k = 0; k < bl.Count; k++)
        {
            var b = bl[k];
            var bp = b.Position;
            m.WriteLine($"blocker {F(bp.X)} {F(bp.Y)} {F(bp.Z)} {F(b.Radius)} {F(b.VsBlockerRadius)}");
        }
        // The blocker grid's buckets: centre, largest radius and cell span, and what each holds.
        var bg = sim.collisionChecker.MapBlockerGrid;
        m.WriteLine($"blockergrid {bg.bucketsW} {bg.bucketsH}");
        var bb = bg.buckets;
        for (int k = 0; k < bb.Length; k++)
        {
            var bk = bb[k];
            if (bk == null || bk.collidables == null || bk.collidables.Count == 0) continue;
            var sbk = new StringBuilder();
            sbk.Append($"bucket {k} {F(bk.centre.x)} {F(bk.centre.y)} {F(bk.largestRadius)} {bk.largestCellSpan}");
            for (int j = 0; j < bk.collidables.Count; j++)
            {
                var o = bk.collidables[j];
                sbk.Append($" {F(o.Position.X)},{F(o.Position.Y)},{F(o.Radius)}");
            }
            m.WriteLine(sbk.ToString());
        }
        // The bloon collision grid: size, bounds and the neighbour offset order its queries use.
        var grid = sim.collisionChecker.BloonGrid;
        m.WriteLine($"grid {grid.bucketsW} {grid.bucketsH} {F(Il2CppAssets.Scripts.Simulation.Physics.CollisionGrid<Bloon>.collisionMargin)} {F(Il2CppAssets.Scripts.Simulation.Physics.CollisionGrid<Bloon>.collisionXMin)} {F(Il2CppAssets.Scripts.Simulation.Physics.CollisionGrid<Bloon>.collisionYMin)}");
        var offs = grid.orderedNeighborOffsets;
        var sb = new StringBuilder("offsets");
        for (int k = 0; k < grid.orderedNeighborOffsetsLength * 2 && k < offs.Length; k++) sb.Append(' ').Append(offs[k]);
        m.WriteLine(sb.ToString());
        // GetInLine's iterator MoveNext (a shared generic, no static address): its GameAssembly
        // address, from the class of the object GetInLine returns.
        try
        {
            var it = grid.GetInLine(new Il2CppAssets.Scripts.Simulation.SMath.Vector3(0, 0, 0), new Il2CppAssets.Scripts.Simulation.SMath.Vector3(1, 0, 0), 1f);
            var obj = (Il2CppSystem.Object)it.Cast<Il2CppSystem.Object>();
            IntPtr klass = Il2CppInterop.Runtime.IL2CPP.il2cpp_object_get_class(obj.Pointer);
            IntPtr mi = Il2CppInterop.Runtime.IL2CPP.il2cpp_class_get_method_from_name(klass, "MoveNext", 0);
            long fp = System.Runtime.InteropServices.Marshal.ReadIntPtr(mi).ToInt64();
            long gbase = System.Diagnostics.Process.GetCurrentProcess().Modules.Cast<System.Diagnostics.ProcessModule>().First(x => x.ModuleName == "GameAssembly.dll").BaseAddress.ToInt64();
            m.WriteLine($"getinline_movenext 0x{fp - gbase + 0x180000000:x} {System.Runtime.InteropServices.Marshal.PtrToStringAnsi(Il2CppInterop.Runtime.IL2CPP.il2cpp_class_get_name(klass))}");
        }
        catch (Exception e) { m.WriteLine("getinline_movenext error " + e.Message); }
        // GetInRange's CollisionState (a shared generic): its MoveNext / Initialize addresses, and
        // GetInRange's own, from the classes.
        try
        {
            var st = grid.GetInRange(0f, 0f, 10f, 0f, -1f);
            IntPtr klass = Il2CppInterop.Runtime.IL2CPP.il2cpp_object_get_class(st.Pointer);
            long gbase = System.Diagnostics.Process.GetCurrentProcess().Modules.Cast<System.Diagnostics.ProcessModule>().First(x => x.ModuleName == "GameAssembly.dll").BaseAddress.ToInt64();
            foreach (var (mn, ac) in new[] { ("MoveNext", 0), ("Initialize", -1), ("Reset", 0) })
            {
                IntPtr mi = ac >= 0 ? Il2CppInterop.Runtime.IL2CPP.il2cpp_class_get_method_from_name(klass, mn, ac) : Il2CppInterop.Runtime.IL2CPP.il2cpp_class_get_method_from_name(klass, mn, -1);
                if (mi == IntPtr.Zero) { m.WriteLine($"collisionstate_method {mn} missing"); continue; }
                long fp = System.Runtime.InteropServices.Marshal.ReadIntPtr(mi).ToInt64();
                m.WriteLine($"collisionstate_method {mn} 0x{fp - gbase + 0x180000000:x}");
            }
            IntPtr gk = Il2CppInterop.Runtime.IL2CPP.il2cpp_object_get_class(grid.Pointer);
            foreach (var mn in new[] { "GetInRange", "Fill", "GetBucket", "GetBucketIndex" })
            {
                IntPtr mi = Il2CppInterop.Runtime.IL2CPP.il2cpp_class_get_method_from_name(gk, mn, -1);
                if (mi == IntPtr.Zero) { m.WriteLine($"grid_method {mn} missing"); continue; }
                long fp = System.Runtime.InteropServices.Marshal.ReadIntPtr(mi).ToInt64();
                m.WriteLine($"grid_method {mn} 0x{fp - gbase + 0x180000000:x}");
            }
        }
        catch (Exception e) { m.WriteLine("collisionstate_method error " + e.Message); }
        // Factory`1's methods for WindlashBehavior (shared generics, no static address).
        try
        {
            var fac = sim.factory.GetFactory<Il2CppAssets.Scripts.Simulation.Bloons.Behaviors.WindlashBehavior>();
            IntPtr klass = Il2CppInterop.Runtime.IL2CPP.il2cpp_object_get_class(fac.Pointer);
            long gbase = System.Diagnostics.Process.GetCurrentProcess().Modules.Cast<System.Diagnostics.ProcessModule>().First(x => x.ModuleName == "GameAssembly.dll").BaseAddress.ToInt64();
            foreach (var (mn, ac) in new[] { ("Flush", 1), ("Create", 1), ("CreateBehavior", 1), ("Clear", 0), ("get_PooledCount", 0) })
            {
                IntPtr mi = Il2CppInterop.Runtime.IL2CPP.il2cpp_class_get_method_from_name(klass, mn, ac);
                if (mi == IntPtr.Zero) { m.WriteLine($"factory_method {mn} missing"); continue; }
                long fp = System.Runtime.InteropServices.Marshal.ReadIntPtr(mi).ToInt64();
                m.WriteLine($"factory_method {mn} 0x{fp - gbase + 0x180000000:x}");
            }
        }
        catch (Exception e) { m.WriteLine("factory_method error " + e.Message); }
        // Path node transforms, captured by LineNodesCapturePatch while the map loads (the path
        // GameObjects are gone by now): see there.
        m.WriteLine($"nodes {LineNodesCapturePatch.Lines.Count} sources {LineNodesCapturePatch.Seen.Count}");
        foreach (var l in LineNodesCapturePatch.Lines) m.WriteLine(l);
        LoggerInstance.Msg("map dumped: " + paths.Count + " paths");
    }

    /// Scenario.save_exit: the live state, whether the map has a save, then InGame.QuitToMainMenu.
    void SaveExit()
    {
        saveExited = true;
        WriteState("save_exit");
        // The pause menu's Home, not InGame.QuitToMainMenu: that one runs RemoveCurrentMapSave(true)
        // (VERIFIED-DECOMP 58.2 @0x180dda0c0 -> @0x180ddacb0: ProfileModel.RemoveSavedMap and an empty
        // mapSaveFile), so the map's save is gone (all 16 first save_* recordings: "no save").
        // PauseScreen.QuitToMenu (@0x180901ff0, the popup's OK after TryQuitToMenu) does not; it runs
        // Game.CheckMapDataAndSave (@0x1816e5cb0: Game.LoadMapSave -> ProfileModel.SetSavedMap ->
        // Player.SaveNow), which puts the round end's mapSaveFile into the profile.
        AllowPause = true;
        LoggerInstance.Msg($"SimRecorder: save_exit at frame {Recorded}: opening the pause menu");
        Il2CppAssets.Scripts.Unity.Menu.MenuManager.instance.OpenPauseMenu();
        phase = 13;
        wait = 0;
    }

    /// Every profile save of the scenario's map (any key: a boss event's save is filed under its own
    /// savedMapsId, Game.CheckMapDataAndSave VERIFIED-DECOMP 58.2 @0x1816e5cb0 -> SetSavedMap(
    /// save.savedMapsId +0x60, save)), as (key, save).
    static List<(string, Il2CppAssets.Scripts.Models.Profile.MapSaveDataModel)> MapSaves()
    {
        var all = new List<(string, Il2CppAssets.Scripts.Models.Profile.MapSaveDataModel)>();
        try
        {
            foreach (var kv in Il2CppAssets.Scripts.Unity.Game.Player.Data.AllSavedMaps)
                if (kv.Value != null && (kv.Key == Sc.map || kv.Value.mapName == Sc.map)) all.Add((kv.Key, kv.Value));
        }
        catch (Exception) { }
        return all;
    }

    /// A save scenario starts with no save of its map (ProfileModel.RemoveSavedMap each), so a
    /// Continue can't pick up an earlier run's: "# save_cleared <keys>".
    void ClearMapSaves()
    {
        var keys = MapSaves().Select(x => x.Item1).ToList();
        foreach (var k in keys)
        {
            try { Il2CppAssets.Scripts.Unity.Game.Player.Data.RemoveSavedMap(k); } catch (Exception e) { LoggerInstance.Msg("RemoveSavedMap " + k + ": " + e.Message); }
        }
        Out?.WriteLine($"# save_cleared {string.Join(",", keys)}");
    }

    /// ProfileModel.GetSavedMap(map, out save) (as ContinueGamePanel.Initialise); `found` the key
    /// that answered (the scenario's map id), else the map's save under another key (a boss event's).
    static Il2CppAssets.Scripts.Models.Profile.MapSaveDataModel SavedMap(out string found)
    {
        found = null;
        var other = MapSaves().Where(x => x.Item1 != Sc.map).ToList();
        if (other.Count > 0)
        {
            found = other[0].Item1;
            return other[0].Item2;
        }
        var prof = Il2CppAssets.Scripts.Unity.Game.Player.Data;
        var get = prof.GetType().GetMethod("GetSavedMap");
        foreach (var key in new[] { InGameData.Editable?.selectedMap, Sc.map })
        {
            if (string.IsNullOrEmpty(key)) continue;
            var args = new object[get.GetParameters().Length];
            args[0] = key;
            var ok = get.Invoke(prof, args);
            if (ok is bool b && b && args[1] is Il2CppAssets.Scripts.Models.Profile.MapSaveDataModel s) { found = key; return s; }
        }
        return null;
    }

    /// Scenario.save_continue: ContinueGamePanel.ContinueClicked's steps for the map's save.
    /// The texts of what's showing under a "Popup" object (hints, popups), " | " joined.
    static string PopupTexts()
    {
        var texts = new List<string>();
        try
        {
            foreach (var tx in UnityEngine.Object.FindObjectsOfType<Il2CppTMPro.TextMeshProUGUI>())
            {
                if (tx == null || !tx.gameObject.activeInHierarchy || string.IsNullOrWhiteSpace(tx.text)) continue;
                var tr = tx.transform; bool pop = false;
                for (int k = 0; k < 12 && tr != null && !pop; k++, tr = tr.parent) pop = tr.name.IndexOf("Popup", StringComparison.OrdinalIgnoreCase) >= 0 || tr.name.IndexOf("Hint", StringComparison.OrdinalIgnoreCase) >= 0;
                if (pop) texts.Add(tx.text.Replace("\n", " ").Replace("\r", " "));
            }
        }
        catch (Exception e) { texts.Add("error_" + e.GetType().Name); }
        try { texts.Add("menu_or_popup " + (Il2CppAssets.Scripts.Unity.UI_New.Popups.PopupScreen.instance?.IsPopupActive() ?? false)); } catch (Exception) { }
        return string.Join(" | ", texts.Take(12));
    }

    /// The profile's Double Cash / Fast Track (ProfileModel.inGameSettings.doubleCash,
    /// ProfileModel.fastTrackActive). Every run sets the scenario's (off unless it asks) before the
    /// game loads, and saves the profile (Btd6Player.SaveNow @0x1817ae110: the game itself saves
    /// during a run, so values only put back in memory never reached the disk, 2026-12-18). Whatever
    /// ends the run (Done, header, quit) puts back the owner's values from profile_extras_owner.txt
    /// (both off when missing; Scenario.owner_profile_extras sets it) and
    /// saves again.
    static bool? ownerDouble, ownerFast;
    static bool extrasChanged;
    static string OwnerExtrasFile => Path.Combine(dir, "profile_extras_owner.txt");
    static string extrasLine;
    static string proLine;
    static string ownerHero;
    /// The owner's unlockedTier per Pro power id, while `pro_unlock` holds them at 3.
    static Dictionary<string, double> ownerProTiers;
    void SetProfileExtras()
    {
        if (extrasChanged) return;
        try
        {
            if (Sc.pro_unlock)
            {
                var pd = Il2CppAssets.Scripts.Unity.Game.Player.Data.powersProSaveData?.dataByPower;
                var models = Il2CppAssets.Scripts.Unity.Game.instance.model.powersPro;
                ownerProTiers = new Dictionary<string, double>();
                var parts = new List<string>();
                if (pd != null && models != null)
                    foreach (var m in models)
                    {
                        if (m == null) continue;
                        string id = m.name;
                        if (!pd.ContainsKey(id) || pd[id] == null) { parts.Add(id + ":none"); continue; }
                        var sd = pd[id];
                        double was = sd.unlockedTier?.Value ?? 0;
                        ownerProTiers[id] = was;
                        if (sd.unlockedTier == null) sd.unlockedTier = new Il2CppAssets.Scripts.Utils.KonFuze(3);
                        else sd.unlockedTier.Value = 3;
                        parts.Add(id + ":" + was);
                    }
                LoggerInstance.Msg("profile pro unlock: " + string.Join(" ", parts));
                proLine = "# profile_pro_unlock " + string.Join(" ", parts);
            }
        }
        catch (Exception e) { LoggerInstance.Msg("profile pro unlock: " + e.Message); }
        try
        {
            if (!string.IsNullOrEmpty(Sc.hero))
            {
                var pr = Il2CppAssets.Scripts.Unity.Game.Player.Data;
                ownerHero = pr.primaryHero;
                pr.primaryHero = Sc.hero;
                LoggerInstance.Msg($"profile hero: {Sc.hero} (was {ownerHero})");
            }
        }
        catch (Exception e) { LoggerInstance.Msg("profile hero: " + e.Message); }
        try
        {
            var player = Il2CppAssets.Scripts.Unity.Game.Player;
            var prof = player.Data;
            if (!string.IsNullOrWhiteSpace(Sc.owner_profile_extras))
                File.WriteAllText(OwnerExtrasFile, Sc.owner_profile_extras.Trim());
            // (No file: both off. The profile itself can't be trusted here: the extras_* runs of
            // 2026-12-17 left it with both on, and every recording before them matched the clone's
            // undoubled cash at the round they asked for, so the owner had both off.)
            if (!File.Exists(OwnerExtrasFile))
                File.WriteAllText(OwnerExtrasFile, "0 0");
            var f = File.ReadAllText(OwnerExtrasFile).Split((char[])null, StringSplitOptions.RemoveEmptyEntries);
            ownerDouble = f.Length > 0 && f[0] == "1";
            ownerFast = f.Length > 1 && f[1] == "1";
            bool wasD = prof.inGameSettings.doubleCash, wasF = prof.fastTrackActive;
            prof.inGameSettings.doubleCash = Sc.double_cash;
            prof.fastTrackActive = Sc.fast_track;
            extrasChanged = true;
            player.SaveNow();
            LoggerInstance.Msg($"profile extras: doubleCash {Sc.double_cash} fastTrack {Sc.fast_track} (were {wasD} {wasF}; owner {ownerDouble} {ownerFast})");
            if (proLine != null) extrasLine = proLine + "\n";
            if (ownerHero != null) extrasLine = (extrasLine ?? "") + $"# profile_hero {Sc.hero} were {ownerHero}\n";
            extrasLine = (extrasLine ?? "") + ($"# profile_extras double_cash {(Sc.double_cash ? 1 : 0)} fast_track {(Sc.fast_track ? 1 : 0)} were {(wasD ? 1 : 0)} {(wasF ? 1 : 0)} owner {(ownerDouble == true ? 1 : 0)} {(ownerFast == true ? 1 : 0)}");
        }
        catch (Exception e) { LoggerInstance.Msg("profile extras: " + e.Message); }
    }
    static void RestoreProfileExtras()
    {
        if (!extrasChanged || !ownerDouble.HasValue) return;
        try
        {
            var player = Il2CppAssets.Scripts.Unity.Game.Player;
            var prof = player.Data;
            prof.inGameSettings.doubleCash = ownerDouble.Value;
            prof.fastTrackActive = ownerFast ?? false;
            if (ownerHero != null) prof.primaryHero = ownerHero;
            if (ownerProTiers != null)
            {
                var pd = prof.powersProSaveData?.dataByPower;
                if (pd != null)
                    foreach (var kv in ownerProTiers)
                        if (pd.ContainsKey(kv.Key) && pd[kv.Key]?.unlockedTier != null) pd[kv.Key].unlockedTier.Value = kv.Value;
            }
            player.SaveNow();
            MelonLoader.MelonLogger.Msg($"profile extras: put back doubleCash {ownerDouble} fastTrack {ownerFast} (saved)");
        }
        catch (Exception e) { MelonLoader.MelonLogger.Msg("profile extras restore: " + e.Message); }
        extrasChanged = false;
        extrasLine = null;
        ownerHero = null;
        ownerProTiers = null;
        proLine = null;
    }
    public override void OnApplicationQuit() => RestoreProfileExtras();

    /// InGameData.CreateNewInstance + SetupBoss for the scenario's boss (see phase 0's boss game); the
    /// boss type.
    Il2CppAssets.Scripts.Data.Boss.BossType SetupBossGame(string map, string difficulty, string mode)
    {
        InGameData.CreateNewInstance();
        var dc = Il2CppAssets.Scripts.Models.ServerEvents.DailyChallengeModel.CreateDefaultEditorModel();
        dc.map = map;
        dc.difficulty = difficulty;
        dc.mode = mode;
        var bt = (Il2CppAssets.Scripts.Data.Boss.BossType)Enum.Parse(typeof(Il2CppAssets.Scripts.Data.Boss.BossType), Sc.boss, true);
        var setup = typeof(InGameData).GetMethod("SetupBoss");
        var ps = setup.GetParameters();
        LoggerInstance.Msg("SetupBoss(" + string.Join(", ", ps.Select(x => x.ParameterType.Name + " " + x.Name)) + ")");
        var args = new object[ps.Length];
        int bools = 0;
        for (int k = 0; k < ps.Length; k++)
        {
            var t = ps[k].ParameterType;
            if (t == typeof(string)) args[k] = "rrbtd6";
            else if (t == typeof(Il2CppAssets.Scripts.Data.Boss.BossType)) args[k] = bt;
            // (elite first, then ranked: BossGameData +0x14 / +0x15.)
            else if (t == typeof(bool)) args[k] = bools++ == 0 ? Sc.boss_elite : false;
            else if (t == dc.GetType()) args[k] = dc;
            else if (t.Name.Contains("Int32") || t.Name.Contains("StructArray")) args[k] = Il2CppAssets.Scripts.Unity.UI_New.InGame.BossGameData.DefaultSpawnRounds;
            else if (t.IsEnum) args[k] = Enum.ToObject(t, 0);
            else args[k] = t.IsValueType ? Activator.CreateInstance(t) : null;
        }
        setup.Invoke(InGameData.Editable, args);
        return bt;
    }

    void SaveContinue()
    {
        var d = InGameData.Editable;
        d.selectedMap = Sc.map;
        var save = SavedMap(out var key);
        if (save == null)
        {
            string keys = "?";
            try { var ks = new List<string>(); foreach (var kv in Il2CppAssets.Scripts.Unity.Game.Player.Data.AllSavedMaps) ks.Add(kv.Key); keys = string.Join(",", ks); } catch (Exception) { }
            Done($"error: save_continue: no save for {Sc.map} (saved maps: {keys})");
            return;
        }
        bool compatible = true;
        try { compatible = save.IsCompatible(); } catch (Exception) { }
        loadHealth = save.health;
        Out?.WriteLine($"# save_clock timeStep {save.timeStep} roundTimeStep {save.roundTimeStep} syncedObjectId {save.syncedObjectId} towers {save.placedTowers?.Count ?? -1} bloons {save.bloons?.Count ?? -1} projectiles {save.placedProjectiles?.Count ?? -1}");
        Out?.WriteLine($"# save_found {key} round {save.round} health {F(save.health)} shield {F(save.shield)} mode {save.modeName} difficulty {save.mapDifficulty} gameType {save.gameType} compatible {(compatible ? 1 : 0)} gameVersion {save.gameVersion}");
        if (!compatible) { Done("error: save_continue: save not compatible"); return; }
        // A boss event's save continues into a boss game: InGameData.SetupBoss (VERIFIED-DECOMP 58.2
        // @0x180dff980: gameType 4, bossData, subGameType, checkpointRounds, dcModel, map / mode /
        // difficulty from the DailyChallengeModel) before UI.LoadGame with the save, as the event's
        // play panel does; Editable alone never loaded (save_boss_* "the game never loaded").
        if (!string.IsNullOrEmpty(Sc.boss))
        {
            try { SetupBossGame(Sc.map, save.mapDifficulty, save.modeName); d = InGameData.Editable; d.selectedMap = Sc.map; }
            catch (Exception e) { Done("error: save_continue: boss setup: " + e.Message); return; }
            Out?.WriteLine($"# save_boss {Sc.boss} subGameType {d.subGameType}");
        }
        d.selectedDifficulty = save.mapDifficulty;
        d.selectedMode = save.modeName;
        d.gameType = save.gameType;
        var load = typeof(UI).GetMethod("LoadGame");
        var lps = load.GetParameters();
        var largs = new object[lps.Length];
        for (int k = 0; k < lps.Length; k++)
        {
            var t = lps[k].ParameterType;
            largs[k] = t == save.GetType() || t.IsAssignableFrom(save.GetType()) ? save : t == typeof(bool) ? false : (t.IsValueType ? Activator.CreateInstance(t) : null);
        }
        LoggerInstance.Msg("SimRecorder: save_continue: LoadGame(" + string.Join(", ", lps.Select(x => x.ParameterType.Name + " " + x.Name)) + ")");
        string mods = "?";
        try { mods = save.mods == null ? "none" : save.mods.Count.ToString(); } catch (Exception e) { mods = "error_" + e.GetType().Name; }
        string pkg = "?";
        try { pkg = d.modPackage == null ? "none" : "set"; } catch (Exception) { }
        Out?.WriteLine($"# save_mods save {mods} editable_package {pkg} recorder_package {(ModPackage == null ? "none" : "set")} keep {(Sc.save_mod_package ? 1 : 0)}");
        if (!Sc.save_mod_package) ModPackage = null;
        Out?.WriteLine($"# save_continue {Recorded}");
        MkArmed = Sc.mk;
        settleSim = IntPtr.Zero;
        load.Invoke(UI.instance, largs);
        phase = 11;
        wait = 0;
    }

    /// "# <tag> frame round cash lives towers bloons projectiles has_save" (the profile's save for
    /// the map, ProfileModel.GetSavedMap), one "# <tag>_tower id model x y
    /// worth damage cashEarned" per tower and one "# <tag>_ability towerId model cooldown uses
    /// round-uses charges" per ability (the bridge's list, as the ability bar).
    static void WriteState(string tag)
    {
        var ig = InGame.instance;
        var sim = ig?.bridge?.simulation;
        if (sim == null || Out == null) return;
        var inv = CultureInfo.InvariantCulture;
        int nb = -1, np = -1;
        try { nb = Count(ig.bridge.GetAllBloons()); np = Count(ig.bridge.GetAllProjectiles()); } catch (Exception) { }
        var towers = AllTowers(sim);
        string has = "?";
        try { has = SavedMap(out _) != null ? "1" : "0"; } catch (Exception e) { has = "error_" + e.GetType().Name; }
        Out.WriteLine($"# {tag} frame {Recorded} round {sim.GetCurrentRound()} cash {sim.GetCash(-1).ToString("R", inv)} lives {F(sim.Health)} towers {towers.Count} bloons {nb} projectiles {np} has_save {has}");
        // (Bloons on screen as the save was made: Apopalypse's overlapping rounds, save_apop_*.)
        try
        {
            int k = 0;
            foreach (var bl in sim.factory.GetFactory<Il2CppAssets.Scripts.Simulation.Bloons.Bloon>().up.list)
            {
                if (bl == null) continue;
                if (++k > 400) { Out.WriteLine($"# {tag}_bloon ..."); break; }
                string beh = "?";
                try { beh = bl.bloonBehaviors.Count.ToString(); } catch (Exception) { }
                Out.WriteLine($"# {tag}_bloon {bl.Id.Id} {bl.bloonModel.id} dist {F(bl.distanceTraveled)} health {bl.health} behaviors {beh} spawnRound {bl.spawnRound}");
            }
        }
        catch (Exception e) { Out.WriteLine($"# {tag}_bloon error {e.Message.Split('\n')[0]}"); }
        foreach (var tw in towers)
        {
            try { Out.WriteLine($"# {tag}_tower {tw.Id.Id} {tw.towerModel.name} {F(tw.Position.X)} {F(tw.Position.Y)} worth {F(tw.worth)} damage {tw.damageDealt} cashEarned {F((float)tw.cashEarned)}"); }
            catch (Exception e) { Out.WriteLine($"# {tag}_tower error {e.Message.Split('\n')[0]}"); }
        }
        try
        {
            var alts = ig.bridge.GetAllAbilities(ig.bridge.GetInputId(), true);
            for (int q = 0; q < alts.Count; q++)
            {
                var ab = alts[q]?.ability;
                if (ab == null) continue;
                Out.WriteLine($"# {tag}_ability {(ab.tower == null ? -1 : ab.tower.Id.Id)} {(alts[q].model?.name ?? "?").Replace(' ', '_')} cooldown {F(ab.CooldownRemaining)} uses {ab.activationsThisGame} round {ab.activationsThisRound} charges {ab.currentAdditionalCharges}");
            }
        }
        catch (Exception e) { Out.WriteLine($"# {tag}_ability error {e.Message.Split('\n')[0]}"); }
        Out.Flush();
    }

    void ClosePopups()
    {
        foreach (var btn in UnityEngine.Object.FindObjectsOfType<UnityEngine.UI.Button>())
        {
            if (!btn.gameObject.activeInHierarchy || !btn.interactable) continue;
            var n = btn.gameObject.name;
            if (!n.Contains("Close") && !n.Contains("Exit")) continue;
            var inPopup = false;
            for (var t = btn.transform; t != null; t = t.parent)
                if (t.gameObject.name.Contains("Popup")) { inPopup = true; break; }
            if (!inPopup) continue;
            LoggerInstance.Msg("closing popup via " + n);
            btn.onClick.Invoke();
        }
    }

    internal static string F(float v) => v.ToString("R", CultureInfo.InvariantCulture);
    internal static string Bits(float v) => BitConverter.SingleToInt32Bits(v).ToString("x8");

    static bool ending;

    System.Collections.IEnumerator EndScreen()
    {
        var ig = InGame.instance;
        if (Sc.end == "victory")
        {
            // OnVictory's last step (its rewards / stats / map completion skipped): FadeIn with
            // the victory loot, which opens GetVictorySceneName's menu with GetVictoryScreenData.
            ig.StartCoroutine(ig.ShowVictoryScreen(ig.GetVictoryLoot()));
        }
        else
        {
            // Lose: GetDefeatSceneData(scene, current round, cause of defeat, continue cost)
            // queued on the MenuManager; the cost by round as Lose picks it (round < 21: 100,
            // < 41: 200, < 61: 300, < 81: 400, else 500).
            int round = ig.bridge.GetCurrentRound();
            double cost = round < 21 ? 100 : round < 41 ? 200 : round < 61 ? 300 : round < 81 ? 400 : 500;
            var name = ig.GetDefeatSceneName();
            var cod = new Il2CppSystem.Collections.Generic.List<Il2CppAssets.Scripts.Unity.UI_New.InGame.BloonCoDData>();
            foreach (var e in Sc.end_leaks)
            {
                var d = new Il2CppAssets.Scripts.Unity.UI_New.InGame.BloonCoDData();
                d.id = e[0];
                d.damage = float.Parse(e[1], System.Globalization.CultureInfo.InvariantCulture);
                cod.Add(d);
            }
            var data = ig.GetDefeatSceneData(name, round, cod, new Il2CppAssets.Scripts.Utils.KonFuze(cost));
            Il2CppAssets.Scripts.Unity.Menu.MenuManager.instance.QueueMenu(name, data);
        }
        LoggerInstance.Msg("SimRecorder end screen " + Sc.end);
        float t0 = Time.realtimeSinceStartup;
        double last = 0;
        foreach (var d in Sc.end_shots) last = Math.Max(last, d);
        var shotsLeft = new List<double>(Sc.end_shots);
        bool nextDone = Sc.end_next < 0;
        float nextLog = 0;
        while (Time.realtimeSinceStartup - t0 <= last + 0.05)
        {
            float t = Time.realtimeSinceStartup - t0;
            var screen = UnityEngine.Object.FindObjectOfType<Il2CppAssets.Scripts.Unity.UI_New.GameOver.SummaryScreen>();
            for (int k = shotsLeft.Count - 1; k >= 0; k--)
                if (t >= shotsLeft[k])
                {
                    MelonCoroutines.Start(Shot(Path.Combine(dir, Sc.name + "_end_" + (int)(shotsLeft[k] * 1000) + ".png")));
                    // What the screen says then: every active text under it.
                    if (screen != null)
                        foreach (var tx in screen.GetComponentsInChildren<Il2CppTMPro.TextMeshProUGUI>(false))
                            LoggerInstance.Msg($"end text t={shotsLeft[k]:F2} {PathOf(tx.transform)} = {tx.text.Replace('\n', '|')}");
                    shotsLeft.RemoveAt(k);
                }
            // The screen's Animator: AnimationIndex and the current state (hashes, as
            // Animator.StringToHash: CRC32 of the name; strings don't cross the interop).
            if (t >= nextLog)
            {
                nextLog = t + 0.25f;
                var an = screen != null ? screen.GetComponent<Animator>() : null;
                if (an != null)
                {
                    var st = an.GetCurrentAnimatorStateInfo(0);
                    LoggerInstance.Msg($"end anim t={t:F2} AnimationIndex={an.GetInteger(1140694833)} state={st.shortNameHash} norm={st.normalizedTime:F3}");
                }
                else LoggerInstance.Msg($"end anim t={t:F2} no screen");
            }
            if (!nextDone && t >= Sc.end_next && screen != null)
            {
                nextDone = true;
                screen.OnNextClicked();
                LoggerInstance.Msg($"end next pressed t={t:F2}");
            }
            yield return null;
        }
        float t1 = Time.realtimeSinceStartup;
        while (Time.realtimeSinceStartup - t1 < 1) yield return null;
        Done("ok");
    }

    // Scenario.menu: the menu's screenshots, then the end.
    System.Collections.IEnumerator MenuShots()
    {
        float t0 = Time.realtimeSinceStartup;
        var left = new List<double>(Sc.menu_shots);
        double last = 0;
        foreach (var d in left) last = Math.Max(last, d);
        int clicked = 0;
        while (Time.realtimeSinceStartup - t0 <= last + 0.05)
        {
            float t = Time.realtimeSinceStartup - t0;
            if (clicked < Sc.menu_clicks.Count && t >= 1 + 0.5 * clicked)
            {
                var name = Sc.menu_clicks[clicked++];
                var go = GameObject.Find(name);
                if (go == null)
                    foreach (var tr in UnityEngine.Object.FindObjectsOfType<Transform>())
                        if (tr.gameObject.activeInHierarchy && tr.name == name) { go = tr.gameObject; break; }
                var btn = go?.GetComponent<UnityEngine.UI.Button>();
                var tog = go?.GetComponent<UnityEngine.UI.Toggle>();
                if (btn != null) btn.onClick.Invoke(); else if (tog != null) tog.isOn = true;
                LoggerInstance.Msg($"menu click {name}: {(btn != null ? "button" : tog != null ? "toggle" : "not found")}");
            }
            for (int k = left.Count - 1; k >= 0; k--)
                if (t >= left[k])
                {
                    MelonCoroutines.Start(Shot(Path.Combine(dir, Sc.name + "_menu_" + (int)(left[k] * 1000) + ".png")));
                    left.RemoveAt(k);
                }
            yield return null;
        }
        float t1 = Time.realtimeSinceStartup;
        while (Time.realtimeSinceStartup - t1 < 1) yield return null;
        Done("ok");
    }

    bool perfStarted, perfSpawned;
    int perfFrames, perfEmpty;
    StreamWriter PerfOut;
    readonly List<float> perfMs = new();
    readonly List<double> perfCpu = new(), perfWs = new(), perfPriv = new();
    int perfBloonsMax;
    float perfT0, perfLastSample;
    TimeSpan perfCpuLast;
    static string P(double v) => v.ToString("F3", CultureInfo.InvariantCulture);

    // One rendered frame of a performance run (Scenario.perf).
    void PerfFrame()
    {
        var ig = InGame.instance;
        if (ig == null || ig.bridge == null || ig.bridge.simulation == null) return;
        var sim = ig.bridge.simulation;
        if (!perfStarted)
        {
            perfStarted = true;
            HarmonyInstance.UnpatchSelf();
            // Never the real end of a game: the victory / defeat blocks go back on (called once a
            // game, no per-frame cost).
            try
            {
                HarmonyInstance.CreateClassProcessor(typeof(NoVictoryPatch)).Patch();
                HarmonyInstance.CreateClassProcessor(typeof(NoLosePatch)).Patch();
            }
            catch (Exception e) { LoggerInstance.Msg("perf: re-patch victory/lose: " + e.Message); }
            QualitySettings.vSyncCount = 0;
            Application.targetFrameRate = -1;
            perfMs.Clear(); perfCpu.Clear(); perfWs.Clear(); perfPriv.Clear();
            perfBloonsMax = 0;
            PerfOut = new StreamWriter(Path.Combine(dir, Sc.name + ".perf"), false, new UTF8Encoding(false));
            PerfOut.WriteLine($"# SimRecorder perf v2 {Sc.name}");
            PerfOut.WriteLine($"# meta game=BTD6 version={Application.version} map={Sc.map} difficulty={Sc.difficulty} mode={Sc.mode} round={sim.GetCurrentRound() + 1} " +
                $"towers={Sc.towers.Count} spawn={(string.IsNullOrEmpty(Sc.perf_spawn) ? "none" : Sc.perf_spawn + "x" + Sc.perf_spawn_count)} " +
                $"screen={Screen.width}x{Screen.height} cpus={Environment.ProcessorCount} os={SystemInfo.operatingSystem.Replace(' ', '_')} " +
                $"cpu={SystemInfo.processorType.Trim().Replace(' ', '_')} gpu={SystemInfo.graphicsDeviceName.Trim().Replace(' ', '_')} ram_mb={SystemInfo.systemMemorySize}");
            PerfOut.WriteLine("# f <frame> <ms> <bloons> <round>");
            PerfOut.WriteLine("# s <seconds> <frame> <cpu_pct> <working_set_mb> <private_mb> <bloons>");
            var pr = System.Diagnostics.Process.GetCurrentProcess();
            perfCpuLast = pr.TotalProcessorTime;
            perfT0 = perfLastSample = Time.realtimeSinceStartup;
            LoggerInstance.Msg($"perf: patches removed at recorded frame {Recorded}, measuring");
        }
        perfFrames++;
        if (Sc.lives > 0 && sim.Health < Sc.lives / 2) sim.SetHealth((float)Sc.lives, true);
        if (!perfSpawned && !string.IsNullOrEmpty(Sc.perf_spawn) && perfFrames >= Sc.perf_spawn_frame)
        {
            perfSpawned = true;
            var arr = new Il2CppInterop.Runtime.InteropTypes.Arrays.Il2CppReferenceArray<Il2CppAssets.Scripts.Models.Rounds.BloonEmissionModel>(Sc.perf_spawn_count);
            for (int i = 0; i < Sc.perf_spawn_count; i++)
                arr[i] = new Il2CppAssets.Scripts.Models.Rounds.BloonEmissionModel(Sc.perf_spawn, 0f, Sc.perf_spawn, false, (Il2CppAssets.Scripts.Models.TowerSets.TowerSet)0);
            ig.bridge.SpawnBloons(arr, sim.GetCurrentRound(), 0);
            LoggerInstance.Msg($"perf: sent {Sc.perf_spawn_count} {Sc.perf_spawn} at frame {perfFrames}");
        }
        int nb = sim.factory.GetFactory<Bloon>().up.list.Count;
        if (nb > perfBloonsMax) perfBloonsMax = nb;
        int round = sim.GetCurrentRound() + 1;
        float ms = Time.unscaledDeltaTime * 1000f;
        perfMs.Add(ms);
        PerfOut.WriteLine($"f {perfFrames} {P(ms)} {nb} {round}");
        float now = Time.realtimeSinceStartup;
        if (now - perfLastSample >= 1f)
        {
            var pr = System.Diagnostics.Process.GetCurrentProcess();
            var cpu = pr.TotalProcessorTime;
            double pct = (cpu - perfCpuLast).TotalSeconds / (now - perfLastSample) / Environment.ProcessorCount * 100.0;
            double ws = pr.WorkingSet64 / 1048576.0, priv = pr.PrivateMemorySize64 / 1048576.0;
            perfCpu.Add(pct); perfWs.Add(ws); perfPriv.Add(priv);
            PerfOut.WriteLine($"s {P(now - perfT0)} {perfFrames} {P(pct)} {P(ws)} {P(priv)} {nb}");
            perfCpuLast = cpu;
            perfLastSample = now;
        }
        perfEmpty = perfSpawned && nb == 0 ? perfEmpty + 1 : 0;
        if (perfEmpty > 60) Done("ok: all popped");
        else if (perfFrames >= Sc.perf_frames) Done("ok: frames");
        else if (Sc.perf_until_round > 0 && round >= Sc.perf_until_round) Done("ok: round " + round);
    }

    // The perf summary and end line (Done): FPS average and 1% / 0.1% lows, CPU and RAM.
    void PerfClose(string why)
    {
        if (PerfOut == null) return;
        try
        {
            int n = perfMs.Count;
            double total = 0; foreach (var m in perfMs) total += m;
            var sorted = new List<float>(perfMs); sorted.Sort(); sorted.Reverse();
            double Low(double frac)
            {
                int k = Math.Max(1, (int)Math.Ceiling(n * frac));
                double t = 0; for (int i = 0; i < k && i < n; i++) t += sorted[i];
                return t > 0 ? 1000.0 * k / t : 0;
            }
            double Avg(List<double> l) { double t = 0; foreach (var v in l) t += v; return l.Count > 0 ? t / l.Count : 0; }
            double Max(List<double> l) { double t = 0; foreach (var v in l) t = Math.Max(t, v); return t; }
            if (n > 0)
                PerfOut.WriteLine($"# summary frames={n} seconds={P(total / 1000.0)} fps_avg={P(1000.0 * n / total)} fps_low1={P(Low(0.01))} fps_low01={P(Low(0.001))} " +
                    $"ms_avg={P(total / n)} ms_max={P(sorted[0])} cpu_avg={P(Avg(perfCpu))} cpu_max={P(Max(perfCpu))} ws_avg_mb={P(Avg(perfWs))} ws_max_mb={P(Max(perfWs))} " +
                    $"private_avg_mb={P(Avg(perfPriv))} private_max_mb={P(Max(perfPriv))} bloons_max={perfBloonsMax}");
            PerfOut.WriteLine("# end " + why);
            PerfOut.Flush();
            PerfOut.Dispose();
        }
        catch (Exception e) { LoggerInstance.Msg("perf summary: " + e.Message); }
        PerfOut = null;
    }

    // The Freeplay button (NetworkedUnityToSimulation.EnterFreeplay_Impl @0x18159d240) in its
    // order: InGame.StartFreePlay, the simulation's blockAutoPlay (+0x1de) = 1 and matchJustWon
    // (+0x1da) = 0, the bridge's allowFreeplay / allowContinueOrRestart off.
    void EnterFreeplay()
    {
        InGame.instance.StartFreePlay();
        var bridge = InGame.instance.bridge;
        var sim = bridge?.simulation;
        if (sim != null)
        {
            try { sim.blockAutoPlay = true; sim.matchJustWon = false; }
            catch (Exception e) { LoggerInstance.Msg("freeplay flags: " + e.Message); }
        }
        try
        {
            var nb = bridge?.TryCast<Il2CppAssets.Scripts.Unity.Bridge.NetworkedUnityToSimulation>();
            if (nb != null) { nb.allowFreeplay = false; nb.allowContinueOrRestart = false; }
        }
        catch (Exception e) { LoggerInstance.Msg("freeplay bridge flags: " + e.Message); }
        LoggerInstance.Msg($"SimRecorder: StartFreePlay (scenario freeplay) at frame {Recorded}, matchJustWon off; paused {Il2CppAssets.Scripts.Simulation.TimeManager.gamePaused} timeScale {Time.timeScale}");
    }

    // Visible, interactable buttons whose label (lowercase) passes `want`: onClick, as a click.
    void PressButtons(Func<string, bool> want)
    {
        foreach (var btn in UnityEngine.Object.FindObjectsOfType<UnityEngine.UI.Button>())
        {
            if (!btn.gameObject.activeInHierarchy || !btn.interactable) continue;
            var label = btn.GetComponentInChildren<Il2CppTMPro.TMP_Text>();
            var text = label == null ? "" : label.text.Trim().ToLowerInvariant();
            if (text.Length == 0 || !want(text)) continue;
            LoggerInstance.Msg($"SimRecorder: pressing '{label.text}' ({PathOf(btn.transform)}) at frame {Recorded}");
            Out?.WriteLine($"# pressed {text.Replace(' ', '_')} {Recorded}");
            try { btn.onClick.Invoke(); } catch (Exception e) { LoggerInstance.Msg("press: " + e.Message); }
        }
    }

    // Why a recording made no progress: time, simulation and on-screen state, to the log.
    void LogStuck()
    {
        try
        {
            var sim = InGame.instance?.bridge?.simulation;
            string s = $"SimRecorder: stuck {StuckSeconds}s at frame {Recorded}/{Sc.frames}: timeScale {Time.timeScale} " +
                $"gamePaused {Il2CppAssets.Scripts.Simulation.TimeManager.gamePaused} coopPaused {Il2CppAssets.Scripts.Simulation.TimeManager.coopPaused} " +
                $"inBetweenRounds {Il2CppAssets.Scripts.Simulation.TimeManager.inBetweenRounds} replayMult {Il2CppAssets.Scripts.Simulation.TimeManager.replayTimeScaleMultiplier}";
            if (sim != null)
                s += $" round {sim.GetCurrentRound()} matchJustWon {sim.matchJustWon} blockAutoPlay {sim.blockAutoPlay} freeplay {FreeplayEntered}";
            LoggerInstance.Msg(s);
            var names = new List<string>();
            foreach (var t in UnityEngine.Object.FindObjectsOfType<RectTransform>())
            {
                var n = t.gameObject.name;
                if (t.gameObject.activeInHierarchy && (n.Contains("Popup") || n.Contains("Panel") || n.Contains("Screen")) && names.Count < 40)
                    names.Add(n);
            }
            LoggerInstance.Msg("on screen: " + string.Join(", ", names));
            var buttons = new List<string>();
            foreach (var btn in UnityEngine.Object.FindObjectsOfType<UnityEngine.UI.Button>())
            {
                if (!btn.gameObject.activeInHierarchy || buttons.Count >= 40) continue;
                var label = btn.GetComponentInChildren<Il2CppTMPro.TMP_Text>();
                buttons.Add($"{btn.gameObject.name}='{(label == null ? "" : label.text.Trim())}'{(btn.interactable ? "" : "(off)")}");
            }
            LoggerInstance.Msg("buttons: " + string.Join(", ", buttons));
            Out?.WriteLine("# stuck " + s.Substring("SimRecorder: stuck ".Length));
        }
        catch (Exception e) { LoggerInstance.Msg("stuck diagnostics: " + e.Message); }
    }

    internal void Done(string why)
    {
        // (The profile's Double Cash / Fast Track back as they were, whatever ended the run.)
        RestoreProfileExtras();
        PerfClose(why);
        BakeSnapshotPatch.Flush();
        Out?.WriteLine("# end " + why);
        Out?.Flush();
        Out?.Dispose();
        Out = null;
        FxOut?.WriteLine("# end " + why);
        FxOut?.Flush();
        FxOut?.Dispose();
        FxOut = null;
        LoggerInstance.Msg("SimRecorder done: " + why);
        phase = -1;
        if (Speed > 1) Il2CppAssets.Scripts.Simulation.TimeManager.replayTimeScaleMultiplier = 1;
        if (batch && Sc != null)
        {
            LoggerInstance.Msg($"SimRecorder finished {Sc.name}: {why}");
            try { if (batchFile != null) File.Delete(batchFile); } catch (Exception e) { LoggerInstance.Msg("batch delete: " + e.Message); }
            batchFile = null;
            // A performance run removed the recorder's patches: the rest need a fresh launch.
            if (Sc.perf || NextBatchFile() == null) { Application.Quit(); return; }
            phase = 40;
            wait = 0;
            return;
        }
        if (Sc != null && Sc.quit) Application.Quit();
    }
}

// A recording never really ends the game: InGame.OnVictory (map completion, Monkey Money, XP,
// achievements, stats, analytics) and InGame.Lose (stats, analytics) are skipped while a
// scenario runs; end screens come only from Scenario.end, which opens them without either.
/// PropManager.CreateProps (VERIFIED-DECOMP 58.2: PropManager.OnInitialised @0x18127ffa0 calls it outside
/// the editor): a custom map's props go in here, each prop area through Map.CreatePropArea(area, true)
/// @0x181294c80, which sells towers CanPlace now refuses (FindAndDestroyTowersIfInInvalidLocations
/// @0x180f56d30). Phase 1 places a custom map's towers only after it ran.
/// PolyLineNodes / CurvedLineNodes / BezierLineNodes.GetPointInfo (@0x1814b0e80 / @0x1814a81b0 /
/// @0x1814a71c0) read each child node's native Transform.position while the map's paths are built.
/// The prefix records those children (Transform.position and localPosition as raw float bits, plus
/// the parent chain) for DumpMap's `node` lines: export_map.py's world_f32 is checked against them
/// (Spillway's rotated, mirrored "Curve" nodes are 1 ulp off).
[HarmonyPatch]
static class LineNodesCapturePatch
{
    internal static readonly List<string> Lines = new();
    internal static readonly HashSet<IntPtr> Seen = new();
    static IEnumerable<System.Reflection.MethodBase> TargetMethods()
    {
        foreach (var t in new[] { typeof(Il2CppAssets.Scripts.Unity.Map.PolyLineNodes), typeof(Il2CppAssets.Scripts.Unity.Map.CurvedLineNodes), typeof(Il2CppAssets.Scripts.Unity.Map.BezierLineNodes) })
            foreach (var mi in t.GetMethods(System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.DeclaredOnly))
                if (mi.Name == "GetPointInfo") yield return mi;
    }
    static void Prefix(Component __instance)
    {
        try
        {
            if (__instance == null || !Seen.Add(__instance.Pointer)) return;
            var pa = __instance.transform;
            var chain = new StringBuilder();
            for (var up = pa; up != null; up = up.parent) chain.Insert(0, (chain.Length > 0 ? "/" : "") ).Insert(0, up.name);
            string kind = __instance.GetIl2CppType().Name;
            for (int i = 0; i < pa.childCount; i++)
            {
                var tr = pa.GetChild(i);
                var p = tr.position; var l = tr.localPosition;
                Lines.Add($"node {kind} {chain.ToString().Replace(' ', '_')} {i} {Recorder.Bits(p.x)} {Recorder.Bits(p.y)} {Recorder.Bits(p.z)} {Recorder.Bits(l.x)} {Recorder.Bits(l.y)} {Recorder.Bits(l.z)} {Recorder.F(p.x)} {Recorder.F(p.y)} {Recorder.F(p.z)}");
            }
        }
        catch (Exception e) { Lines.Add("node error " + e.Message); }
    }
}

/// Scenario btd6_mods: UI.LoadGame starts the game from InGameData.Editable, so its modPackage
/// (+0xe8) is the downloaded package then (RuntimeModService.ResolveRunMods plays it). A package of
/// ours left there from an earlier batch scenario is taken out again.
[HarmonyPatch]
static class ModLoadGamePatch
{
    static IEnumerable<System.Reflection.MethodBase> TargetMethods() =>
        typeof(UI).GetMethods(System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.DeclaredOnly).Where(m => m.Name == "LoadGame");
    static Il2CppAssets.Scripts.Unity.GameEditor.Modding.ModPackageModel last;
    static void Prefix()
    {
        try
        {
            var d = InGameData.Editable;
            if (d == null) return;
            if (Recorder.ModPackage != null)
            {
                d.modPackage = Recorder.ModPackage;
                last = Recorder.ModPackage;
                MelonLogger.Msg("SimRecorder: LoadGame with the btd6_mods package");
            }
            else if (last != null && d.modPackage != null && d.modPackage.Pointer == last.Pointer)
            {
                d.modPackage = null;
                last = null;
            }
        }
        catch (Exception e) { MelonLogger.Msg("SimRecorder: modPackage: " + e.Message); }
    }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.MapEditorBehaviors.PropManager), nameof(Il2CppAssets.Scripts.Simulation.MapEditorBehaviors.PropManager.CreateProps))]
static class PropsCreatedPatch
{
    static void Postfix()
    {
        Recorder.PropsCreated = true;
        Recorder.PropsCreatedAt = Time.realtimeSinceStartup;
    }
}

/// MapEditorSceneController.Bake (@0x180e8bc70): TakeSnapshot (@0x180e8f830) renders the custom map's
/// terrain, areas, paths and stamps into one texture (snapShot), shown on a quad under Environment.
/// Saved read-only as CustomMap_<CODE>_bake.png for the clone's custom-map visuals.
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Unity.UI_New.InGame.EditorMenus.MapEditorSceneController), nameof(Il2CppAssets.Scripts.Unity.UI_New.InGame.EditorMenus.MapEditorSceneController.Bake))]
static class BakeSnapshotPatch
{
    static int bakes;
    static Texture2D pending;
    static string pendingPath;
    /// Writes the last bake's PNG (Recorder.Done).
    internal static void Flush()
    {
        if (pending == null) return;
        try { File.WriteAllBytes(pendingPath, ImageConversion.EncodeToPNG(pending).ToArray()); MelonLogger.Msg("SimRecorder: bake written " + Path.GetFileName(pendingPath)); }
        catch (Exception e) { MelonLogger.Msg("SimRecorder: bake write failed: " + e.GetType().Name + " " + e.Message); }
        UnityEngine.Object.Destroy(pending);
        pending = null;
    }
    static void Postfix(Il2CppAssets.Scripts.Unity.UI_New.InGame.EditorMenus.MapEditorSceneController __instance)
    {
        var code = Recorder.Sc?.custom_map;
        if (string.IsNullOrEmpty(code)) return;
        RenderTexture prev = RenderTexture.active;
        try
        {
            var tex = __instance.snapShot;
            if (tex == null) { MelonLogger.Msg("SimRecorder: bake: no snapShot"); return; }
            int w = tex.width, h = tex.height;
            var rt = tex.TryCast<RenderTexture>();
            RenderTexture tmp = null;
            if (rt == null)
            {
                // (A plain texture: blit it to a temporary RenderTexture to read it.)
                tmp = RenderTexture.GetTemporary(w, h, 0, RenderTextureFormat.ARGB32);
                Graphics.Blit(tex, tmp);
            }
            RenderTexture.active = rt ?? tmp;
            var t2 = new Texture2D(w, h, TextureFormat.RGBA32, false);
            t2.ReadPixels(new Rect(0, 0, w, h), 0, 0);
            RenderTexture.active = prev;
            if (tmp != null) RenderTexture.ReleaseTemporary(tmp);
            var png = Path.Combine(MelonLoader.Utils.MelonEnvironment.UserDataDirectory, "SimRecorder", "CustomMap_" + code + "_bake.png");
            // (Encoded and written when the scenario ends (Flush): the encode is a long frame, and
            // the game opened its pause menu after it.)
            if (pending != null) UnityEngine.Object.Destroy(pending);
            pending = t2;
            pendingPath = png;
            // Row order: ReadPixels and EncodeToPNG keep Unity's orientation (texture row 0 = bottom =
            // the PNG's last row), so the PNG is the texture upright; uvStartsAtTop is the graphics
            // API's own storage order, for reference.
            MelonLogger.Msg($"SimRecorder: bake {++bakes}: {tex.GetIl2CppType().Name} {w}x{h} format {(rt != null ? rt.format.ToString() : "-")} -> {Path.GetFileName(png)} at the end (PNG top row = texture top; uvStartsAtTop {SystemInfo.graphicsUVStartsAtTop})");
        }
        catch (Exception e) { MelonLogger.Msg("SimRecorder: bake save failed: " + e.GetType().Name + " " + e.Message); }
        finally { RenderTexture.active = prev; }
    }
}

/// The boss game's profile / UI / leaderboard side, skipped while recording (a scenario's boss game
/// has no boss event record in the profile; each threw a NullReferenceException out of the bridge,
/// x_boss_*). VERIFIED-DECOMP 58.2, none calls into the simulation or the bridge:
/// - Btd6Player.BossEventBestRound @0x18179d870 (from InGame.RoundEnd): the record's best round.
/// - InGame.BossDefeated @0x180dc4d50 (BridgeMessagingDelegates.OnBossDefeatedEvent): achievements,
///   HasDefeatedBossTier / DefeatedBossTier, leaderboard score submission (online), analytics, menus.
/// - InGame.CheckForMissedBossTierRewards @0x180dc93a0: Btd6Player.DefeatedBossTier only.
/// - InGame.CheckBossScoreEventSubmission / CheckBossTierEventSubmission: social-season stats.
/// - Btd6Player.HasDefeatedBossTier (false) / DefeatedBossTier / CompleteBossEvent: the record itself.
[HarmonyPatch]
static class NoBossProfilePatch
{
    static readonly HashSet<string> logged = new();
    static IEnumerable<System.Reflection.MethodBase> TargetMethods()
    {
        var p = typeof(Il2CppAssets.Scripts.Unity.Player.Btd6Player);
        foreach (var n in new[] { "BossEventBestRound", "DefeatedBossTier", "CompleteBossEvent" })
            yield return AccessTools.Method(p, n);
        foreach (var n in new[] { "BossDefeated", "CheckForMissedBossTierRewards", "CheckBossScoreEventSubmission", "CheckBossTierEventSubmission" })
            yield return AccessTools.Method(typeof(InGame), n);
    }
    static bool Prefix(System.Reflection.MethodBase __originalMethod)
    {
        if (Recorder.Sc == null) return true;
        if (logged.Add(__originalMethod.Name)) MelonLogger.Msg($"SimRecorder: skipped {__originalMethod.DeclaringType.Name}.{__originalMethod.Name} (boss profile/UI only)");
        return false;
    }
}

/// InGame.EndTrackAnalytics (@0x180dcdce0, from InGame.Quit) while a scenario is loaded (incl. the batch's
/// QuitToMainMenu, phase 40): analytics only (bridge reads, AnalyticsManager posts). Its
/// RetrieveTopScoreAndPostAnalytics (@0x180ddcdb0) reads the boss event record and threw on x_boss_*.
[HarmonyPatch(typeof(InGame), "EndTrackAnalytics")]
static class NoEndAnalyticsPatch
{
    static bool logged;
    static bool Prefix()
    {
        if (Recorder.Sc == null) return true;
        if (!logged) { logged = true; MelonLogger.Msg("SimRecorder: skipped InGame.EndTrackAnalytics (analytics only)"); }
        return false;
    }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Unity.Player.Btd6Player), nameof(Il2CppAssets.Scripts.Unity.Player.Btd6Player.HasDefeatedBossTier))]
static class NoBossTierQueryPatch
{
    static bool Prefix(ref bool __result)
    {
        if (Recorder.Sc == null) return true;
        __result = false;
        return false;
    }
}

/// MenuManager.OpenPauseMenu while a scenario sets up or records: skipped (the 6 custom maps stuck at
/// frame 0 paused, PauseScreenUI loaded ~1 s after the bake PNG's frame hitch). The caller is logged.
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Unity.Menu.MenuManager), nameof(Il2CppAssets.Scripts.Unity.Menu.MenuManager.OpenPauseMenu))]
static class NoPauseMenuPatch
{
    static bool Prefix()
    {
        if (!Recorder.Running || Recorder.AllowPause) return true;
        var st = Environment.StackTrace.Split('\n').Skip(1).Take(8).Select(x => x.Trim());
        MelonLogger.Msg("SimRecorder: blocked MenuManager.OpenPauseMenu while recording; from " + string.Join(" | ", st));
        return false;
    }
}

[HarmonyPatch(typeof(InGame), nameof(InGame.OnVictory))]
static class NoVictoryPatch
{
    static bool Prefix()
    {
        if (Recorder.Sc == null) return true;
        MelonLogger.Msg("SimRecorder: blocked InGame.OnVictory (no rewards or profile changes)");
        if (Recorder.Sc.freeplay && InGame.instance != null && !Recorder.FreeplayEntered)
        {
            // Pressed as the Freeplay button would be: on the next OnUpdate (Recorder.EnterFreeplay),
            // not here inside Simulation.Simulate's RoundEnd.
            Recorder.FreeplayEntered = true;
            Recorder.FreeplayPending = true;
            Recorder.Out?.WriteLine($"# freeplay {Recorder.Recorded}");
        }
        return false;
    }
}

[HarmonyPatch(typeof(InGame), nameof(InGame.Lose))]
static class NoLosePatch
{
    static bool Prefix()
    {
        if (Recorder.Sc == null) return true;
        if (Recorder.Sc.defeat_action == "continue" || Recorder.Sc.defeat_action == "restart")
        {
            MelonLogger.Msg("SimRecorder: InGame.Lose runs (defeat_action " + Recorder.Sc.defeat_action + ")");
            return true;
        }
        MelonLogger.Msg("SimRecorder: blocked InGame.Lose");
        return false;
    }
}

// Btd6Player.DrainXP (InGame.RoundEnd): what the round earned, the player's rank XP and each
// tower's ("X frame total id:xp ...").
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Unity.Player.Btd6Player), nameof(Il2CppAssets.Scripts.Unity.Player.Btd6Player.DrainXP))]
static class DrainXpPatch
{
    static void Prefix(Il2CppAssets.Scripts.Unity.Bridge.Xp xpToDrain)
    {
        var w = Recorder.Out;
        var xp = xpToDrain;
        if (Recorder.Sc == null || w == null || xp == null) return;
        var sb = new StringBuilder($"X {Recorder.Recorded} {Recorder.F(xp.account)}");
        if (xp.towers != null)
            foreach (var kv in xp.towers) sb.Append(' ').Append(kv.Key).Append(':').Append(Recorder.F(kv.Value));
        w.WriteLine(sb.ToString());
    }
}

// (No Harmony patch on Targetting.CanHitMoab: its by-ref Vector3 offset doesn't survive the
// Il2CppInterop trampoline, and the game then aims at the MOAB's centre (moab_* recordings made with it,
// 2026-11-15, were wrong and re-recorded).)

// RotateToTarget.ApplyRotation (with rotprobe): "RP frame tower targetX targetY targetZ
// towerX towerY rotationBefore" before it runs, and "RQ frame tower rotationAfter" after.
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.RotateToTarget), nameof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.RotateToTarget.ApplyRotation))]
static class RotProbePatch
{
    static void Prefix(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.RotateToTarget __instance)
    {
        var w = Recorder.Out;
        if (Recorder.Sc == null || w == null || !Recorder.Sc.rotprobe) return;
        try
        {
            var at = __instance.attack; var t = at.tower; var tp = at.target.Position;
            w.WriteLine($"RP {Recorder.Recorded} {t.Id.Id} {Recorder.F(tp.x)} {Recorder.F(tp.y)} {Recorder.F(tp.z)} {Recorder.F(t.Position.X)} {Recorder.F(t.Position.Y)} {Recorder.F(t.Rotation)}");
        }
        catch { }
    }
    static void Postfix(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.RotateToTarget __instance)
    {
        var w = Recorder.Out;
        if (Recorder.Sc == null || w == null || !Recorder.Sc.rotprobe) return;
        try { var t = __instance.attack.tower; w.WriteLine($"RQ {Recorder.Recorded} {t.Id.Id} {Recorder.F(t.Rotation)}"); } catch { }
    }
}

// Bloon.SetRotation on MOAB-class bloons: "SR frame bloon r rotationAfter" (with canhitmoab).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Bloons.Bloon), nameof(Il2CppAssets.Scripts.Simulation.Bloons.Bloon.SetRotation))]
static class SetRotationPatch
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Bloons.Bloon __instance, float __0)
    {
        var w = Recorder.Out;
        if (Recorder.Sc == null || w == null || !Recorder.Sc.canhitmoab) return;
        try { if (__instance.bloonModel.isMoab) w.WriteLine($"SR {Recorder.Recorded} {__instance.Id.Id} {Recorder.F(__0)} {Recorder.F(__instance.Rotation)}"); } catch { }
    }
}

// Attack.GetPathSegmentsInRangeFast (with segprobe): "SG frame tower range from(x y z) | path:min:inRange:canSeeCamo:lineOfSight ..."
// (read-only postfix: the list it returns).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Attack), nameof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Attack.GetPathSegmentsInRangeFast))]
static class SegProbePatch
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Attack __instance, float __0,
        Il2CppSystem.Collections.Generic.List<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.PathSegmentInRange> __result)
    {
        var w = Recorder.Out;
        var sc = Recorder.Sc;
        if (sc == null || !sc.segprobe || (w != null && (Recorder.Recorded < sc.segprobe_from || Recorder.Recorded > sc.segprobe_to))) return;
        try
        {
            var tw = __instance.tower;
            var sb = new StringBuilder($"SG {Recorder.Recorded} {tw?.Id.Id} {Recorder.F(__0)} {Recorder.F(tw.Position.X)} {Recorder.F(tw.Position.Y)} {Recorder.F(tw.Position.Z)} |");
            if (__result != null)
                for (int i = 0; i < __result.Count; i++)
                {
                    var r = __result[i];
                    sb.Append($" {Recorder.F(r.segment.min)}:{(r.inRange ? 1 : 0)}{(r.canSeeCamo ? 1 : 0)}{(r.lineOfSight ? 1 : 0)}");
                }
            if (w != null) w.WriteLine(sb.ToString()); else Recorder.PreLines.Add(sb.ToString());
        }
        catch (System.Exception e) { w?.WriteLine($"SG err {e.GetType().Name} {e.Message}"); }
    }
}

// Map area probe (with areaprobe, read-only): "AC frame create|destroy name id", around
// Map.FindAndDestroyTowersIfInInvalidLocations "AZ frame pre|post area | tower:z:areaPlacedOn ...",
// and each Map.CanPlace with a tower "ACP frame tower result foundAreaName:id".
static class AreaProbe
{
    public static bool On => Recorder.Sc != null && Recorder.Sc.areaprobe;
    public static void Line(string l) { var w = Recorder.Out; if (w != null) w.WriteLine(l); else Recorder.PreLines.Add(l); }
    public static string Towers()
    {
        var sb = new StringBuilder();
        try
        {
            var ts = InGame.instance.bridge.simulation.factory.GetFactory<Il2CppAssets.Scripts.Simulation.Towers.Tower>().up.list;
            for (int j = 0; j < ts.Count; j++)
            {
                var t = ts[j];
                if (t == null || t.IsDestroyed) continue;
                sb.Append($" {t.Id.Id}:{Recorder.F(t.Position.Z)}:{t.areaPlacedOn}");
            }
        }
        catch (System.Exception e) { sb.Append($" err {e.GetType().Name}"); }
        return sb.ToString();
    }
    public static string Name(Il2CppAssets.Scripts.Simulation.Track.Area a)
    {
        if (a == null) return "null";
        try { return $"{a.areaModel?.name}:{a.GetAreaID()}"; } catch { return "?"; }
    }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Track.Map), nameof(Il2CppAssets.Scripts.Simulation.Track.Map.FindAndDestroyTowersIfInInvalidLocations))]
static class AreaProbeFindPatch
{
    static void Prefix(Il2CppAssets.Scripts.Simulation.Track.Area __0) { if (AreaProbe.On) AreaProbe.Line($"AZ {Recorder.Recorded} pre {AreaProbe.Name(__0)} |{AreaProbe.Towers()}"); }
    static void Postfix(Il2CppAssets.Scripts.Simulation.Track.Area __0) { if (AreaProbe.On) AreaProbe.Line($"AZ {Recorder.Recorded} post {AreaProbe.Name(__0)} |{AreaProbe.Towers()}"); }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Track.Map), nameof(Il2CppAssets.Scripts.Simulation.Track.Map.CreateArea))]
static class AreaProbeCreatePatch
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Track.Area __result) { if (AreaProbe.On) AreaProbe.Line($"AC {Recorder.Recorded} create {AreaProbe.Name(__result)} |{AreaProbe.Towers()}"); }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Track.Map), nameof(Il2CppAssets.Scripts.Simulation.Track.Map.CanPlace))]
static class AreaProbeCanPlacePatch
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Towers.Tower __2, object __3, bool __result)
    {
        if (!AreaProbe.On || __2 == null) return;
        string found = "-";
        try
        {
            var r = __3 as Il2CppAssets.Scripts.Simulation.Track.CanPlaceReturnData;
            if (r != null) found = AreaProbe.Name(r.areaPlacedOn);
        }
        catch (System.Exception e) { found = "err " + e.GetType().Name; }
        AreaProbe.Line($"ACP {Recorder.Recorded} {__2.Id.Id} {(__result ? 1 : 0)} {found} z {Recorder.F(__2.Position.Z)} placed {__2.areaPlacedOn}");
    }
}

// Attack.GetPathSegmentsInRange (with segprobe): as SegProbePatch, "SGR ..." (InitTargetPathSegments' list).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Attack), nameof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Attack.GetPathSegmentsInRange))]
static class SegProbeRangePatch
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Attack __instance, float __0,
        Il2CppSystem.Collections.Generic.List<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.PathSegmentInRange> __result)
    {
        var w = Recorder.Out;
        var sc = Recorder.Sc;
        if (sc == null || !sc.segprobe || (w != null && (Recorder.Recorded < sc.segprobe_from || Recorder.Recorded > sc.segprobe_to))) return;
        try
        {
            var tw = __instance.tower;
            var sb = new StringBuilder($"SGR {Recorder.Recorded} {tw?.Id.Id} {Recorder.F(__0)} {Recorder.F(tw.Position.X)} {Recorder.F(tw.Position.Y)} {Recorder.F(tw.Position.Z)} |");
            if (__result != null)
                for (int i = 0; i < __result.Count; i++)
                {
                    var r = __result[i];
                    sb.Append($" {Recorder.F(r.segment.min)}:{(r.inRange ? 1 : 0)}{(r.canSeeCamo ? 1 : 0)}{(r.lineOfSight ? 1 : 0)}");
                }
            if (w != null) w.WriteLine(sb.ToString()); else Recorder.PreLines.Add(sb.ToString());
        }
        catch (System.Exception e) { w?.WriteLine($"SGR err {e.GetType().Name} {e.Message}"); }
    }
}

// TargetSupplierSharedRange.PressTheGridsTogether (with segprobe): "SP frame | min:inRange:canSeeCamo:lineOfSight ..."
// (read-only postfix: the pressed list Advanced Intel's attack targets on).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.TargetSupplierSharedRange), "PressTheGridsTogether")]
static class SharedPressProbe
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.TargetSupplierSharedRange __instance,
        Il2CppSystem.Collections.Generic.List<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.PathSegmentInRange> __result)
    {
        var w = Recorder.Out;
        var sc = Recorder.Sc;
        if (sc == null || !sc.segprobe) return;
        try
        {
            var sb = new StringBuilder($"SP {Recorder.Recorded} |");
            if (__result != null)
                for (int i = 0; i < __result.Count; i++)
                {
                    var r = __result[i];
                    sb.Append($" {Recorder.F(r.segment.min)}:{(r.inRange ? 1 : 0)}{(r.canSeeCamo ? 1 : 0)}{(r.lineOfSight ? 1 : 0)}");
                }
            if (w != null) w.WriteLine(sb.ToString()); else Recorder.PreLines.Add(sb.ToString());
        }
        catch (System.Exception e) { w?.WriteLine($"SP err {e.GetType().Name} {e.Message}"); }
    }
}

// Area.Intersects(from, to, ...) returning true (with segprobe): "AI frame area from(x y) to(x y) ip(x y) edge p0 p1".
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Track.Area), nameof(Il2CppAssets.Scripts.Simulation.Track.Area.Intersects),
    new[] { typeof(Il2CppAssets.Scripts.Simulation.SMath.Vector2), typeof(Il2CppAssets.Scripts.Simulation.SMath.Vector2),
            typeof(Il2CppAssets.Scripts.Simulation.SMath.Vector2), typeof(Il2CppAssets.Scripts.Simulation.SMath.Vector2), typeof(Il2CppAssets.Scripts.Simulation.SMath.Vector2) },
    new[] { ArgumentType.Normal, ArgumentType.Normal, ArgumentType.Ref, ArgumentType.Ref, ArgumentType.Ref })]
static class AreaIntersectsProbe
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Track.Area __instance, Il2CppAssets.Scripts.Simulation.SMath.Vector2 __0,
        Il2CppAssets.Scripts.Simulation.SMath.Vector2 __1, ref Il2CppAssets.Scripts.Simulation.SMath.Vector2 __2,
        ref Il2CppAssets.Scripts.Simulation.SMath.Vector2 __3, ref Il2CppAssets.Scripts.Simulation.SMath.Vector2 __4, bool __result)
    {
        var sc = Recorder.Sc;
        if (sc == null || !sc.segprobe || !__result || Recorder.Out != null) return;
        try
        {
            Recorder.PreLines.Add($"AI {__instance.name} {Recorder.F(__0.x)} {Recorder.F(__0.y)} {Recorder.F(__1.x)} {Recorder.F(__1.y)} ip {Recorder.F(__4.x)} {Recorder.F(__4.y)} edge {Recorder.F(__2.x)} {Recorder.F(__2.y)} {Recorder.F(__3.x)} {Recorder.F(__3.y)}");
        }
        catch { }
    }
}

// RotateToTarget.ApplyRotation (with canhitmoab): "RT frame tower targetPos(x y z) towerRotation"
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.RotateToTarget), nameof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.RotateToTarget.ApplyRotation))]
static class ApplyRotationPatch
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.RotateToTarget __instance)
    {
        var w = Recorder.Out;
        if (Recorder.Sc == null || w == null || !Recorder.Sc.canhitmoab) return;
        try
        {
            var at = __instance.attack; var tw = at?.tower;
            var tp = at.target.Position;
            w.WriteLine($"RT {Recorder.Recorded} {tw?.Id.Id} {Recorder.F(tp.x)} {Recorder.F(tp.y)} {Recorder.F(tp.z)} {Recorder.F(tw.Rotation)} tw {Recorder.F(tw.Position.X)} {Recorder.F(tw.Position.Y)} {Recorder.F(tw.Position.Z)}");
        }
        catch (System.Exception e) { w.WriteLine($"RT err {e.GetType().Name} {e.Message}"); }
    }
}

// Hero.AddXp: "HX frame amount xpBefore xpAfter levelsGainedThisRound heroXpMultiplier
// endOfRoundHeroXpScale" (Simulation.DistributeXpToHeroes scales the round's XP by both).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Hero), nameof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Hero.AddXp))]
static class HeroAddXpPatch
{
    static float before;
    static void Prefix(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Hero __instance) { try { before = __instance.xp; } catch { } }
    static void Postfix(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Hero __instance, float amount)
    {
        var w = Recorder.Out;
        if (Recorder.Sc == null || w == null) return;
        try
        {
            var sim = InGame.instance?.bridge?.simulation;
            var m = sim?.model;
            w.WriteLine($"HX {Recorder.Recorded} {Recorder.F(amount)} {Recorder.F(before)} {Recorder.F(__instance.xp)} {__instance.levelsGainedThisRound} {(m != null ? Recorder.F(m.heroXpMultiplier) : "-")} {(sim != null ? Recorder.F(sim.endOfRoundHeroXpScale) : "-")}");
        }
        catch (System.Exception e) { w.WriteLine($"HX {Recorder.Recorded} err {e.GetType().Name}"); }
    }
}

[HarmonyPatch(typeof(Simulation), nameof(Simulation.Simulate))]
static class SimulatePatch
{
    static readonly HashSet<string> reported = new();
    internal static void Reset() => reported.Clear();

    // One section of the frame; its first failure is logged with the cause, the rest skipped.
    static void Part(string name, Action a)
    {
        try { a(); }
        catch (Exception e)
        {
            if (reported.Add(name)) MelonLogger.Error($"SimRecorder {name}: {e}");
        }
    }

    // Round-timed and spec-index actions (TowerSpec place_round / sell_round / upgrades[].round /
    // abilities, Scenario.spec_index), after the frame-timed ones: each on its spec's own tower,
    // each written to the body as the harness's "# place / # upgrade / # sell / # tability" line.
    static void SpecActions(Simulation sim)
    {
        var sc = Recorder.Sc;
        int f = Recorder.Recorded;
        for (int q = 0; q < Recorder.Later.Count; q++)
            if (Recorder.Later[q].due <= f)
            {
                var act = Recorder.Later[q].act;
                Recorder.Later.RemoveAt(q--);
                Part("later", act);
            }
        int shown = -1;
        Part("spec_round", () => shown = sim.GetCurrentRound() + 1);
        bool RoundHit(int r, string key) => r > 0 && shown >= r && Recorder.RoundDone.Add(key);
        for (int k = 0; k < sc.towers.Count; k++)
        {
            var ts = sc.towers[k];
            int kk = k;
            if (ts.place_frame < 0 && RoundHit(ts.place_round, "p " + k))
                Part("place_round", () =>
                {
                    var model = Recorder.ModelFor(sim, ts.id);
                    var before = Recorder.TowerIds(sim);
                    var ok = Recorder.PlaceAt(sim, ts, model);
                    Recorder.Remember(sim, kk, before);
                    MelonLogger.Msg($"SimRecorder placed {ts.id} at {ts.x},{ts.y} round {ts.place_round} frame {f}: {ok}");
                    Recorder.Out?.WriteLine($"# place {kk} {f}");
                    Recorder.Out?.WriteLine($"# placed {ts.id} {f} {ok}");
                    if (Recorder.CheckedLine(sim, kk, ts, f, ok) is string cl) Recorder.Out?.WriteLine(cl);
                    if (!ok && ts.@checked) Recorder.Out?.WriteLine($"# refused {kk}");
                });
            for (int j = 0; j < ts.upgrades.Count; j++)
            {
                var u = ts.upgrades[j];
                bool now = u.round > 0 ? RoundHit(u.round, $"u {k} {j}") : (sc.spec_index && u.frame == f);
                if (!now) continue;
                Part("upgrade_spec", () =>
                {
                    var tw = Recorder.SpecTower(sim, kk);
                    if (tw == null) { MelonLogger.Msg($"SimRecorder upgrade spec {kk}: no tower"); return; }
                    int mi = Recorder.MainIndex(sim, tw);
                    var bridge = InGame.instance.bridge;
                    var before = tw.towerModel.name;
                    Il2CppSystem.Action<bool> cb = (Il2CppSystem.Action<bool>)(ok => MelonLogger.Msg($"SimRecorder upgrade callback {ok}"));
                    if (u.path == 3)
                    {
                        float cost = 0;
                        bool can = sim.towerManager.CanUpgradeTowerParagon(tw, bridge.GetInputId(), ref cost, 0);
                        MelonLogger.Msg($"SimRecorder paragon can {can} cost {cost}");
                        bridge.UpgradeTowerParagon(bridge.GetInputId(), tw.Id, 0, cb);
                    }
                    else bridge.UpgradeTower(bridge.GetInputId(), tw.Id, u.path, 0, cb);
                    if (!tw.IsDestroyed) Recorder.SetPoint(tw, ts, kk);
                    Recorder.Out?.WriteLine($"# upgrade {mi} {u.path} {f}");
                    MelonLogger.Msg($"SimRecorder upgrade spec {kk} (tower {mi}) path {u.path} at frame {f}: {before} -> {(tw.IsDestroyed ? "(gone)" : tw.towerModel.name)}");
                });
            }
            bool sellNow = ts.sell_round > 0 ? RoundHit(ts.sell_round, "s " + k) : (sc.spec_index && ts.sell_frame == f);
            if (sellNow)
                Part("sell_spec", () =>
                {
                    var tw = Recorder.SpecTower(sim, kk);
                    if (tw == null) { MelonLogger.Msg($"SimRecorder sell spec {kk}: no tower"); return; }
                    int mi = Recorder.MainIndex(sim, tw);
                    var bridge = InGame.instance.bridge;
                    var name = tw.towerModel.name;
                    double before = sim.GetCash(-1);
                    bridge.SellTower(bridge.GetInputId(), tw.Id);
                    MelonLogger.Msg($"SimRecorder sold spec {kk} (tower {mi}) {name} at frame {f}: cash {before} -> {sim.GetCash(-1)}");
                    Recorder.Out?.WriteLine($"# sell {mi} {f}");
                    Recorder.Out?.WriteLine($"# sold {mi} {name} {f} {tw.IsDestroyed}");
                });
            for (int j = 0; j < ts.abilities.Count; j++)
            {
                var a = ts.abilities[j];
                bool now = a.round > 0 ? RoundHit(a.round, $"a {k} {j}") : a.frame == f;
                if (!now) continue;
                Part("tower_ability", () =>
                {
                    var tw = Recorder.SpecTower(sim, kk);
                    if (tw == null) { MelonLogger.Msg($"SimRecorder ability spec {kk}: no tower"); return; }
                    int mi = Recorder.MainIndex(sim, tw);
                    var bridge = InGame.instance.bridge;
                    var alts = bridge.GetAllAbilities(bridge.GetInputId(), true);
                    int seen = 0;
                    for (int q = 0; q < alts.Count; q++)
                    {
                        var at = alts[q];
                        var ab = at?.ability;
                        if (ab == null || ab.tower == null || ab.tower.Id.Id != tw.Id.Id) continue;
                        var mname = at.model?.name ?? "?";
                        bool match = string.IsNullOrEmpty(a.name) ? seen++ == a.index : mname.Contains(a.name);
                        if (!match) continue;
                        if (a.target >= 0 || a.point.Count == 2)
                        {
                            // Targeted: the input-data action (UnityToSimulation.ApplyAbilityCustomInputData).
                            var data = new Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Abilities.CustomInputData();
                            int ti = -1;
                            if (a.target >= 0)
                            {
                                var tt = Recorder.SpecTower(sim, a.target);
                                if (tt == null)
                                {
                                    MelonLogger.Msg($"SimRecorder ability {mname} of spec {kk}: no target tower (spec {a.target})");
                                    Recorder.Out?.WriteLine($"# tability_missing {kk} {f} target {a.target}");
                                    return;
                                }
                                ti = Recorder.MainIndex(sim, tt);
                                data.objectIdValue = tt.Id;
                            }
                            float px = a.point.Count == 2 ? a.point[0] : 0f, py = a.point.Count == 2 ? a.point[1] : 0f;
                            if (a.point.Count == 2) data.vector2Value = new Il2CppAssets.Scripts.Simulation.SMath.Vector2(px, py);
                            {
                                // The UI's checks (AbilitySpec.ui).
                                var (valid, list) = Recorder.UiValidTargets(sim, ab, a.target >= 0 ? Recorder.SpecTower(sim, a.target) : null);
                                string place = "-";
                                if (a.target >= 0 && a.point.Count == 2)
                                    place = Recorder.UiCanDrop(Recorder.SpecTower(sim, a.target), px, py) ? "1" : "0";
                                Recorder.Out?.WriteLine($"# tabilityat_ui {mi} {mname.Replace(' ', '_')} {f} valid {valid} place {place} list {list}");
                                if (a.ui && (valid == "0" || place == "0"))
                                {
                                    Recorder.Out?.WriteLine($"# tabilityat_refused {mi} {mname.Replace(' ', '_')} {f}");
                                    MelonLogger.Msg($"SimRecorder targeted ability {mname} of spec {kk} at frame {f}: refused by the UI checks (valid {valid}, place {place})");
                                    return;
                                }
                            }
                            int uses = ab.activationsThisGame;
                            float cd = ab.CooldownRemaining;
                            bridge.ApplyAbilityCustomInputData(bridge.GetInputId(), tw.Id, ab.Id, data);
                            // (ActivateAbility is queued: the result is read a frame later.)
                            Recorder.Out?.WriteLine($"# tabilityat {mi} {mname.Replace(' ', '_')} {f} {ti} {Recorder.F(px)} {Recorder.F(py)} -");
                            int towerId = tw.Id.Id;
                            Recorder.Later.Add((f + 1, () =>
                            {
                                bool fired = ab.activationsThisGame > uses;
                                if (fired) Recorder.Out?.WriteLine($"AB {towerId} {mname}");
                                Recorder.Out?.WriteLine($"# tabilityat_result {mi} {mname.Replace(' ', '_')} {f} {(fired ? 1 : 0)} uses {uses} {ab.activationsThisGame} cooldown {Recorder.F(cd)} {Recorder.F(ab.CooldownRemaining)} at {Recorder.Recorded}");
                                MelonLogger.Msg($"SimRecorder targeted ability {mname} of spec {kk} (tower {mi}) at frame {f}, target spec {a.target} (tower {ti}) point {px},{py}: {(fired ? "activated" : "not activated")} by frame {Recorder.Recorded}; uses {uses} -> {ab.activationsThisGame}, cooldown {cd} -> {ab.CooldownRemaining}, active {ab.IsActive}");
                            }));
                            return;
                        }
                        bool ok = true;
                        if (a.force) ab.Activate(true);
                        else if (ab.IsReady(false) && ab.CanUseAbility()) ab.Activate(false);
                        else ok = false;
                        if (ok) Recorder.Out?.WriteLine($"AB {tw.Id.Id} {mname}");
                        Recorder.Out?.WriteLine($"# tability {mi} {mname.Replace(' ', '_')} {f} {(a.force ? 1 : 0)} {(ok ? 1 : 0)}");
                        MelonLogger.Msg($"SimRecorder ability {mname} of spec {kk} (tower {mi}) at frame {f} force {a.force}: {ok}");
                        return;
                    }
                    MelonLogger.Msg($"SimRecorder ability spec {kk}: no ability {(string.IsNullOrEmpty(a.name) ? "#" + a.index : a.name)}");
                    Recorder.Out?.WriteLine($"# tability_missing {kk} {f}");
                });
            }
        }
        for (int j = 0; j < sc.map_actions.Count; j++)
        {
            var ma = sc.map_actions[j];
            if (ma.frame != f) continue;
            Part("map_action", () => MapActions.Do(sim, ma, f));
        }
    }

    // Wind-carried bloons as the frame starts: "WC id offTrackCount x y distance" (written before
    // the frame's F line, so it belongs to the frame that F line opens).
    static void Prefix(Simulation __instance)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try
        {
            int rf = Recorder.Recorded;
            if (Recorder.Sc.proclist_from >= 0 && rf >= Recorder.Sc.proclist_from && rf <= Recorder.Sc.proclist_to)
            {
                var pl = __instance.process.list;
                for (int k = 0; k < pl.Count; k++)
                {
                    var o = pl[k];
                    if (o == null) { w.WriteLine($"PR {k} null"); continue; }
                    string tn = o.GetIl2CppType().Name;
                    w.WriteLine($"PR {k} {tn} {o.Id.Id} {o.IsDestroyed}");
                }
            }
            var bs = __instance.factory.GetFactory<Bloon>().up.list;
            for (int k = 0; k < bs.Count; k++)
            {
                var b = bs[k];
                if (b == null || b.IsDestroyed || b.offTrackCount <= 0) continue;
                var p = b.Position;
                w.WriteLine($"WC {b.Id.Id} {b.offTrackCount} {Recorder.F(p.X)} {Recorder.F(p.Y)} {Recorder.F(b.distanceTraveled)}");
            }
        }
        catch (Exception) { }
    }

    static void Postfix(Simulation __instance)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        Recorder.Recorded++;
        // Powers too: after their frame, through the bridge.
        foreach (var pw in Recorder.Sc.powers)
        {
            if (pw.frame != Recorder.Recorded) continue;
            var spec = pw;
            Part("power", () =>
            {
                var bridge = InGame.instance.bridge;
                var model = Il2CppAssets.Scripts.Unity.Game.instance.model.GetPowerWithId(spec.id);
                bridge.ActivatePower(bridge.GetInputId(), new UnityEngine.Vector2(spec.x, spec.y), model);
                MelonLogger.Msg($"SimRecorder power {spec.id} at {spec.x},{spec.y} frame {Recorder.Recorded}");
            });
        }
        // Geraldo's shop items: after their frame, through the bridge, from the placed Geraldo.
        foreach (var gi in Recorder.Sc.geraldo)
        {
            if (gi.frame != Recorder.Recorded) continue;
            var spec = gi;
            Part("geraldo", () =>
            {
                var bridge = InGame.instance.bridge;
                Il2CppAssets.Scripts.Models.GeraldoItems.GeraldoItemModel model = null;
                foreach (var m in Il2CppAssets.Scripts.Unity.Game.instance.model.geraldoItemModels)
                    if (m.name == spec.item) model = m;
                int gid = -1;
                var e = bridge.GetAllTowers().GetEnumerator().Cast<Il2CppSystem.Collections.IEnumerator>();
                while (e.MoveNext())
                {
                    var tts = e.Current.Cast<Il2CppAssets.Scripts.Unity.Bridge.TowerToSimulation>();
                    if (tts.tower != null && tts.tower.towerModel.baseId == "Geraldo") gid = tts.tower.Id.Id;
                }
                if (model == null || gid < 0) { MelonLogger.Msg($"SimRecorder geraldo: no item {spec.item} or no Geraldo"); return; }
                // (Its first argument is the player's input id: the action is sent as the player's.)
                bridge.PurchaseGeraldoItem(bridge.GetInputId(), new UnityEngine.Vector2(spec.x, spec.y), model);
                MelonLogger.Msg($"SimRecorder geraldo {spec.item} at {spec.x},{spec.y} frame {Recorder.Recorded}");
            });
        }
        // Abilities go off between frames, after the scenario's frame (the clone does the same).
        if (Recorder.Recorded == Recorder.Sc.ability)
            Part("ability", () =>
            {
                var bridge = InGame.instance.bridge;
                var alts = bridge.GetAllAbilities(bridge.GetInputId(), true);
                for (int k = 0; k < alts.Count; k++)
                {
                    if (!string.IsNullOrEmpty(Recorder.Sc.ability_only) && !alts[k].model.name.Contains(Recorder.Sc.ability_only)) continue;
                    alts[k].ability.Activate(true);
                    MelonLogger.Msg($"SimRecorder ability {alts[k].model.name} activated at frame {Recorder.Recorded}");
                }
            });
        if (Recorder.Sc.ability_auto)
            Part("ability_auto", () =>
            {
                var bridge = InGame.instance.bridge;
                var alts = bridge.GetAllAbilities(bridge.GetInputId(), true);
                for (int k = 0; k < alts.Count; k++)
                {
                    // (Each on its own: one ability that throws used to skip every one after it,
                    // every frame; logged once per ability model.)
                    var ab = alts[k]?.ability;
                    if (ab == null) continue;
                    try
                    {
                        if (!ab.IsReady(false) || !ab.CanUseAbility()) continue;
                        ab.Activate(false);
                        Recorder.Out.WriteLine($"AB {ab.tower?.Id.Id ?? -1} {alts[k].model?.name}");
                    }
                    catch (Exception e)
                    {
                        if (reported.Add("ability_auto " + alts[k].model?.name)) MelonLogger.Error($"SimRecorder ability_auto {alts[k].model?.name}: {e}");
                    }
                }
            });
        if (Recorder.Recorded == Recorder.Sc.paragon_investment_frame && Recorder.Sc.paragon_investment >= 0)
            Part("paragon_investment", () =>
            {
                var list = __instance.factory.GetFactory<Tower>().up.list;
                for (int j = 0; j < list.Count; j++)
                {
                    var tw = list[j];
                    if (tw == null || tw.IsDestroyed) continue;
                    Il2CppAssets.Scripts.Simulation.Towers.Behaviors.ParagonTower pt = null;
                    var tb = tw.towerBehaviors?.list;
                    for (int k = 0; tb != null && k < tb.Count && pt == null; k++)
                        pt = tb[k]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.ParagonTower>();
                    if (pt == null) continue;
                    var info = pt.investmentInfo;
                    info.totalInvestment = (float)Recorder.Sc.paragon_investment;
                    pt.investmentInfo = info;
                    pt.UpdateDegree();
                    MelonLogger.Msg($"SimRecorder paragon investment {info.totalInvestment} degree {pt.GetCurrentDegree()} at frame {Recorder.Recorded}");
                }
            });
        // Towers with a place_frame go in between frames, as the start's placement does.
        for (int k = 0; k < Recorder.Sc.towers.Count; k++)
            if (Recorder.Sc.towers[k].place_frame == Recorder.Recorded)
            {
                var ps = Recorder.Sc.towers[k];
                Part("place", () =>
                {
                    var model = Recorder.ModelFor(__instance, ps.id);
                    var before = Recorder.TowerIds(__instance);
                    var ok = Recorder.PlaceAt(__instance, ps, model);
                    int pk = Recorder.Sc.towers.IndexOf(ps);
                    Recorder.Remember(__instance, pk, before);
                    MelonLogger.Msg($"SimRecorder placed {ps.id} at {ps.x},{ps.y} frame {Recorder.Recorded}: {ok}");
                    Recorder.Out?.WriteLine($"# placed {ps.id} {Recorder.Recorded} {ok}");
                    if (Recorder.CheckedLine(__instance, pk, ps, Recorder.Recorded, ok) is string cl) Recorder.Out?.WriteLine(cl);
                    if (!ok && ps.@checked) Recorder.Out?.WriteLine($"# refused {pk}");
                });
            }
        // Upgrades go in between frames too, through the same call the upgrade buttons make.
        for (int k = 0; k < Recorder.Sc.towers.Count; k++)
            foreach (var u in Recorder.Sc.towers[k].upgrades)
                if (u.frame == Recorder.Recorded && u.round <= 0 && !Recorder.Sc.spec_index)
                {
                    int kk = k, path = u.path;
                    Part("upgrade", () =>
                    {
                        var bridge = InGame.instance.bridge;
                        var list = __instance.factory.GetFactory<Tower>().up.list;
                        int seen = 0;
                        for (int j = 0; j < list.Count; j++)
                        {
                            var tw = list[j];
                            if (tw == null || tw.IsDestroyed) continue;
                            if (seen++ != kk) continue;
                            var before = tw.towerModel.name;
                            Il2CppSystem.Action<bool> cb = (Il2CppSystem.Action<bool>)(ok => MelonLogger.Msg($"SimRecorder upgrade callback {ok}"));
                            if (path == 3)
                            {
                                // The paragon button: UnityToSimulation.UpgradeTowerParagon.
                                float cost = 0;
                                bool can = __instance.towerManager.CanUpgradeTowerParagon(tw, bridge.GetInputId(), ref cost, 0);
                                MelonLogger.Msg($"SimRecorder paragon can {can} cost {cost}");
                                bridge.UpgradeTowerParagon(bridge.GetInputId(), tw.Id, 0, cb);
                            }
                            else bridge.UpgradeTower(bridge.GetInputId(), tw.Id, path, 0, cb);
                            Recorder.SetPoint(tw, Recorder.Sc.towers[kk], kk);
                            MelonLogger.Msg($"SimRecorder upgrade tower {kk} path {path} at frame {Recorder.Recorded}: {before} -> {tw.towerModel.name} worth {tw.worth}");
                            break;
                        }
                    });
                }
        // Merges: BeastHandlerLeash.ApplyCustomInputData's Merge branch (@0x180cfa7d0) is
        // Contribute(the target's leash, this leash, towerModel / towerModelSecond).
        for (int k = 0; k < Recorder.Sc.towers.Count; k++)
            foreach (var m in Recorder.Sc.towers[k].merges)
                if (m.frame == Recorder.Recorded)
                {
                    int kk = k; var mm = m;
                    Part("merge", () =>
                    {
                        var list = __instance.factory.GetFactory<Tower>().up.list;
                        var mains = new List<Tower>();
                        for (int j = 0; j < list.Count; j++)
                        {
                            var tw = list[j];
                            if (tw == null || tw.IsDestroyed || tw.towerModel.isSubTower) continue;
                            mains.Add(tw);
                        }
                        Il2CppAssets.Scripts.Simulation.Towers.Behaviors.BeastHandlerLeash Leash(Tower tw)
                        {
                            var tb = tw.towerBehaviors?.list;
                            for (int q = 0; tb != null && q < tb.Count; q++)
                            {
                                var l = tb[q]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.BeastHandlerLeash>();
                                if (l != null) return l;
                            }
                            return null;
                        }
                        if (kk >= mains.Count || mm.into >= mains.Count) { MelonLogger.Msg($"SimRecorder merge {kk} -> {mm.into}: no tower"); return; }
                        var src = Leash(mains[kk]);
                        var dst = Leash(mains[mm.into]);
                        if (src == null || dst == null) { MelonLogger.Msg($"SimRecorder merge {kk} -> {mm.into}: no leash"); return; }
                        var lm = src.beastHandlerLeashModel;
                        var pm = mm.slot == 0 ? lm.towerModel : lm.towerModelSecond;
                        bool ok = dst.Contribute(src, pm);
                        MelonLogger.Msg($"SimRecorder merge {kk} slot {mm.slot} -> {mm.into} at frame {Recorder.Recorded}: {ok}");
                        Recorder.Out?.WriteLine($"# merged {kk} {mm.into} {mm.slot} {Recorder.Recorded} {ok}");
                    });
                }
        // Sells: the sell button's UnityToSimulation.SellTower (@0x181591b80 -> SellTower_Impl).
        for (int k = 0; k < Recorder.Sc.towers.Count; k++)
            if (Recorder.Sc.towers[k].sell_frame == Recorder.Recorded && !Recorder.Sc.spec_index)
            {
                int kk = k;
                Part("sell", () =>
                {
                    var list = __instance.factory.GetFactory<Tower>().up.list;
                    var mains = new List<Tower>();
                    for (int j = 0; j < list.Count; j++)
                    {
                        var tw = list[j];
                        if (tw == null || tw.IsDestroyed || tw.towerModel.isSubTower) continue;
                        mains.Add(tw);
                    }
                    if (kk >= mains.Count) { MelonLogger.Msg($"SimRecorder sell {kk}: no tower"); return; }
                    var bridge = InGame.instance.bridge;
                    var name = mains[kk].towerModel.name;
                    double before = __instance.GetCash(-1);
                    bridge.SellTower(bridge.GetInputId(), mains[kk].Id);
                    MelonLogger.Msg($"SimRecorder sold tower {kk} {name} at frame {Recorder.Recorded}: cash {before} -> {__instance.GetCash(-1)}");
                    Recorder.Out?.WriteLine($"# sold {kk} {name} {Recorder.Recorded} {mains[kk].IsDestroyed}");
                });
            }
        SpecActions(__instance);
        var sim = __instance;
        long t = -1, rt = -1; int round = -1; double cash = -1, lives = -1;
        Part("time", () => t = sim.time.elapsed);
        Part("roundTime", () => rt = sim.roundTime.elapsed);
        Part("round", () => round = sim.GetCurrentRound());
        Part("cash", () => cash = sim.GetCash(-1));
        // (Lives last: older readers take fields 1-4 only.)
        Part("lives", () => lives = sim.Health);
        w.WriteLine($"F {t} {rt} {round} {cash} {lives}");
        // Read-only: map areas whose state changed since the last frame: "AA index name active
        // blocker height firstpoint" (area count changes too: map logic / scripts toggling areas).
        Part("areas", () =>
        {
            var ars = sim.map.areas;
            int n = ars == null ? 0 : ars.Count;
            var cur = new System.Collections.Generic.List<string>(n);
            for (int k = 0; k < n; k++)
            {
                var a = ars[k];
                var am = a.areaModel;
                var pts = am?.polygon?.points;
                var line = $"{a.name} {a.isActive} {am?.isBlocker} {Recorder.F(am != null ? am.height : 0f)} {(pts != null && pts.Length > 0 ? Recorder.F(pts[0].x) + "," + Recorder.F(pts[0].y) : "")}";
                // (With areaprobe the whole outline, as "# areapts": a moving area's every frame.)
                if (Recorder.Sc != null && Recorder.Sc.areaprobe && pts != null)
                    for (int q = 1; q < pts.Length; q++) line += $" {Recorder.F(pts[q].x)},{Recorder.F(pts[q].y)}";
                cur.Add(line);
            }
            for (int k = 0; k < n; k++)
                if (k >= Recorder.LastAreas.Count || Recorder.LastAreas[k] != cur[k]) w.WriteLine($"AA {k} {cur[k]}");
            if (n != Recorder.LastAreas.Count) w.WriteLine($"AN {n}");
            Recorder.LastAreas = cur;
        });
        Part("bloons", () =>
        {
            var bs = sim.factory.GetFactory<Bloon>().up.list;
            for (int k = 0; k < bs.Count; k++)
            {
                var b = bs[k];
                if (b == null || b.IsDestroyed) continue;
                var p = b.Position;
                w.WriteLine($"B {b.Id.Id} {b.bloonModel.id} {Recorder.F(b.distanceTraveled)} {Recorder.F(p.X)} {Recorder.F(p.Y)} {b.health}");
                // Read-only: "BS id trackScale baseScale globalBloonScale Radius" (scenario "bloonscale").
                if (Recorder.Sc.bloonscale) w.WriteLine($"BS {b.Id.Id} {Recorder.F(b.trackScale)} {Recorder.F(b.baseScale)} {Recorder.F(b.globalBloonScale)} {Recorder.F(b.Radius)}");
                // Off its track (MoveWithWind / WindlashBehavior carries): "OT bloon offTrackCount".
                try { if (b.offTrackCount != 0) w.WriteLine($"OT {b.Id.Id} {b.offTrackCount}"); } catch (Exception) { }
                // Its offTrackCount when carried: "BO id count".
                if (b.offTrackCount > 0) w.WriteLine($"BO {b.Id.Id} {b.offTrackCount}");
                // Its Position.z when that isn't 0: "BZ id z".
                if (p.Z != 0f) w.WriteLine($"BZ {b.Id.Id} {Recorder.F(p.Z)}");
                // Its layerId and lineage: "BL id layer a,b,c".
                try
                {
                    var lin = new StringBuilder();
                    if (b.lineage != null) foreach (var x in b.lineage) lin.Append(x).Append(',');
                    w.WriteLine($"BL {b.Id.Id} {b.layerId} {lin}");
                }
                catch (Exception) { }
                // Its DamageOverTime behaviours in Bloon.bloonBehaviors order: "BD id index lastTick
                // model name" (index among all its behaviours).
                try
                {
                    var bbs = b.bloonBehaviors?.list;
                    for (int j = 0; bbs != null && j < bbs.Count; j++)
                    {
                        var dot = bbs[j]?.TryCast<Il2CppAssets.Scripts.Simulation.Bloons.Behaviors.DamageOverTime>();
                        if (dot == null) continue;
                        w.WriteLine($"BD {b.Id.Id} {j} {dot.lastTick} {dot.damageOverTimeModel?.name}");
                    }
                }
                catch (Exception) { }
            }
        });
        // Every stun-like mutator instance on each bloon that has one: "S bloon id:removeAt ..."
        // (TimedMutator order as in Mutable.mutators).
        Part("stuns", () =>
        {
            var bs = sim.factory.GetFactory<Bloon>().up.list;
            for (int k = 0; k < bs.Count; k++)
            {
                var b = bs[k];
                if (b == null || b.IsDestroyed || b.mutators == null) continue;
                var m = b.mutators;
                string line = $"S {b.Id.Id}";
                bool stun = false;
                for (int j = 0; j < m.Count; j++)
                {
                    var tm = m._items[j];
                    if (tm == null || tm.mutator == null) continue;
                    var id = tm.mutator.id ?? "?";
                    stun |= id.Contains("Stun") || id.Contains("SpiritOfTheForest");
                    line += $" {id}:{tm.removeAt}";
                }
                if (stun) w.WriteLine(line);
                // Every status on it (slows, freezes, camo / regrow / fortify removal, stuns, ...):
                // "BM bloon id:removeAt ..." in Mutable.mutators order, whenever it has any.
                if (m.Count > 0) w.WriteLine("BM" + line.Substring(1));
            }
        });
        if (Recorder.Sc.pmprobe) Part("pmtargets", () =>
        {
            foreach (var kv in sim.map.pathManager.targets)
            {
                var b = kv.Value.bloon;
                if (b == null) { w.WriteLine($"PMT {kv.Key} -1"); continue; }
                w.WriteLine($"PMT {kv.Key} {b.Id.Id} {Recorder.F(b.distanceTraveled)} {Recorder.F(b.PercThroughMap())}");
            }
        });
        // Each path's bloonsList (Path.Process adds them to its segments in this order).
        Part("paths", () =>
        {
            var paths = sim.map.pathManager.paths;
            for (int i = 0; i < paths.Count; i++)
            {
                var l = paths[i].bloonsList.list;
                var sb = new StringBuilder("L ").Append(i);
                for (int k = 0; k < l.Count; k++) sb.Append(' ').Append(l[k].Id.Id);
                w.WriteLine(sb.ToString());
                // Read-only, frames proclist_from..proclist_to: each path segment's bloons as filed:
                // "SG path segment id,id".
                int rf2 = Recorder.Recorded;
                if (Recorder.Sc.proclist_from >= 0 && rf2 >= Recorder.Sc.proclist_from && rf2 <= Recorder.Sc.proclist_to)
                {
                    var segs = paths[i].segments;
                    for (int k = 0; segs != null && k < segs.Length; k++)
                    {
                        var bl = segs[k].bloons;
                        if (bl == null || bl.Count == 0) continue;
                        var sg = new StringBuilder("SG ").Append(i).Append(' ').Append(k).Append(' ');
                        for (int q = 0; q < bl.Count; q++) sg.Append(q == 0 ? "" : ",").Append(bl[q].bloon == null ? -1 : bl[q].bloon.Id.Id).Append(":").Append(Recorder.F(bl[q].distance));
                        w.WriteLine(sg.ToString());
                    }
                }
            }
        });
        Part("weapons", () =>
        {
            // The player's InputManager cursor (FollowTouchSetting.Process reads it each frame:
            // cursorLocation while cursorActive and not ignoreCursor): "IN x y active ignore index".
            var ts = sim.factory.GetFactory<Tower>().up.list;
            // (By the first tower's owner, as FollowTouchSetting.Process asks.)
            for (int j = 0; j < ts.Count; j++)
            {
                var t0 = ts[j];
                if (t0 == null || t0.IsDestroyed) continue;
                if (sim.InputManagerExists(t0.owner))
                {
                    var im = sim.GetInputManager(t0.owner);
                    if (im != null)
                        w.WriteLine($"IN {Recorder.F(im.cursorLocation.x)} {Recorder.F(im.cursorLocation.y)} {(im.cursorActive ? 1 : 0)} {(im.ignoreCursor ? 1 : 0)} {t0.owner}");
                }
                break;
            }
            // Corvus's mana (CorvusManager, by the Corvus's owner): "CM owner availableMana
            // isAttunementActive isRecovering".
            for (int j = 0; j < ts.Count; j++)
            {
                var t0 = ts[j];
                if (t0 == null || t0.IsDestroyed || t0.towerModel?.baseId != "Corvus") continue;
                try
                {
                    var cm = sim.GetCorvusManager(t0.owner);
                    if (cm != null) w.WriteLine($"CM {t0.owner} {cm.availableMana} {(cm.isAttunementActive ? 1 : 0)} {(cm.isRecovering ? 1 : 0)}");
                }
                catch (Exception) { }
                break;
            }
            for (int j = 0; j < ts.Count; j++)
            {
                var t = ts[j];
                if (t == null || t.IsDestroyed || t.attackBehaviorsInDependants == null) continue;
                // Carrier planes' FighterMovement each frame: "FM tower x y rotX rotY targetX targetY timer flyover"
                // (transformPosition is where it was as its Process began).
                Il2CppAssets.Scripts.Simulation.Towers.Behaviors.FighterMovement fm = null;
                var ftb = t.towerBehaviors?.list;
                for (int k = 0; ftb != null && k < ftb.Count && fm == null; k++)
                {
                    var au = ftb[k]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.AirUnit>();
                    var mb = au?.modelBehaviors;
                    for (int q = 0; mb != null && q < mb.Count && fm == null; q++)
                        fm = mb[q]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.FighterMovement>();
                }
                // Each Attack's Target as the frame ends: "AT tower attack bloon(-1 none) valid"
                // (attacks in the tower's behaviour order).
                try
                {
                    int ak = 0;
                    for (int k = 0; ftb != null && k < ftb.Count; k++)
                    {
                        var at = ftb[k]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Attack>();
                        if (at == null) continue;
                        var atg = at.target;
                        var atb = atg._bloon;
                        w.WriteLine($"AT {t.Id.Id} {ak} {(atb == null ? -1 : atb.Id.Id)} {(atg.IsValid ? 1 : 0)}");
                        // "ATE tower attack x y z": the attack entity's TransformBehavior position
                        // (RotateToTarget.ApplyRotation's origin).
                        try
                        {
                            var etb = at.entity?.transformBehaviorCache;
                            if (etb != null) { var ep = etb.position; w.WriteLine($"ATE {t.Id.Id} {ak} {Recorder.F(ep.X)} {Recorder.F(ep.Y)} {Recorder.F(ep.Z)}"); }
                        }
                        catch (Exception) { }
                        // "ATR tower attack range model": Attack.range at run time (Attack.UpdateRange lets a
                        // behaviour override the model's) and the attack model's name.
                        try { w.WriteLine($"ATR {t.Id.Id} {ak} {Recorder.F(at.range)} {at.attackModel?.name}"); } catch (Exception) { }
                        // "ATP tower attack x y z offx offy offz": Target.Position and bloonTargetOffset.
                        if (atb != null)
                        {
                            try
                            {
                                var tp = atg.Position; var to = atg.bloonTargetOffset;
                                w.WriteLine($"ATP {t.Id.Id} {ak} {Recorder.F(tp.x)} {Recorder.F(tp.y)} {Recorder.F(tp.z)} {Recorder.F(to.x)} {Recorder.F(to.y)} {Recorder.F(to.z)}");
                            }
                            catch (Exception) { }
                        }
                        // Read-only: Attack.useOnTheMoveTargetting when set: "OM tower attack".
                        if (at.useOnTheMoveTargetting) w.WriteLine($"OM {t.Id.Id} {ak}");
                        // Read-only: GyrfalconPattern state: "GY tower attack timeOfNextIdleMove targetValid hoveredTower cooldownStartedAt".
                        var abs = at.attackBehaviors;
                        for (int q = 0; abs != null && q < abs.Count; q++)
                        {
                            var gp = abs[q]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.GyrfalconPattern>();
                            if (gp == null) continue;
                            var ct = gp.currentTarget;
                            w.WriteLine($"GY {t.Id.Id} {ak} {gp.timeOfNextIdleMove} {(ct.IsValid ? 1 : 0)} {(gp.hoveredTower == null ? -1 : gp.hoveredTower.Id.Id)} {gp.cooldownStartedAt}");
                        }
                        ak++;
                    }
                }
                catch (Exception) { }
                // Ace-style planes' PathMovement each frame (after it ran): "PM tower x y z rotation
                // scaleX scaleY scaleZ t onPath takingOff tt ttpf pitch lastBank tpf onTheMove"
                // (the AirUnit's TransformBehavior; FireFromAirUnit ejects from it).
                for (int k = 0; ftb != null && k < ftb.Count; k++)
                {
                    var au = ftb[k]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.AirUnit>();
                    var mb = au?.modelBehaviors;
                    for (int q = 0; mb != null && q < mb.Count; q++)
                    {
                        var pm = mb[q]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.PathMovement>();
                        var tr = au.transform;
                        if (pm == null || tr == null) continue;
                        var p = tr.position; var sc = tr.scale;
                        w.WriteLine($"PM {t.Id.Id} {Recorder.F(p.X)} {Recorder.F(p.Y)} {Recorder.F(p.Z)} {Recorder.F(tr.rotation.value)} {Recorder.F(sc.X)} {Recorder.F(sc.Y)} {Recorder.F(sc.Z)} {Recorder.F(pm.t)} {(pm.onPath ? 1 : 0)} {(pm.takingOff ? 1 : 0)} {Recorder.F(pm.tt)} {Recorder.F(pm.ttpf)} {Recorder.F(pm.pitch)} {Recorder.F(pm.lastBank)} {Recorder.F(pm.tpf)} {(pm.onTheMove ? 1 : 0)}");
                    }
                }
                // Magus Perfectus's graveyard each frame: "MG tower state availableMana"
                // (MagusPerfectusGraveyardStateManager.graveyardManaState, AvailableMana).
                for (int k = 0; ftb != null && k < ftb.Count; k++)
                {
                    var mg = ftb[k]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.MagusPerfectusGraveyardStateManager>();
                    if (mg == null) continue;
                    try { w.WriteLine($"MG {t.Id.Id} {mg.graveyardManaState} {mg.AvailableMana}"); } catch (Exception) { }
                }
                // Helis' HeliMovement each frame (after it ran): "HM tower x y z rotation velX velY
                // groupOffX groupOffY pathIndex" (heliTransformBehavior; its attacks shoot from it).
                for (int k = 0; ftb != null && k < ftb.Count; k++)
                {
                    var hm = ftb[k]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.HeliMovement>();
                    var au = ftb[k]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.AirUnit>();
                    var mb = au?.modelBehaviors;
                    for (int q = 0; hm == null && mb != null && q < mb.Count; q++)
                        hm = mb[q]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.HeliMovement>();
                    var tr = hm?.heliTransformBehavior;
                    if (hm == null || tr == null) continue;
                    var p = tr.position;
                    w.WriteLine($"HM {t.Id.Id} {Recorder.F(p.X)} {Recorder.F(p.Y)} {Recorder.F(p.Z)} {Recorder.F(tr.rotation.value)} {Recorder.F(hm.currentVelocity.x)} {Recorder.F(hm.currentVelocity.y)} {Recorder.F(hm.lastGroupOffset.x)} {Recorder.F(hm.lastGroupOffset.y)} {hm.pathIndex}");
                    break;
                }
                // Rosalia's RosaliaMovement each frame (after it ran): "RM tower x y z rotation velX velY
                // groupOffX groupOffY jumpState jumpStartedAt pursuit" (airUnitTransformBehavior; her
                // AttackAirUnit targets from it). (lastDestination / currentJumpDestination, Nullable<Vector2>,
                // read as garbage through the interop: not logged.)
                for (int k = 0; ftb != null && k < ftb.Count; k++)
                {
                    var rm = ftb[k]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.RosaliaMovement>();
                    var tr = rm?.airUnitTransformBehavior;
                    if (rm == null || tr == null) continue;
                    try
                    {
                        var p = tr.position;
                        w.WriteLine($"RM {t.Id.Id} {Recorder.F(p.X)} {Recorder.F(p.Y)} {Recorder.F(p.Z)} {Recorder.F(tr.rotation.value)} {Recorder.F(rm.currentVelocity.x)} {Recorder.F(rm.currentVelocity.y)} {Recorder.F(rm.groupOffset.x)} {Recorder.F(rm.groupOffset.y)} {(int)rm.currentJumpState} {rm.jumpStartedAt} {(rm.isPursuitEnabled ? 1 : 0)}");
                    }
                    catch (Exception) { }
                    break;
                }
                // Corvus's Spirit: "SM tower dirX dirY state speed accelerating nextIdleAt lastSearch
                // lastBloonValid paused targetBloon" (SpiritTowerMovement after it ran).
                for (int k = 0; ftb != null && k < ftb.Count; k++)
                {
                    var sm = ftb[k]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.SpiritTowerMovement>();
                    if (sm == null) continue;
                    try
                    {
                        w.WriteLine($"SM {t.Id.Id} {Recorder.F(sm.movementDirection.x)} {Recorder.F(sm.movementDirection.y)} {(int)sm.targetingState} {Recorder.F(sm.currentSpeedPerFrame)} {(sm.isAccelerating ? 1 : 0)} {sm.nextIdleMovementAt} {sm.lastTargetSearchElapsed} {sm.timeOfLastBloonTargetValid} {(sm.isPaused ? 1 : 0)} {(sm.currentTarget._bloon == null ? -1 : sm.currentTarget._bloon.Id.Id)}");
                    }
                    catch (Exception) { }
                    break;
                }
                if (fm != null)
                    w.WriteLine($"FM {t.Id.Id}{Recorder.F(fm.transformPosition.x)} {Recorder.F(fm.transformPosition.y)} {Recorder.F(fm.rotation.x)} {Recorder.F(fm.rotation.y)} {Recorder.F(fm.targetPosition.x)} {Recorder.F(fm.targetPosition.y)} {fm.timer} {(fm.flyoverEngaged ? 1 : 0)}");
                // "TD tower damageDealt cashEarned": what ParagonTower.GetTowerInvestment reads.
                try { w.WriteLine($"TD {t.Id.Id} {t.damageDealt} {Recorder.F((float)t.cashEarned)}"); } catch (Exception) { }
                int i = 0;
                var l = t.attackBehaviorsInDependants.list;
                for (int k = 0; k < l.Count; k++)
                {
                    var wp = l[k]?.TryCast<Weapon>();
                    if (wp == null) continue;
                    w.WriteLine($"W {t.Id.Id} {i++} {wp.lastEmission} {wp.animationStartedAt} {wp.rateFrames} {Recorder.F(wp.missedRate)} {Recorder.F(t.Rotation)} {Recorder.F(t.Position.X)} {Recorder.F(t.Position.Y)}");
                    // WN tower index weapon attack: each weapon slot's model names, once (maps the W
                    // indices to models, e.g. the Sun Temple's mutator-added attacks).
                    if (Recorder.weaponNamed.Add($"{t.Id.Id}:{i - 1}:{wp.weaponModel?.name}"))
                        w.WriteLine($"WN {t.Id.Id} {i - 1} {wp.weaponModel?.name ?? "-"} {wp.mainAttack?.attackModel?.name ?? "-"}");
                    // FilterTargetAngleFilter's inputs each frame: "FA tower weapon displayRotation towerZ
                    // timeOfLastTargetUpdate lastFireResult" (FilterEmission @0x180c76350 reads
                    // display.node.rotation and the 3D angle from Tower.Position to Bloon.Position).
                    if (wp.weaponBehaviors != null)
                    {
                        var fbl = wp.weaponBehaviors.list;
                        for (int q = 0; q < fbl.Count; q++)
                        {
                            var fa = fbl[q]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.FilterTargetAngleFilter>();
                            if (fa == null) continue;
                            var node = fa.display?.node;
                            string dr = node == null || node.rotation == null ? "none" : Recorder.F(node.rotation.value);
                            w.WriteLine($"FA {t.Id.Id} {i - 1} {dr} {Recorder.F(t.Position.Z)} {fa.timeOfLastTargetUpdate} {(fa.lastFireResult ? 1 : 0)}");
                            // "FG tower weapon names...": the filters its look is handed to
                            // (filterTargetAngleFilterBehaviors), by weapon model name, when it changes.
                            try
                            {
                                var g = fa.filterTargetAngleFilterBehaviors;
                                var sb = new System.Text.StringBuilder();
                                if (g != null) for (int z = 0; z < g.Count; z++) sb.Append(' ').Append(g[z]?.weapon?.weaponModel?.name ?? "?");
                                var fg = $"FG {t.Id.Id} {i - 1}{sb}";
                                if (Recorder.weaponNamed.Add(fg)) w.WriteLine(fg);
                            }
                            catch (Exception) { }
                        }
                    }
                    // Zoned<Bloon> (Vagrant's bloon zone) methods' addresses, once: "zone_methods IsInZone Process".
                    if (!ZoneProbe.Done && wp.weaponBehaviors != null)
                    {
                        var wbl = wp.weaponBehaviors.list;
                        for (int q = 0; q < wbl.Count; q++)
                        {
                            var vb = wbl[q]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.VagrantWeaponBehavior>();
                            if (vb == null || vb.bloonZone == null) continue;
                            ZoneProbe.Done = true;
                            IntPtr klass = Il2CppInterop.Runtime.IL2CPP.il2cpp_object_get_class(vb.bloonZone.Pointer);
                            long gbase = System.Diagnostics.Process.GetCurrentProcess().Modules.Cast<System.Diagnostics.ProcessModule>().First(x => x.ModuleName == "GameAssembly.dll").BaseAddress.ToInt64();
                            var sb2 = new StringBuilder("zone_methods");
                            foreach (var (mn, ac) in new[] { ("IsInZone", 2), ("IsInZone", 1), ("Process", 1), ("Filter", 1), ("GetRange", 0) })
                            {
                                IntPtr mi = Il2CppInterop.Runtime.IL2CPP.il2cpp_class_get_method_from_name(klass, mn, ac);
                                long fp = mi == IntPtr.Zero ? 0 : System.Runtime.InteropServices.Marshal.ReadIntPtr(mi).ToInt64();
                                sb2.Append($" {mn}/{ac}=0x{(fp == 0 ? 0 : fp - gbase + 0x180000000):x}");
                            }
                            w.WriteLine(sb2.ToString());
                        }
                    }
                }
                // Orbit state (Glaive Lord / Dominus): "O tower currentSpeed angle bloonInRange active".
                var tb = t.towerBehaviors?.list;
                if (tb != null)
                {
                    for (int k = 0; k < tb.Count; k++)
                    {
                        var ob = tb[k]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Orbit>();
                        if (ob == null) continue;
                        var bl = ob.bloonInRange;
                        // ... then the tower's Position and the bloon's (x y z each; the keep test is
                        // their 3D distance).
                        var tp = t.Position;
                        var bp = bl == null ? tp : bl.Position;
                        w.WriteLine($"O {t.Id.Id} {Recorder.F(ob.currentSpeed)} {Recorder.F(ob.angle)} {(bl == null ? -1 : bl.Id.Id)} {(ob.isActive ? 1 : 0)} {Recorder.F(tp.X)} {Recorder.F(tp.Y)} {Recorder.F(tp.Z)} {Recorder.F(bp.X)} {Recorder.F(bp.Y)} {Recorder.F(bp.Z)}");
                    }
                }
            }
        });
        // The WindlashBehavior factory (pool reuse keeps a stale interval): "WF freePtr
        // createdSinceLastFlush up:obj[x=destroyed],... pool:obj,..." when it has anything.
        Part("windlashfactory", () =>
        {
            var f = sim.factory.GetFactory<Il2CppAssets.Scripts.Simulation.Bloons.Behaviors.WindlashBehavior>();
            if (f == null) return;
            var up = f.up.list;
            int fp = f.freePtr;
            if (up.Count == 0 && fp == 0) return;
            var sb = new StringBuilder($"WF {fp} {f.createdSinceLastFlush} up:");
            for (int k = 0; k < up.Count; k++)
            {
                var q = up[k];
                sb.Append(q == null ? "null" : (q.IsDestroyed ? "x" : "") + q.Pointer.ToInt64().ToString("x")).Append(',');
            }
            sb.Append(" pool:");
            var pool = f.pool;
            for (int k = 0; pool != null && k < pool.Count; k++)
            {
                var q = pool[k];
                sb.Append(q == null ? "null" : q.Pointer.ToInt64().ToString("x")).Append(',');
            }
            w.WriteLine(sb.ToString());
        });
        // The bloon factory (its up list is the bloons' process order): "BF freePtr
        // createdSinceLastFlush id[x=destroyed]:obj,..." for scenarios with "bloonfactory": true.
        if (Recorder.Sc != null && Recorder.Sc.bloonfactory) Part("bloonfactory", () =>
        {
            var f = sim.factory.GetFactory<Il2CppAssets.Scripts.Simulation.Bloons.Bloon>();
            if (f == null) return;
            var up = f.up.list;
            var sb = new StringBuilder($"BF {f.freePtr} {f.createdSinceLastFlush} ");
            for (int k = 0; k < up.Count; k++)
            {
                var q = up[k];
                if (q == null) { sb.Append("null,"); continue; }
                sb.Append(q.IsDestroyed ? "x" : "").Append(q.Id.Id).Append(':').Append(q.Pointer.ToInt64().ToString("x")).Append(',');
            }
            w.WriteLine(sb.ToString());
        });
        Part("projectiles", () =>
        {
            var ps = sim.factory.GetFactory<Projectile>().up.list;
            // The factory list as it is, dead entries included (its flush order).
            var pl = new StringBuilder("PL");
            for (int k = 0; k < ps.Count; k++)
            {
                var q = ps[k];
                pl.Append(' ').Append(q == null ? "null" : (q.IsDestroyed ? "x" : "") + q.Id.Id);
            }
            w.WriteLine(pl.ToString());
            for (int k = 0; k < ps.Count; k++)
            {
                var pr = ps[k];
                if (pr == null || pr.IsDestroyed) continue;
                var p = pr.Position;
                var ef = pr.emittedFrom;
                w.WriteLine($"P {pr.Id.Id} {Recorder.F(p.X)} {Recorder.F(p.Y)} {Recorder.F(pr.pierce)} {Recorder.F(pr.EjectRotation)} {Recorder.F(ef.x)} {Recorder.F(ef.y)} {Recorder.F(ef.z)} {Recorder.F(p.Z)} {Recorder.F(pr.VsBlockerRadius)}");
                // Its Direction: "D projectile x y z".
                try { var dv = pr.Direction; if (dv != null) w.WriteLine($"D {pr.Id.Id} {Recorder.F(dv.X)} {Recorder.F(dv.Y)} {Recorder.F(dv.Z)}"); } catch (Exception) { }
                // A Lightning's state: "LG projectile hitTarget currentDelayFrames shared:a,b collided:c,d".
                try
                {
                    var pbs = pr.projectileBehaviors?.list;
                    for (int j = 0; pbs != null && j < pbs.Count; j++)
                    {
                        var lg = pbs[j]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Behaviors.Lightning>();
                        if (lg == null) continue;
                        var sh = new StringBuilder();
                        if (lg.sharedCollidedWith != null) foreach (var x in lg.sharedCollidedWith) sh.Append(x).Append(',');
                        var cw = new StringBuilder();
                        if (pr.collidedWith != null) foreach (var x in pr.collidedWith) cw.Append(x).Append(',');
                        w.WriteLine($"LG {pr.Id.Id} {(lg.hitTarget ? 1 : 0)} {lg.currentDelayFrames} shared:{sh} collided:{cw}");
                    }
                }
                catch (Exception) { }
                // Its Target: "PT projectile bloon(-1 none) valid".
                try
                {
                    var tg = pr.target;
                    var tb = tg._bloon;
                    w.WriteLine($"PT {pr.Id.Id} {(tb == null ? -1 : tb.Id.Id)} {(tg.IsValid ? 1 : 0)}");
                }
                catch (Exception) { }
                // Read-only: ArriveAtTarget state: "AA projectile targetPos.x targetPos.y arrivedAtTarget"
                // and the Target's bloon Position as this line is written.
                try
                {
                    var pbs = pr.projectileBehaviors?.list;
                    for (int j = 0; pbs != null && j < pbs.Count; j++)
                    {
                        var aa = pbs[j]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Behaviors.ArriveAtTarget>();
                        if (aa == null) continue;
                        var tp = aa.targetPos;
                        w.WriteLine($"AA {pr.Id.Id} {Recorder.F(tp.x)} {Recorder.F(tp.y)} {(aa.arrivedAtTarget ? 1 : 0)}");
                    }
                }
                catch (Exception) { }
            }
        });
    }
}

// Every draw from Simulation.syncedRandom: "R kind value" (kind d = NextDouble, n = Next(),
// m = Next(max), r = Next(min, max)), written before the frame's F line, in draw order.
static class SyncedRandomLog
{
    // Draws before the first frame from any BufferedRandom that isn't (yet) the Simulation's
    // syncedRandom (map setup): "RE kind value @callers" (recording map_bazaar_ninja_204_std: 8 draws
    // the clone doesn't make).
    internal static void Early(Il2CppNinjaKiwi.Common.BufferedRandom r, string what)
    {
        try
        {
            if (Recorder.Sc == null || Recorder.Recorded > 0 || IsSynced(r)) return;
            // Before the .rec opens (towers placed): kept, with the generator, until Flush.
            if (Recorder.Out == null)
            {
                Buffer.Add((r.Pointer, $"{what} @{HitStack.Callers()}"));
                if (Buffer.Count > 400) Buffer.RemoveAt(0);
                return;
            }
            Recorder.Out.WriteLine($"RE {what} @{HitStack.Callers()}");
        }
        catch (Exception) { }
    }

    static readonly List<(IntPtr, string)> Buffer = new List<(IntPtr, string)>();
    internal static void Reset() => Buffer.Clear();

    // "RES" for a buffered draw from the generator that is now Simulation.syncedRandom, "REU"
    // for unsyncedRandom, "RE" for any other.
    internal static void Flush(Simulation sim)
    {
        try
        {
            var sp = sim?.syncedRandom?.Pointer ?? IntPtr.Zero;
            var up = sim?.unsyncedRandom?.Pointer ?? IntPtr.Zero;
            foreach (var (ptr, line) in Buffer)
                Recorder.Out.WriteLine($"{(ptr == sp ? "RES" : ptr == up ? "REU" : "RE")} {line}");
        }
        catch (Exception) { }
        Buffer.Clear();
    }

    internal static bool IsSynced(Il2CppNinjaKiwi.Common.BufferedRandom r)
    {
        if (Recorder.Out == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return false;
        try
        {
            var sim = InGame.instance?.bridge?.Simulation;
            return sim != null && sim.syncedRandom != null && sim.syncedRandom.Pointer == r.Pointer;
        }
        catch (Exception) { return false; }
    }
}

[HarmonyPatch(typeof(Il2CppNinjaKiwi.Common.BufferedRandom), nameof(Il2CppNinjaKiwi.Common.BufferedRandom.NextDouble))]
static class SyncedNextDoublePatch
{
    static void Postfix(Il2CppNinjaKiwi.Common.BufferedRandom __instance, double __result)
    {
        if (!SyncedRandomLog.IsSynced(__instance)) { SyncedRandomLog.Early(__instance, "d " + __result.ToString("R", CultureInfo.InvariantCulture)); return; }
        var rs = Recorder.Sc?.rstack;
        var extra = rs != null && Recorder.Recorded >= rs[0] && Recorder.Recorded <= rs[1] ? " @" + HitStack.Callers() : "";
        Recorder.Out.WriteLine($"R d {__result.ToString("R", CultureInfo.InvariantCulture)}{extra}");
    }
}

[HarmonyPatch(typeof(Il2CppNinjaKiwi.Common.BufferedRandom), nameof(Il2CppNinjaKiwi.Common.BufferedRandom.Next), new Type[0])]
static class SyncedNextPatch
{
    static void Postfix(Il2CppNinjaKiwi.Common.BufferedRandom __instance, int __result)
    {
        if (SyncedRandomLog.IsSynced(__instance)) Recorder.Out.WriteLine($"R n {__result}");
        else SyncedRandomLog.Early(__instance, $"n {__result}");
    }
}

[HarmonyPatch(typeof(Il2CppNinjaKiwi.Common.BufferedRandom), nameof(Il2CppNinjaKiwi.Common.BufferedRandom.Next), new[] { typeof(int) })]
static class SyncedNextMaxPatch
{
    static void Postfix(Il2CppNinjaKiwi.Common.BufferedRandom __instance, int __0, int __result)
    {
        if (SyncedRandomLog.IsSynced(__instance)) Recorder.Out.WriteLine($"R m {__0} {__result}");
        else SyncedRandomLog.Early(__instance, $"m {__0} {__result}");
    }
}

[HarmonyPatch(typeof(Il2CppNinjaKiwi.Common.BufferedRandom), nameof(Il2CppNinjaKiwi.Common.BufferedRandom.Next), new[] { typeof(int), typeof(int) })]
static class SyncedNextRangePatch
{
    static void Postfix(Il2CppNinjaKiwi.Common.BufferedRandom __instance, int __0, int __1, int __result)
    {
        if (SyncedRandomLog.IsSynced(__instance)) Recorder.Out.WriteLine($"R r {__0} {__1} {__result}");
        else SyncedRandomLog.Early(__instance, $"r {__0} {__1} {__result}");
    }
}

// Every MoveWithWind step: "WM bloon model speedFrames x y" after it moves (twice in a frame would
// mean the step is redone).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Bloons.Behaviors.MoveWithWind), nameof(Il2CppAssets.Scripts.Simulation.Bloons.Behaviors.MoveWithWind.Process))]
static class MoveWithWindPatch
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Bloons.Behaviors.MoveWithWind __instance)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try
        {
            var b = __instance.bloon;
            if (b == null) return;
            var p = b.Position;
            w.WriteLine($"WM {b.Id.Id} {b.bloonModel.id} {Recorder.F(b.bloonModel.speedFrames)} {Recorder.F(p.X)} {Recorder.F(p.Y)}");
        }
        catch (Exception) { }
    }
}

// FactoryFactory.Flush: "FF force" when the simulation flushes its factories.
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Factory.FactoryFactory), "Flush")]
static class FactoryFlushProbe
{
    static void Prefix(bool __0)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try { w.WriteLine($"FF {(__0 ? 1 : 0)}"); } catch (Exception) { }
    }
}

// WindlashBehavior (Skywarden): Initialise doesn't reset interval, so a pooled behaviour object
// brings its old one. "WI object interval lifetime bloon" after Initialise, "WD object interval
// windActive bloon" before OnDestroy, "WS object interval bloon" before StartStage1.
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Bloons.Behaviors.WindlashBehavior), "Initialise")]
static class WindlashInitProbe
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Bloons.Behaviors.WindlashBehavior __instance)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try
        {
            var b = __instance.bloon;
            w.WriteLine($"WI {__instance.Pointer.ToInt64():x} {Recorder.F(__instance.interval)} {Recorder.F(__instance.lifetime)} {(b == null ? -1 : b.Id.Id)} {__instance.stage} {__instance.applyWind}");
        }
        catch (Exception) { }
    }
}

// (58.0 removed WindlashBehavior.OnDestroy and StartStage1 (AddWindMutator now): their WD / WS probes are gone.)

// TrackTargetAfterDelay.Initialise (Sniper Paragon shrapnel): "TI projectile emmisionIndex time"
// (the inputs of its System.Random seed).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Behaviors.TrackTargetAfterDelay), "Initialise")]
static class TrackTargetAfterDelayInitProbe
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Behaviors.TrackTargetAfterDelay __instance)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try
        {
            var pj = __instance.projectile;
            var sim = InGame.instance?.bridge?.Simulation;
            w.WriteLine($"TI {(pj == null ? -1 : pj.Id.Id)} {(pj == null ? -1 : pj.emmisionIndex)} {(sim == null ? -1 : sim.time.elapsed)} {(sim == null ? -1 : sim.roundTime.elapsed)}");
            if (pj != null) w.WriteLine($"TO {pj.Id.Id} {pj.Pointer.ToInt64():x}");
        }
        catch (Exception) { }
    }
}

// TrackTargetAfterDelay.GetNewTarget (Sniper Paragon shrapnel): "TG projectile roundTime target-after"
// (each Random draw's search, to count them per shot).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Behaviors.TrackTargetAfterDelay), "GetNewTarget")]
static class TrackTargetAfterDelayNewTargetProbe
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Behaviors.TrackTargetAfterDelay __instance)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try
        {
            var pj = __instance.projectile;
            var sim = InGame.instance?.bridge?.Simulation;
            var tb = pj?.target._bloon;
            w.WriteLine($"TG {(pj == null ? -1 : pj.Id.Id)} {(sim == null ? -1 : sim.roundTime.elapsed)} {(tb == null ? -1 : tb.Id.Id)}");
        }
        catch (Exception) { }
    }
}

// Pool probe: every projectile as it is made (Projectile.Initialise): "PO projectile object-pointer
// stale-emmisionIndex model-id" (the factory's allocation order, against the XO lines).
[HarmonyPatch(typeof(Projectile), "Initialise")]
static class ProjectileInitPoolProbe
{
    static void Postfix(Projectile __instance)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try { w.WriteLine($"PO {__instance.Id.Id} {__instance.Pointer.ToInt64():x} {__instance.emmisionIndex} {__instance.projectileModel?.id}"); } catch (Exception) { }
    }
}

// Every projectile-bloon collision as the CollisionChecker makes it: "H projectile bloon health-after
// pierce-after" (written before the frame's F line).
[HarmonyPatch(typeof(Projectile), nameof(Projectile.CollideBloon))]
static class CollideBloonPatch
{
    // Before it: "HP projectile bloon health-before model" (what the collision starts from).
    static void Prefix(Projectile __instance, Bloon __0)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames || __0 == null) return;
        try { w.WriteLine($"HP {__instance.Id.Id} {__0.Id.Id} {__0.health} {__0.bloonModel.id} {__instance.projectileModel?.id}"); } catch (Exception) { }
    }
    static void Postfix(Projectile __instance, Bloon __0)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try
        {
            w.WriteLine($"H {__instance.Id.Id} {(__0 == null ? -1 : __0.Id.Id)} {(__0 == null ? 0 : __0.health)} {Recorder.F(__instance.pierce)}");
            // The bloon's state: "HB bloon model destroyed".
            if (__0 != null) w.WriteLine($"HB {__0.Id.Id} {__0.bloonModel?.id} {__0.IsDestroyed} {Recorder.F(__0.Radius)}");
            // A projectile's first collisions (age 0-1): native callers ("HS projectile rva ...").
            if (__instance.Age <= 1 && HitStack.Count++ < 400) w.WriteLine("HS " + __instance.Id.Id + HitStack.Callers());
        }
        catch (Exception) { }
    }
}

// Weapon rate behaviours' GetRate, input and output ("Q kind in out"), written in call order before
// the frame's F line: BloonDistanceRateBonus (distance d = (in / out - 1) / (max x per / max)),
// Standoff and VagrantWeaponBehavior.
static class RateLog
{
    public static void Write(string kind, float rate, float result)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try { w.WriteLine($"Q {kind} {Recorder.F(rate)} {Recorder.F(result)}"); } catch (Exception) { }
    }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.BloonDistanceRateBonus), "GetRate")]
static class DistanceRatePatch
{
    static void Postfix(float __0, float __result) => RateLog.Write("dist", __0, __result);
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.Standoff), "GetRate")]
static class StandoffRatePatch
{
    static void Postfix(float __0, float __result) => RateLog.Write("standoff", __0, __result);
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.VagrantWeaponBehavior), "GetRate")]
static class VagrantRatePatch
{
    static void Postfix(float __0, float __result) => RateLog.Write("vagrant", __0, __result);
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.BloonsInRangeAttackSpeed), "GetRate")]
static class BloonsInRangeRatePatch
{
    static void Postfix(float __0, float __result) => RateLog.Write("inrange", __0, __result);
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.LeakDangerAttackSpeed), "GetRate")]
static class LeakDangerRatePatch
{
    static void Postfix(float __0, float __result) => RateLog.Write("leak", __0, __result);
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.LifeBasedAttackSpeed), "GetRate")]
static class LifeBasedRatePatch
{
    static void Postfix(float __0, float __result) => RateLog.Write("life", __0, __result);
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.TheBlazingSun), "GetRate")]
static class BlazingSunRatePatch
{
    static void Postfix(float __0, float __result) => RateLog.Write("sun", __0, __result);
}

// Bloon mutator bookkeeping ("M ..."), written before the frame's F line: each
// AddMutatorForNumLayers with the mutator's removeAt before and after, each charge depletion and
// each child copying its parent's mutators.
static class MutatorLog
{
    public static bool On => Recorder.Out != null && Recorder.Sc != null && Recorder.Recorded < Recorder.Sc.frames;
    public static int RemoveAt(Il2CppAssets.Scripts.Simulation.Bloons.Bloon b, string id)
    {
        try { var t = b.GetMutatorById(id); return t == null ? -1 : t.removeAt; } catch (Exception) { return -2; }
    }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Bloons.Bloon), "AddMutatorForNumLayers")]
static class AddMutatorLayersPatch
{
    static void Prefix(Il2CppAssets.Scripts.Simulation.Bloons.Bloon __instance, Il2CppAssets.Scripts.Simulation.Objects.BehaviorMutator __0, out int __state)
    {
        __state = -3;
        if (!MutatorLog.On || __0 == null) return;
        __state = MutatorLog.RemoveAt(__instance, __0.id);
    }
    static void Postfix(Il2CppAssets.Scripts.Simulation.Bloons.Bloon __instance, Il2CppAssets.Scripts.Simulation.Objects.BehaviorMutator __0, int __1, int __2, int __state)
    {
        if (!MutatorLog.On || __0 == null) return;
        try { Recorder.Out.WriteLine($"M add {__instance.Id.Id} {__0.id} time {__1} layers {__2} before {__state} after {MutatorLog.RemoveAt(__instance, __0.id)}"); } catch (Exception) { }
    }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Bloons.Bloon), "DepleteMutatorsForNumLayers")]
static class DepleteMutatorsPatch
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Bloons.Bloon __instance, int __0)
    {
        if (!MutatorLog.On) return;
        try { Recorder.Out.WriteLine($"M deplete {__instance.Id.Id} {__0}"); } catch (Exception) { }
    }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Bloons.Bloon), "CopyMutatorsFromBloon")]
static class CopyMutatorsPatch
{
    static void Postfix(Il2CppAssets.Scripts.Simulation.Bloons.Bloon __instance, Il2CppAssets.Scripts.Simulation.Bloons.Bloon __0)
    {
        if (!MutatorLog.On) return;
        try { Recorder.Out.WriteLine($"M copy {__instance.Id.Id} from {(__0 == null ? -1 : __0.Id.Id)}"); } catch (Exception) { }
    }
}

// Elite targeting's sort keys in the order LINQ asks for them (GetTargets' list order):
// "ES bloon key" (written before the frame's F line).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Behaviors.Attack.Behaviors.TargetEliteTargetting), "Sort")]
static class EliteSortPatch
{
    static void Postfix(Bloon __0, float __result)
    {
        if (Recorder.Out == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try { Recorder.Out.WriteLine($"ES {(__0 == null ? -1 : __0.Id.Id)} {Recorder.F(__result)}"); } catch (Exception) { }
    }
}

// Scenario seed: Simulation.Initialise(GameModel, bool) reads GameModel.randomSeed (+0x88) for its
// BufferedRandoms (VERIFIED-DECOMP @0x180b48de0).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Simulation), "Initialise")]
static class SeedPatch
{
    static void Prefix(Il2CppAssets.Scripts.Models.GameModel __0)
    {
        if (Recorder.Sc == null || Recorder.Sc.seed < 0 || __0 == null) return;
        try { __0.randomSeed = (int)Recorder.Sc.seed; } catch (Exception) { }
    }
}

// The bloon grid as CollisionChecker.Process finds it (before it runs), for frames listed in the
// scenario's gridlog: "GB bucket bloon ..." (written before the frame's F line).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Physics.CollisionChecker), "Process")]
static class GridLogPatch
{
    static void Prefix(Il2CppAssets.Scripts.Simulation.Physics.CollisionChecker __instance)
    {
        var w = Recorder.Out;
        if (w == null || Recorder.Sc == null || Recorder.Sc.gridlog == null) return;
        int f = Recorder.Recorded;
        if (f < Recorder.Sc.gridlog[0] || f > Recorder.Sc.gridlog[1]) return;
        try
        {
            var bb = __instance.BloonGrid.buckets;
            for (int k = 0; k < bb.Length; k++)
            {
                var bk = bb[k];
                if (bk == null || bk.collidables == null || bk.collidables.Count == 0) continue;
                var sb = new StringBuilder($"GB {k}");
                for (int j = 0; j < bk.collidables.Count; j++) sb.Append(' ').Append(bk.collidables[j].Id.Id);
                w.WriteLine(sb.ToString());
            }
        }
        catch (Exception) { }
    }
}

static class ZoneProbe { public static bool Done; }

static class HitStack
{
    public static int Count;
    [System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
    static extern IntPtr GetModuleHandleW(string name);
    public static unsafe string Callers()
    {
        long gbase = GetModuleHandleW("GameAssembly.dll").ToInt64();
        var sb = new StringBuilder();
        long* sp = stackalloc long[1];
        int n = 0;
        for (int i = 0; i < 4096 && n < 8; i++)
        {
            long v = sp[i], a = v - gbase;
            if (a < 0x1000 || a >= 0x3800000) continue;
            byte* c = (byte*)v;
            if (c[-5] == 0xE8 || c[-2] == 0xFF || c[-3] == 0xFF || c[-6] == 0xFF) { sb.Append(" 0x").Append((a + 0x180000000).ToString("x")); n++; }
        }
        return sb.ToString();
    }
}

// How projectiles end ("X how projectile age pierce"), written before the frame's
// F line: Expire (lifespan or an explicit expire), Exhausted (out of pierce), OnDestroy.
static class EndLog
{
    public static void Write(string how, Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Projectile p)
    {
        if (p == null || Recorder.Out == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try { Recorder.Out.WriteLine($"X {how} {p.Id.Id} {p.Age} {Recorder.F(p.pierce)}"); } catch (Exception) { }
        // Pool probe: "XO projectile object-pointer emmisionIndex" as it is destroyed (which object a
        // later projectile reuses, and the index it leaves there).
        if (how == "destroy") { try { Recorder.Out.WriteLine($"XO {p.Id.Id} {p.Pointer.ToInt64():x} {p.emmisionIndex}"); } catch (Exception) { } }
    }
}

// A line's list collisions (LineProjectileEmission.Emit -> Projectile.CollideBloons): "CB projectile
// count pierce src <class> skip n". The Ray of Doom passes OrderBy(GetInLine(...)).Skip(n), all lazy
// (enumerating it here would run it again), so only the Skip iterator's arguments are read.
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Projectile), "CollideBloons", new Type[] {
    typeof(Il2CppSystem.Collections.Generic.IEnumerable<Il2CppAssets.Scripts.Simulation.Bloons.Bloon>), typeof(int),
    typeof(Il2CppSystem.Collections.Generic.List<Il2CppAssets.Scripts.Simulation.SMath.Vector3>) })]
static class CollideBloonsPatch
{
    static void Prefix(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Projectile __instance,
        Il2CppSystem.Collections.Generic.IEnumerable<Il2CppAssets.Scripts.Simulation.Bloons.Bloon> __0, int __1)
    {
        if (__instance == null || Recorder.Out == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
        try
        {
            var l = __0?.TryCast<Il2CppSystem.Collections.Generic.List<Il2CppAssets.Scripts.Simulation.Bloons.Bloon>>();
            var sb = new StringBuilder($"CB {__instance.Id.Id} {__1} {Recorder.F(__instance.pierce)}");
            int skip = 0;
            if (l == null && __0 != null)
            {
                // Enumerable.Skip's iterator: read its source list and count without enumerating it.
                IntPtr obj = ((Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase)(object)__0).Pointer;
                // (Not started, state -2: its arguments are in <>3__source @0x30 and <>3__count @0x3c,
                // from the CBFIELDS dump of the object.)
                IntPtr src = System.Runtime.InteropServices.Marshal.ReadIntPtr(obj + 0x30);
                if (src != IntPtr.Zero) l = new Il2CppSystem.Collections.Generic.List<Il2CppAssets.Scripts.Simulation.Bloons.Bloon>(src);
                skip = System.Runtime.InteropServices.Marshal.ReadInt32(obj + 0x3c);
                string cls = src == IntPtr.Zero ? "" : System.Runtime.InteropServices.Marshal.PtrToStringAnsi(Il2CppInterop.Runtime.IL2CPP.il2cpp_class_get_name(Il2CppInterop.Runtime.IL2CPP.il2cpp_object_get_class(src)));
                if (src != IntPtr.Zero) sb.Append(" src ").Append(cls);
                // An OrderedEnumerable (OrderBy over GetInLine): enumerate it as CollideBloons will
                // (a fresh grid query and sort, nothing kept): "id:x,y" per bloon, before the skip.
                if (cls.StartsWith("OrderedEnumerable"))
                {
                    l = null;
                    var en = new Il2CppSystem.Collections.Generic.IEnumerable<Il2CppAssets.Scripts.Simulation.Bloons.Bloon>(src).GetEnumerator();
                    var it = en.Cast<Il2CppSystem.Collections.IEnumerator>();
                    var ids = new StringBuilder();
                    int guard = 0;
                    while (it.MoveNext() && guard++ < 256)
                    {
                        var b = en.Current;
                        if (b == null) { ids.Append(" -1"); continue; }
                        var pos = b.Position;
                        ids.Append(' ').Append(b.Id.Id).Append(':').Append(Recorder.F(pos.X)).Append(',').Append(Recorder.F(pos.Y));
                    }
                    sb.Append(" skip ").Append(System.Runtime.InteropServices.Marshal.ReadInt32(obj + 0x3c)).Append(" list").Append(ids);
                    Recorder.Out.WriteLine(sb.ToString());
                    return;
                }
            }
            sb.Append(" skip ").Append(skip);
            if (l == null) sb.Append(" ?");
            else for (int k = 0; k < l.Count; k++) sb.Append(' ').Append(l[k] == null ? -1 : l[k].Id.Id);
            Recorder.Out.WriteLine(sb.ToString());
        }
        catch (Exception e) { try { Recorder.Out.WriteLine("CBERR " + e.GetType().Name + " " + e.Message.Replace((char)10, (char)32)); } catch (Exception) { } }
    }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Projectile), "Expire")]
static class ExpirePatch { static void Prefix(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Projectile __instance) => EndLog.Write("expire", __instance); }

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Projectile), "Exhausted")]
static class ExhaustedPatch { static void Prefix(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Projectile __instance) => EndLog.Write("exhausted", __instance); }

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Projectile), "OnDestroy")]
static class ProjDestroyPatch
{
    [System.Runtime.InteropServices.DllImport("kernel32.dll")]
    static extern ushort RtlCaptureStackBackTrace(uint skip, uint count, IntPtr[] trace, IntPtr hash);
    [System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
    static extern IntPtr GetModuleHandleW(string name);
    static void Prefix(Il2CppAssets.Scripts.Simulation.Towers.Projectiles.Projectile __instance)
    {
        EndLog.Write("destroy", __instance);
        // A projectile destroyed with pierce left before its lifespan: its native callers as
        // GameAssembly RVAs ("XS projectile rva ...").
        try
        {
            if (__instance == null || Recorder.Out == null || Recorder.Sc == null || Recorder.Recorded >= Recorder.Sc.frames) return;
            if (__instance.pierce <= 0 || __instance.Age > 3) return;
            long gbase = GetModuleHandleW("GameAssembly.dll").ToInt64();
            var sb = new StringBuilder($"XS {__instance.Id.Id}");
            // Return addresses on the stack (words pointing just after a call into GameAssembly code).
            unsafe
            {
                long* sp = stackalloc long[1];
                for (int i = 0; i < 4096; i++)
                {
                    long v = sp[i], a = v - gbase;
                    if (a < 0x1000 || a >= 0x3800000) continue;
                    byte* c = (byte*)v;
                    if (c[-5] == 0xE8 || c[-2] == 0xFF || c[-3] == 0xFF || c[-6] == 0xFF)
                        sb.Append(" 0x").Append((a + 0x180000000).ToString("x"));
                }
            }
            Recorder.Out.WriteLine(sb.ToString());
        }
        catch (Exception) { }
    }
}


/// Walks two model graphs side by side (Il2CppInterop properties: fields) and writes where they differ.
static class ModelDiff
{
    static StreamWriter W;
    static HashSet<IntPtr> Seen;
    static string Tower;
    static readonly System.Reflection.BindingFlags BF = System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.Public;
    static readonly Dictionary<Type, System.Reflection.PropertyInfo[]> Props = new();

    public static void Dump(Il2CppAssets.Scripts.Models.GameModel baseM, Il2CppAssets.Scripts.Models.GameModel mod, string path)
    {
        using (W = new StreamWriter(path, false, new UTF8Encoding(false)))
        {
            var byName = new Dictionary<string, Il2CppAssets.Scripts.Models.Towers.TowerModel>();
            foreach (var t in baseM.towers) if (t != null) byName[t.name] = t;
            W.WriteLine($"# towers base {baseM.towers.Length} modded {mod.towers.Length}");
            foreach (var t in mod.towers)
            {
                if (t == null) continue;
                Tower = t.name;
                if (!byName.TryGetValue(t.name, out var b)) { W.WriteLine($"MN	{t.name}"); continue; }
                Seen = new HashSet<IntPtr>();
                Walk(b, t, "", 0);
            }
            foreach (var key in new[] { "upgrades" })
            {
                Tower = "#upgrades";
                Seen = new HashSet<IntPtr>();
                for (int i = 0; i < Math.Min(baseM.upgrades.Length, mod.upgrades.Length); i++)
                    Walk(baseM.upgrades[i], mod.upgrades[i], "/" + baseM.upgrades[i].name, 0);
            }
        }
    }

    public static void DumpPairs(List<(Il2CppAssets.Scripts.Models.Towers.TowerModel, Il2CppAssets.Scripts.Models.Towers.TowerModel)> pairs, string path)
    {
        using (W = new StreamWriter(path, false, new UTF8Encoding(false)))
        {
            foreach (var (a, b) in pairs)
            {
                Tower = b.name;
                Seen = new HashSet<IntPtr>();
                W.WriteLine($"# placed {b.name} same-object {(a != null && a.Pointer == b.Pointer)}");
                if (a != null) Walk(a, b, "", 0);
            }
        }
    }

    static string Str(object o) => o switch
    {
        null => "null",
        float f => f.ToString("R", System.Globalization.CultureInfo.InvariantCulture),
        double d => d.ToString("R", System.Globalization.CultureInfo.InvariantCulture),
        string str => "\"" + str.Replace("\n", "\n") + "\"",
        _ => Convert.ToString(o, System.Globalization.CultureInfo.InvariantCulture)
    };

    static readonly Dictionary<string, Type> Managed = new();
    /// The Il2CppInterop wrapper of an object's runtime il2cpp class (array elements come typed as
    /// their declared base, Model).
    static object Down(object o)
    {
        if (o is not Il2CppSystem.Object io) return o;
        try
        {
            var cls = io.GetIl2CppType();
            var full = cls.FullName;
            if (!Managed.TryGetValue(full, out var t))
            {
                t = null;
                foreach (var asm in AppDomain.CurrentDomain.GetAssemblies())
                {
                    t = asm.GetType("Il2Cpp" + full, false) ?? asm.GetType(full, false);
                    if (t != null) break;
                }
                Managed[full] = t;
            }
            if (t == null || t == o.GetType() || !typeof(Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase).IsAssignableFrom(t)) return o;
            return Activator.CreateInstance(t, io.Pointer);
        }
        catch { return o; }
    }

    /// Every field of an object only the modded model has: "MF tower path value".
    static void Full(object a, string path, int depth)
    {
        if (depth > 40 || a == null) { if (a == null) W.WriteLine($"MF	{Tower}	{path}	null"); return; }
        var ta = a.GetType();
        if (ta.IsPrimitive || a is string || ta.IsEnum || a is Il2CppSystem.String) { W.WriteLine($"MF	{Tower}	{path}	{Str(a is Il2CppSystem.String ? a.ToString() : a)}"); return; }
        if (a is not Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase) { W.WriteLine($"MF	{Tower}	{path}	{Str(a)}"); return; }
        a = Down(a); ta = a.GetType();
        var oa = (Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase)a;
        if (!Seen.Add(oa.Pointer)) return;
        if (a is Il2CppAssets.Scripts.Models.Model mm) W.WriteLine($"MF	{Tower}	{path}/$type	{mm.GetIl2CppType().Name}");
        var countP = ta.GetProperty("Length", BF) ?? ta.GetProperty("Count", BF);
        var itemP = ta.GetProperty("Item", BF);
        if (countP != null && itemP != null && itemP.GetIndexParameters().Length == 1 && itemP.GetIndexParameters()[0].ParameterType == typeof(int))
        {
            int n = Convert.ToInt32(countP.GetValue(a));
            W.WriteLine($"MF	{Tower}	{path}/$count	{n}");
            for (int i = 0; i < n; i++) Full(itemP.GetValue(a, new object[] { i }), path + "[" + i + "]", depth + 1);
            return;
        }
        if (!Props.TryGetValue(ta, out var ps))
        {
            var list = new List<System.Reflection.PropertyInfo>();
            foreach (var p in ta.GetProperties(BF))
            {
                if (p.GetIndexParameters().Length != 0 || !p.CanRead || !p.CanWrite) continue;
                if (p.DeclaringType == typeof(Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase) || p.Name == "Pointer" || p.Name == "WasCollected" || p.Name == "ObjectClass") continue;
                list.Add(p);
            }
            ps = list.ToArray();
            Props[ta] = ps;
        }
        foreach (var p in ps)
        {
            if (p.Name == "childDependants" || p.Name == "parentModel") continue;
            object va;
            try { va = p.GetValue(a); } catch { continue; }
            Full(va, path + "/" + p.Name, depth + 1);
        }
    }

    static void Walk(object a, object b, string path, int depth)
    {
        if (depth > 40) return;
        if (a == null || b == null)
        {
            if ((a == null) != (b == null)) W.WriteLine($"MD	{Tower}	{path}	{(a == null ? "null" : "obj")}	{(b == null ? "null" : "obj")}");
            return;
        }
        var ta = a.GetType();
        if (ta.IsPrimitive || a is string || ta.IsEnum)
        {
            if (!Equals(a, b)) W.WriteLine($"MD	{Tower}	{path}	{Str(a)}	{Str(b)}");
            return;
        }
        if (a is Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase)
        {
            a = Down(a); b = Down(b); ta = a.GetType();
            var pb = ((Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase)b).Pointer;
            if (!Seen.Add(pb)) return;
            if (a is Il2CppSystem.String) { var sa = a.ToString(); var sb = b.ToString(); if (sa != sb) W.WriteLine($"MD	{Tower}	{path}	{Str(sa)}	{Str(sb)}"); return; }
            // Arrays / lists: by index.
            var countP = ta.GetProperty("Length", BF) ?? ta.GetProperty("Count", BF);
            var itemP = ta.GetProperty("Item", BF);
            if (countP != null && itemP != null && itemP.GetIndexParameters().Length == 1 && itemP.GetIndexParameters()[0].ParameterType == typeof(int))
            {
                int na = Convert.ToInt32(countP.GetValue(a)), nb = Convert.ToInt32(countP.GetValue(b));
                if (na != nb) W.WriteLine($"MS	{Tower}	{path}	{na}	{nb}");
                for (int i = 0; i < Math.Min(na, nb); i++)
                {
                    object ea = itemP.GetValue(a, new object[] { i }), eb = itemP.GetValue(b, new object[] { i });
                    // (Behaviour lists: name each by its type so inserted ones show up.)
                    Walk(ea, eb, path + "[" + i + (ea is Il2CppAssets.Scripts.Models.Model ma ? ":" + ma.GetIl2CppType().Name : "") + "]", depth + 1);
                }
                for (int i = na; i < nb; i++)
                {
                    var eb = itemP.GetValue(b, new object[] { i });
                    var ip = path + "[" + i + (eb is Il2CppAssets.Scripts.Models.Model mb0 ? ":" + mb0.GetIl2CppType().Name : "") + "]";
                    W.WriteLine($"MA	{Tower}	{ip}	{(eb is Il2CppAssets.Scripts.Models.Model mb ? mb.GetIl2CppType().Name + " " + mb.name : Str(eb))}");
                    Full(eb, ip, depth + 1);
                }
                return;
            }
            if (!Props.TryGetValue(ta, out var ps))
            {
                var list = new List<System.Reflection.PropertyInfo>();
                foreach (var p in ta.GetProperties(BF))
                {
                    if (p.GetIndexParameters().Length != 0 || !p.CanRead || !p.CanWrite) continue;
                    if (p.DeclaringType == typeof(Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase) || p.Name == "Pointer" || p.Name == "WasCollected" || p.Name == "ObjectClass") continue;
                    list.Add(p);
                }
                ps = list.ToArray();
                Props[ta] = ps;
            }
            foreach (var p in ps)
            {
                if (p.Name == "childDependants" || p.Name == "parentModel") continue;
                object va, vb;
                try { va = p.GetValue(a); vb = p.GetValue(b); } catch { continue; }
                Walk(va, vb, path + "/" + p.Name, depth + 1);
            }
            return;
        }
        if (!Equals(a, b)) W.WriteLine($"MD	{Tower}	{path}	{Str(a)}	{Str(b)}");
    }
}

/// With `mk`: InGame.ActiveKnowledge set to a new ActiveKnowledge holding the owner's acquired masks
/// (every item: ffffffff,3fffffff,3fffff,1fffff,1fff,7fff as recorded with Knowledge on), whatever
/// the profile's on / off switch; the profile itself is never touched.
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Models.Profile.ProfileModel), nameof(Il2CppAssets.Scripts.Models.Profile.ProfileModel.ActiveKnowledge), MethodType.Getter)]
static class ActiveKnowledgePatch
{
    static void Postfix(ref Il2CppAssets.Scripts.Data.Knowledge.ActiveKnowledge __result)
    {
        var value = __result;
        if (Recorder.Sc == null || !Recorder.Sc.mk || !Recorder.MkArmed || value == null) return;
        var ak = new Il2CppAssets.Scripts.Data.Knowledge.ActiveKnowledge();
        var m = new ulong[] { 0xffffffff, 0x3fffffff, 0x3fffff, 0x1fffff, 0x1fff, 0x7fff };
        if (!string.IsNullOrEmpty(Recorder.Sc.mk_masks))
            m = System.Array.ConvertAll(Recorder.Sc.mk_masks.Split(','), x => System.Convert.ToUInt64(x.Trim(), 16));
        ak.masks = new Il2CppInterop.Runtime.InteropTypes.Arrays.Il2CppStructArray<ulong>(m);
        if (value != null) ak.version = value.version;
        __result = ak;
        MelonLoader.MelonLogger.Msg("SimRecorder: ActiveKnowledge replaced (mk) " + ak.masks.Length);
    }
}

/// While recording, the player's own input can't add towers: hotkeys read as not pressed and the
/// shop's placement mode doesn't start (stray keys from typing elsewhere placed Boomerangs mid-run;
/// the recorder places through the simulation's InputManager.CreateTowerAt, untouched).
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Unity.UI_New.InGame.InputManager), nameof(Il2CppAssets.Scripts.Unity.UI_New.InGame.InputManager.EnterPlacementMode))]
static class NoPlayerPlacementPatch
{
    static bool Prefix() => Recorder.Out == null;
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Unity.UI_New.InGame.Hotkeys), nameof(Il2CppAssets.Scripts.Unity.UI_New.InGame.Hotkeys.IsHotkeyPressed))]
static class NoHotkeyPressedPatch
{
    static bool Prefix(ref bool __result) { if (Recorder.Out == null) return true; __result = false; return false; }
}

[HarmonyPatch(typeof(Il2CppAssets.Scripts.Unity.UI_New.InGame.Hotkeys), nameof(Il2CppAssets.Scripts.Unity.UI_New.InGame.Hotkeys.IsHotkeyDown))]
static class NoHotkeyDownPatch
{
    static bool Prefix(ref bool __result) { if (Recorder.Out == null) return true; __result = false; return false; }
}


/// Scenario.map_actions (see MapActionSpec).
static class MapActions
{
    static string F(float v) => Recorder.F(v);
    static string N(string s) => string.IsNullOrEmpty(s) ? "-" : s.Replace(' ', '_');

    /// A spec name matches a model's name as listed ("RemoveableModel_CrackedRemovableRock"), without
    /// its "<Type>Model_" prefix ("CrackedRemovableRock"), or a gizmo's area name ("PowerCoreArea").
    static bool Is(string modelName, string want, string area = null)
    {
        if (string.IsNullOrEmpty(want)) return false;
        if (modelName == want || N(modelName) == N(want) || (area != null && (area == want || N(area) == N(want)))) return true;
        if (modelName == null) return false;
        int u = modelName.IndexOf("Model_", StringComparison.Ordinal);
        return u >= 0 && N(modelName.Substring(u + 6)) == N(want);
    }

    /// Every OnClickHandler, inactive ones too (an inactive GameObject can't be tapped: Scrapyard's
    /// crusher is off until MapEventCrusherCooldown's SimTimeElapsed 60 s of round time turns it on).
    static IEnumerable<Il2CppAssets.Scripts.Unity.Map.Effects.InteractableClick> Clicks() =>
        UnityEngine.Resources.FindObjectsOfTypeAll<Il2CppAssets.Scripts.Unity.Map.Effects.InteractableClick>().Where(c => c != null && c.gameObject.scene.IsValid());

    static IEnumerable<Il2Cpp.OnClickHandler> Handlers() =>
        UnityEngine.Resources.FindObjectsOfTypeAll<Il2Cpp.OnClickHandler>().Where(h => h != null && h.gameObject.scene.IsValid());

    /// "# mapitem click <name> clicks C locked L" per OnClickHandler, "# mapitem seq <name> <n>" per
    /// InteractableClickSequence, "# mapitem removeable i <name> cost C x y active A", "# mapitem regen
    /// i <name> x y active A", "# mapitem gizmo i <name> area <areaName> cost C".
    internal static void List(Simulation sim, List<string> outLines)
    {
        foreach (var h in Handlers())
            outLines.Add($"# mapitem click {N(h.gameObject.name)} clicks {h.clicksBeforeActivate} locked {(h.locked ? 1 : 0)} active {(h.isActiveAndEnabled ? 1 : 0)}");
        foreach (var ic in Clicks())
            outLines.Add($"# mapitem iclick {N(ic.gameObject.name)} handler {N(ic.onClickHandler?.gameObject.name)} clicks {ic.onClickHandler?.clicksBeforeActivate ?? -1} active {(ic.onClickHandler != null && ic.onClickHandler.isActiveAndEnabled ? 1 : 0)}");
        foreach (var q in UnityEngine.Object.FindObjectsOfType<Il2CppAssets.Scripts.Unity.Map.Effects.InteractableClickSequence>())
            outLines.Add($"# mapitem seq {N(q.gameObject.name)} {q.sequence?.Length ?? 0} sync {(q.syncToSimulation ? 1 : 0)}");
        var mm = sim.model.map;
        if (mm.removeables != null)
            for (int i = 0; i < mm.removeables.Length; i++)
            {
                var r = mm.removeables[i];
                outLines.Add($"# mapitem removeable {i} {N(r.name)} cost {r.removealCost} {F(r.position.x)} {F(r.position.y)} z {F(r.position.z)} active {(r.isActive ? 1 : 0)}");
            }
        if (mm.regenRemovables != null)
            for (int i = 0; i < mm.regenRemovables.Length; i++)
            {
                var r = mm.regenRemovables[i];
                outLines.Add($"# mapitem regen {i} {N(r.name)} {F(r.position.x)} {F(r.position.y)} z {F(r.position.z)} active {(r.isActive ? 1 : 0)}");
            }
        var gz = sim.map.gizmos;
        if (gz != null)
            for (int i = 0; i < gz.Count; i++)
            {
                var g = gz[i];
                outLines.Add($"# mapitem gizmo {i} {N(g.gizmoModel?.name)} area {N(g.gizmoModel?.areaName)} cost {g.GetActivateCost()}");
            }
    }

    /// Points to click for a removeable / regen: inside its linked areas (Map.GetAreasLinkedToRemovable
    /// @0x181297c90 matches RemoveableModel.ids, RegenRemovableModel.areaId, to Area.areaModel.id), the
    /// polygon's vertex mean first, then the bounds centre, then each vertex pulled 25% / 50% inward;
    /// last the model position on the ground (y - z / tan 60). Regens and scene-made removeables carry
    /// position 0,0, so the area is what the player taps.
    static List<(float x, float y)> BuyPoints(Simulation sim, IEnumerable<int> ids, Il2CppAssets.Scripts.Simulation.SMath.Vector3 p)
    {
        var pts = new List<(float, float)>();
        var want = new HashSet<int>(ids);
        var areas = sim.map.areas;
        if (areas != null && want.Count > 0)
            for (int i = 0; i < areas.Count; i++)
            {
                var am = areas[i]?.areaModel;
                var poly = am?.polygon;
                if (poly == null || !want.Contains(am.id.Id)) continue;
                var v = poly.points;
                if (v == null || v.Length == 0) continue;
                float mx = 0, my = 0;
                for (int k = 0; k < v.Length; k++) { mx += v[k].x; my += v[k].y; }
                mx /= v.Length; my /= v.Length;
                var cands = new List<(float, float)> { (mx, my), ((poly.boundsMin.x + poly.boundsMax.x) / 2, (poly.boundsMin.y + poly.boundsMax.y) / 2) };
                foreach (var t in new[] { 0.25f, 0.5f })
                    for (int k = 0; k < v.Length; k++) cands.Add((v[k].x + (mx - v[k].x) * t, v[k].y + (my - v[k].y) * t));
                foreach (var c in cands)
                    if (am.IsPointInside(new Il2CppAssets.Scripts.Simulation.SMath.Vector2(c.Item1, c.Item2))) pts.Add(c);
            }
        pts.Add((p.x, p.y - p.z / 1.7320509f));
        return pts;
    }

    // A buy whose target can't be selected yet (inactive, e.g. Castle Revenge's engine until its 75 s
    // cooldown, or a removeable a click sequence reveals) is retried every frame for up to this many.
    const int BuyWaitFrames = 7200;

    internal static void Do(Simulation sim, MapActionSpec a, int f) => Do(sim, a, f, f);

    static string PathOf(Transform t)
    {
        var s = t.gameObject.name;
        for (var p = t.parent; p != null; p = p.parent) s = p.gameObject.name + "/" + s;
        return s.Replace(' ', '_');
    }

    /// Every active Button: "# button frame interactable path x y w h" (its screen rect).
    static void ListButtons(int f)
    {
        var corners = new Il2CppInterop.Runtime.InteropTypes.Arrays.Il2CppStructArray<Vector3>(4);
        foreach (var x in UnityEngine.Object.FindObjectsOfType<UnityEngine.UI.Button>())
        {
            if (!x.gameObject.activeInHierarchy) continue;
            float rx = 0, ry = 0, rw = 0, rh = 0;
            var rt = x.GetComponent<RectTransform>();
            if (rt != null)
            {
                rt.GetWorldCorners(corners);
                var cv = x.GetComponentInParent<Canvas>();
                var cam = cv == null || cv.renderMode == RenderMode.ScreenSpaceOverlay ? null : cv.worldCamera;
                var a0 = RectTransformUtility.WorldToScreenPoint(cam, corners[0]);
                var a2 = RectTransformUtility.WorldToScreenPoint(cam, corners[2]);
                rx = a0.x; ry = a0.y; rw = a2.x - a0.x; rh = a2.y - a0.y;
            }
            Recorder.Out?.WriteLine($"# button {f} {(x.interactable ? 1 : 0)} {PathOf(x.transform)} {rx:0} {ry:0} {rw:0} {rh:0}");
        }
    }

    /// kind "theme" / "sell": the `index`-th live tower whose TowerModel.baseId is `name` (factory
    /// order). "theme": its TSM theme button, as TSMThemeSmallUpgradeable.OnButtonPress
    /// (@0x180eebf70) sends it: UnityToSimulation.PerformTsmThemeAction(inputId, towerId, buttonId,
    /// TSMInfoModel{int1 = inputId}) (queued; _Impl @0x1807e0ec0 acts only when Tower.owner ==
    /// inputId, then Tower.OnTsmThemeAction -> HasUpgradeableProjectiles.OnTsmThemeAction). Writes
    /// "# maptheme <name> <index> <frame> - owner <o> input <i> count <upgradeCount> active <0/1>",
    /// then a frame later "# maptheme_result <name> <index> <frame> <ok> cash <c0> <c1> count <n0>
    /// <n1> model <active projectile id> at <frame>". "sell": its sell button, InGame.SellTower
    /// (@0x180ddea10: nothing for blockSelling, else UnityToSimulation.SellTower). Writes "# mapsell
    /// <name> <index> <frame> - block <0/1>", then "# mapsell_result <name> <index> <frame> <sold>
    /// cash <c0> <c1> at <frame>".
    static void TowerAction(Simulation sim, MapActionSpec a, int f, int input, double cash0)
    {
        var list = sim.factory.GetFactory<Tower>().up.list;
        Tower tw = null;
        int seen = 0;
        for (int j = 0; j < list.Count; j++)
        {
            var x = list[j];
            if (x == null || x.IsDestroyed || x.towerModel == null || x.towerModel.baseId != a.name) continue;
            if (seen++ == a.index) { tw = x; break; }
        }
        if (tw == null)
        {
            MelonLogger.Msg($"SimRecorder map {a.kind} {a.name}#{a.index} frame {f}: no such tower");
            Recorder.Out?.WriteLine($"# map{a.kind}_missing {N(a.name)} {a.index} {f}");
            return;
        }
        if (a.kind == "sell")
        {
            bool block = tw.towerModel.blockSelling;
            Il2CppAssets.Scripts.Unity.Bridge.TowerToSimulation tts = null;
            var e = InGame.instance.bridge.GetAllTowers().GetEnumerator().Cast<Il2CppSystem.Collections.IEnumerator>();
            while (e.MoveNext())
            {
                var c = e.Current.Cast<Il2CppAssets.Scripts.Unity.Bridge.TowerToSimulation>();
                if (c.tower != null && c.tower.Id.Id == tw.Id.Id) tts = c;
            }
            if (tts == null) { Recorder.Out?.WriteLine($"# mapsell_missing {N(a.name)} {a.index} {f} tts"); return; }
            InGame.instance.SellTower(input, tts);
            Recorder.Out?.WriteLine($"# mapsell {N(a.name)} {a.index} {f} - block {(block ? 1 : 0)}");
            Recorder.Later.Add((f + 1, () =>
            {
                Recorder.Out?.WriteLine($"# mapsell_result {N(a.name)} {a.index} {f} {(tw.IsDestroyed ? 1 : 0)} cash {cash0} {sim.GetCash(-1)} at {Recorder.Recorded}");
                MelonLogger.Msg($"SimRecorder map sell {a.name}#{a.index} frame {f}: block {block}, destroyed {tw.IsDestroyed}, cash {cash0} -> {sim.GetCash(-1)}");
            }));
            return;
        }
        // (The tower's HasUpgradeableProjectiles, for the log.)
        Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.HasUpgradeableProjectiles hu = null;
        var l = tw.attackBehaviorsInDependants.list;
        for (int k = 0; k < l.Count && hu == null; k++)
        {
            var wp = l[k]?.TryCast<Weapon>();
            if (wp == null || wp.weaponBehaviors == null) continue;
            var wbl = wp.weaponBehaviors.list;
            for (int q = 0; q < wbl.Count && hu == null; q++)
                hu = wbl[q]?.TryCast<Il2CppAssets.Scripts.Simulation.Towers.Weapons.Behaviors.HasUpgradeableProjectiles>();
        }
        int count0 = hu?.upgradeCount ?? -1;
        bool active0 = hu?.activeProjectile != null && !hu.activeProjectile.IsDestroyed;
        var info = new Il2CppAssets.Scripts.Models.TowerSelectionMenuTheme.TSMInfoModel();
        info.int1 = input;
        InGame.instance.bridge.PerformTsmThemeAction(input, tw.Id, "Upgrade", info);
        Recorder.Out?.WriteLine($"# maptheme {N(a.name)} {a.index} {f} - owner {tw.owner} input {input} count {count0} active {(active0 ? 1 : 0)}");
        Recorder.Later.Add((f + 1, () =>
        {
            int count1 = hu?.upgradeCount ?? -1;
            string model = hu?.activeProjectile?.projectileModel?.id ?? "-";
            double cash1 = sim.GetCash(-1);
            Recorder.Out?.WriteLine($"# maptheme_result {N(a.name)} {a.index} {f} {(count1 != count0 ? 1 : 0)} cash {cash0} {cash1} count {count0} {count1} model {N(model)} at {Recorder.Recorded}");
            MelonLogger.Msg($"SimRecorder map theme {a.name}#{a.index} frame {f}: upgradeCount {count0} -> {count1}, light {model}, cash {cash0} -> {cash1}");
        }));
    }

    static void Do(Simulation sim, MapActionSpec a, int f, int since)
    {
        var bridge = InGame.instance.bridge;
        int input = bridge.GetInputId();
        double cash0 = sim.GetCash(-1);
        if (a.kind == "click")
        {
            var seq = UnityEngine.Object.FindObjectsOfType<Il2CppAssets.Scripts.Unity.Map.Effects.InteractableClickSequence>()
                .FirstOrDefault(q => q.gameObject.name == a.name);
            var hs = new List<Il2Cpp.OnClickHandler>();
            if (seq != null && seq.sequence != null)
                foreach (var h in seq.sequence) hs.Add(h);
            else
            {
                // The handler an InteractableClick is wired to (the one whose activation reaches the
                // simulation; a GameObject can carry several: Ravine's InteractableSword has 1- and
                // 23-click ones), named by the InteractableClick's GameObject (the name the simulation
                // gets) or the handler's; else any handler on a GameObject of that name.
                var wired = Clicks().Where(c => c.onClickHandler != null && (N(c.gameObject.name) == N(a.name) || N(c.onClickHandler.gameObject.name) == N(a.name))).Select(c => c.onClickHandler).ToList();
                var all = wired.Count > 0 ? wired : Handlers().Where(x => N(x.gameObject.name) == N(a.name)).ToList();
                var h = all.Where(x => x.isActiveAndEnabled).Skip(a.index).FirstOrDefault();
                if (h != null) hs.Add(h);
                else if (all.Count > 0)
                {
                    // (Only inactive: a player can't tap it now.)
                    MelonLogger.Msg($"SimRecorder map click {a.name}#{a.index} frame {f}: inactive ({all.Count} found)");
                    Recorder.Out?.WriteLine($"# mapclick_inactive {N(a.name)} {a.index} {f}");
                    return;
                }
            }
            if (hs.Count == 0)
            {
                MelonLogger.Msg($"SimRecorder map click {a.name}#{a.index} frame {f}: not found");
                Recorder.Out?.WriteLine($"# mapclick_missing {N(a.name)} {a.index} {f}");
                return;
            }
            int done = 0;
            foreach (var h in hs)
            {
                if (h == null) continue;
                if (h.locked) { MelonLogger.Msg($"SimRecorder map click {h.gameObject.name}: locked, skipped"); continue; }
                h.OnActivate(input);
                done++;
            }
            Recorder.Out?.WriteLine($"# mapclick {N(a.name)} {a.index} {f} {done}/{hs.Count}");
            MelonLogger.Msg($"SimRecorder map click {a.name}#{a.index} frame {f}: {done}/{hs.Count} handlers activated" + (seq != null ? $", sequence completed {seq.sequenceCompleted} at {seq.currSeq}" : ""));
            Recorder.Later.Add((f + 1, () =>
            {
                Recorder.Out?.WriteLine($"# mapclick_result {N(a.name)} {a.index} {f} cash {cash0} {sim.GetCash(-1)} at {Recorder.Recorded}");
                MelonLogger.Msg($"SimRecorder map click {a.name}#{a.index} frame {f}: cash {cash0} -> {sim.GetCash(-1)} by frame {Recorder.Recorded}");
            }));
            return;
        }
        if (a.kind == "theme" || a.kind == "sell") { TowerAction(sim, a, f, input, cash0); return; }
        if (a.kind == "select")
        {
            float px = a.point.Count == 2 ? a.point[0] : 0, py = a.point.Count == 2 ? a.point[1] : 0;
            var sel = bridge.GetSelection(new UnityEngine.Vector2(px, py), 20f);
            var tn = sel == null ? "nothing" : (sel.TryCast<Il2CppSystem.Object>()?.GetIl2CppType()?.Name ?? "?");
            if (sel != null)
            {
                // (InGame.InputManagers: the local player's first.)
                var en = InGame.instance.InputManagers.GetEnumerator().Cast<Il2CppSystem.Collections.IEnumerator>();
                if (en.MoveNext()) en.Current.Cast<Il2CppAssets.Scripts.Unity.UI_New.InGame.InputManager>().SetSelected(sel);
            }
            Recorder.Out?.WriteLine($"# mapselect {f} {tn} at {px} {py}");
            MelonLogger.Msg($"SimRecorder map select at {px},{py} frame {f}: {tn}");
            return;
        }
        if (a.kind == "list_buttons") { ListButtons(f); return; }
        if (a.kind == "panel")
        {
            var panel = UnityEngine.Object.FindObjectsOfType<Il2CppAssets.Scripts.Unity.UI_New.InGame.Removables.RemovablePanel>().FirstOrDefault();
            var pb = panel == null ? null : (a.name == "cancel" ? panel.cancelBtn : panel.confirmBtn);
            string cost = "-";
            try { cost = panel?.costTxt?.text?.Replace(' ', '_') ?? "-"; } catch (Exception) { }
            bool shown = panel != null && panel.panelRect != null && panel.panelRect.gameObject.activeInHierarchy;
            Recorder.Out?.WriteLine($"# mappanel {a.name} {f} shown {(shown ? 1 : 0)} cost {cost} interactable {(pb != null && pb.interactable ? 1 : 0)} {(pb == null ? "-" : PathOf(pb.transform))}");
            MelonLogger.Msg($"SimRecorder map panel {a.name} frame {f}: panel {(panel != null)} shown {shown} cost {cost} button {(pb == null ? "none" : PathOf(pb.transform))}");
            if (pb == null) { ListButtons(f); return; }
            try { pb.onClick.Invoke(); } catch (Exception e) { MelonLogger.Msg("map panel: " + e.Message); }
            Recorder.Later.Add((f + 1, () => Recorder.Out?.WriteLine($"# mappanel_result {a.name} {f} cash {cash0} {sim.GetCash(-1)} at {Recorder.Recorded}")));
            return;
        }
        if (a.kind == "press")
        {
            var btns = UnityEngine.Object.FindObjectsOfType<UnityEngine.UI.Button>().Where(x => x.gameObject.activeInHierarchy && x.gameObject.name == a.name).ToList();
            var btn = btns.Skip(a.index).FirstOrDefault();
            Recorder.Out?.WriteLine($"# mappress {N(a.name)} {f} found {btns.Count} interactable {(btn != null && btn.interactable ? 1 : 0)}");
            if (btn == null) { ListButtons(f); return; }
            try { btn.onClick.Invoke(); } catch (Exception e) { MelonLogger.Msg("map press: " + e.Message); }
            Recorder.Later.Add((f + 1, () => Recorder.Out?.WriteLine($"# mappress_result {N(a.name)} {f} cash {cash0} {sim.GetCash(-1)} at {Recorder.Recorded}")));
            return;
        }
        if (a.kind != "buy") { MelonLogger.Msg($"SimRecorder map action kind {a.kind}: unknown"); return; }
        // "gizmo#i" / "removeable#i" / "regen#i": by index in Map.gizmos / MapModel.removeables /
        // regenRemovables (the "# mapitem" order), for names that can't be known before a run.
        string byKind = null; int byIndex = -1;
        int hash = a.name.IndexOf('#');
        if (hash > 0 && int.TryParse(a.name.Substring(hash + 1), out var bi)) { byKind = a.name.Substring(0, hash); byIndex = bi; }
        var gz = sim.map.gizmos;
        if (gz != null && (byKind == null || byKind == "gizmo"))
            for (int i = 0; i < gz.Count; i++)
            {
                var g = gz[i];
                if (byKind != null ? i != byIndex : !Is(g.gizmoModel?.name, a.name, g.gizmoModel?.areaName)) continue;
                int cost = g.GetActivateCost();
                bool can = g.IsInteractable(), off = g.IsDisabled();
                bridge.OnInteractWithGizmo(input, g);
                Recorder.Out?.WriteLine($"# mapbuy gizmo {N(a.name)} {i} {f} - cost {cost}");
                int gi = i;
                Recorder.Later.Add((f + 1, () =>
                {
                    double cash1 = sim.GetCash(-1);
                    // (Workshop's first use is free, firstUseCost 0: ok is any change in cash or the gizmo's
                    // own state, its next cost included.)
                    int cost1 = g.GetActivateCost();
                    bool can1 = g.IsInteractable(), off1 = g.IsDisabled();
                    bool ok = cash1 != cash0 || cost1 != cost || can1 != can || off1 != off;
                    Recorder.Out?.WriteLine($"# mapbuy_result gizmo {N(a.name)} {gi} {f} {(ok ? 1 : 0)} cash {cash0} {cash1} cost {cost} {cost1} interactable {(can ? 1 : 0)} {(can1 ? 1 : 0)} disabled {(off ? 1 : 0)} {(off1 ? 1 : 0)} at {Recorder.Recorded}");
                    MelonLogger.Msg($"SimRecorder map gizmo {a.name} ({gi}) frame {f}: cost {cost} interactable {can} disabled {off} -> interactable {g.IsInteractable()} disabled {g.IsDisabled()}, cash {cash0} -> {cash1} by frame {Recorder.Recorded}");
                }));
                return;
            }
        var mm = sim.model.map;
        bool Try<TM, TS>(string kind, Il2CppInterop.Runtime.InteropTypes.Arrays.Il2CppReferenceArray<TM> models, Func<TM, Il2CppAssets.Scripts.Simulation.SMath.Vector3> pos,
            Func<TM, IEnumerable<int>> areaIds, Func<TS, TM> modelOf, Func<TS, bool> active, Action<TS> sell) where TM : Il2CppAssets.Scripts.Models.Model where TS : Il2CppInterop.Runtime.InteropTypes.Il2CppObjectBase
        {
            if (models == null || (byKind != null && byKind != kind)) return false;
            int seen = 0;
            for (int i = 0; i < models.Length; i++)
            {
                var m = models[i];
                if (byKind != null ? i != byIndex : (!Is(m.name, a.name) || seen++ != a.index)) continue;
                // An explicit point, else inside the linked area, else the model position on the ground.
                var pts = a.point.Count == 2 ? new List<(float x, float y)> { (a.point[0], a.point[1]) } : BuyPoints(sim, areaIds(m), pos(m));
                TS it = null; string got = "nothing"; float cx = 0, cy = 0;
                foreach (var (px, py) in pts)
                {
                    cx = px; cy = py;
                    var sel = sim.GetSelection(new Il2CppAssets.Scripts.Simulation.SMath.Vector2(cx, cy), 20f);
                    var c = sel == null ? null : sel.TryCast<TS>();
                    if (c != null && modelOf(c)?.Pointer == m.Pointer && active(c)) { it = c; break; }
                    var g1 = sel == null ? "nothing" : (c != null && modelOf(c)?.Pointer == m.Pointer ? "it_inactive" : (sel.TryCast<Il2CppSystem.Object>()?.GetIl2CppType()?.Name ?? "?"));
                    if (got != "it_inactive") got = g1;  // (it, inactive, at any point says more than the fallback's pick)
                }
                if (it == null)
                {
                    if (f - since < BuyWaitFrames)
                    {
                        // Not selectable yet: try again next frame (the player taps once it shows).
                        if (f == since)
                        {
                            MelonLogger.Msg($"SimRecorder map {kind} {a.name}#{a.index} frame {f}: {pts.Count} points select {got}, waiting");
                            Recorder.Out?.WriteLine($"# mapbuy_wait {kind} {N(a.name)} {a.index} {f} selects {got}");
                        }
                        Recorder.Later.Add((f + 1, () => Do(sim, a, f + 1, since)));
                        return true;
                    }
                    MelonLogger.Msg($"SimRecorder map {kind} {a.name}#{a.index} frame {f}: a click at {cx},{cy} selects {got}, not it");
                    Recorder.Out?.WriteLine($"# mapbuy_missing {kind} {N(a.name)} {a.index} {f} selects {got}");
                    return true;
                }
                bool was = active(it);
                sell(it);
                Recorder.Out?.WriteLine($"# mapbuy {kind} {N(a.name)} {a.index} {f} - model {i}");
                int mi = i;
                Recorder.Later.Add((f + 1, () =>
                {
                    double cash1 = sim.GetCash(-1);
                    // (Free ones, Ancient Portal's switches and SpaPits' popup, show only in the active flag.)
                    bool now = active(it);
                    Recorder.Out?.WriteLine($"# mapbuy_result {kind} {N(a.name)} {a.index} {f} {(cash1 != cash0 || now != was ? 1 : 0)} cash {cash0} {cash1} active {(was ? 1 : 0)} {(now ? 1 : 0)} at {Recorder.Recorded}");
                    MelonLogger.Msg($"SimRecorder map {kind} {a.name}#{a.index} (model {mi}) frame {f}: active {was} -> {active(it)}, cash {cash0} -> {cash1} by frame {Recorder.Recorded}");
                }));
                return true;
            }
            return false;
        }
        if (Try<Il2CppAssets.Scripts.Models.Map.RemoveableModel, Il2CppAssets.Scripts.Simulation.Track.Removeable>("removeable", mm.removeables, m => m.position,
                m => m.ids == null ? Enumerable.Empty<int>() : Enumerable.Range(0, m.ids.Count).Select(k => m.ids[k].Id).ToList(), r => r.removeableModel, r => r.isActive, r => bridge.SellRemoveable(input, r))) return;
        if (Try<Il2CppAssets.Scripts.Models.Map.RegenRemovableModel, Il2CppAssets.Scripts.Simulation.Map.RegenRemovable>("regen", mm.regenRemovables, m => m.position,
                m => new[] { m.areaId.Id }, r => r.regenRemovableModel, r => r.isActive, r => bridge.SellRegenRemovable(input, r))) return;
        MelonLogger.Msg($"SimRecorder map buy {a.name}#{a.index} frame {f}: no gizmo / removeable / regen of that name");
        Recorder.Out?.WriteLine($"# mapbuy_missing - {N(a.name)} {a.index} {f} none");
    }
}

/// The name the simulation got (Map.InteractableClicked, the input action's target): "# mapclicked <name> <frame>".
[HarmonyPatch(typeof(Il2CppAssets.Scripts.Simulation.Track.Map), nameof(Il2CppAssets.Scripts.Simulation.Track.Map.InteractableClicked))]
static class MapClickedLogPatch
{
    static void Postfix(string interactableName)
    {
        if (Recorder.Sc == null || Recorder.Out == null) return;
        Recorder.Out.WriteLine($"# mapclicked {(string.IsNullOrEmpty(interactableName) ? "-" : interactableName.Replace(' ', '_'))} {Recorder.Recorded}");
        MelonLogger.Msg($"SimRecorder: Map.InteractableClicked {interactableName} frame {Recorder.Recorded}");
    }
}
