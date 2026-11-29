# Co-op end-screen callouts (CalloutManager), exact spec

Source: the Steam build's GameAssembly.dll (methods_live.tsv addresses). Decompiles under
`research/dumps/decomp/`; constants read from the binary; disassembly with capstone where Ghidra
was unclear. Everything below was checked against code unless it says **UNVERIFIED**.

## 0. Functions used

| Function | Address |
|---|---|
| CalloutManager..ctor(Btd6CoopGame coopGame) | 0x1809b2e70 |
| CalloutManager.GetAvailableCallouts | 0x1809b21b0 |
| CalloutManager.GetAvailableSinglePlayerCallouts | 0x1809b23d0 |
| CalloutManager.GetPlayersAnalyticsData | 0x1809b26f0 |
| CalloutManager.AddPlayerCalloutData | 0x1809b1f40 |
| CalloutManager.NextRandom | 0x1809b29c0 |
| CalloutManager.GetCalloutForPlayer | 0x1809b25f0 |
| CalloutManager.TryAssignLowCallouts | 0x1809b2a30 (decompile + capstone disassembly) |
| CalloutManager.<>c.<.ctor>b__6_0 / b__6_1 (one shared body) | 0x1809bc100 |
| CalloutType..ctor | 0x1809b5fb0 |
| CalloutType.AssignCalloutToPlayer | 0x1809b5520 |
| CalloutType.<>c.<AssignCalloutToPlayer>b__9_0 | 0x1809bb5c0 |
| CalloutType.DataToGet (base) | 0x1809b5c70 |
| CalloutType.GetPairedCallout (base) | 0x1809b5c80 |
| CalloutType.IsAvailable | 0x1809b5c90 |
| CalloutType.IsHighScoreValid | 0x1809b5cf0 |
| CalloutType.IsScoreUnique | 0x1809b5d30 |
| CalloutType.TestCheckMinThreshold | 0x1809b5e90 |
| CalloutType.TestExclusionRange | 0x1809b5ec0 |
| CalloutType.get_HighScoreData | 0x1809b6100 (not decompiled separately; inlined as `playersSortedData[0]` everywhere) |
| CalloutPairs..ctor | 0x1809b51a0 |
| CalloutPairs.AssignCalloutToPlayer | 0x1809b4d00 |
| CalloutPairs.TestCanAssignLowCallout | 0x1809b5000 |
| CalloutPairs.get_LowScoreData | 0x1809b5210 |
| CalloutPairs.GetPairedCallout | 0x180919dc0 (shared stub: `return this.calloutLow`) |
| CalloutPlayerData..ctor | 0x1809b52a0 |
| CalloutData..ctor | 0x1804dc7e0 (empty) |
| CalloutMoabsKilled..ctor / CalloutEcoEarned..ctor | 0x1809b4c30 / 0x1809b1be0 |
| DataToGet: Activator 0x1809b1a50, BfbBrawler 0x1809b1ad0, BossCrusher 0x1809b1b20, DdtDestroyer 0x1809b1b70, EcoEarned 0x1809b1bc0, EndlessPower 0x1809b1c50, FiredUp 0x1809b1e00, Fumigator 0x1809b1e50, HeadDetective 0x1809b1ea0, InstaWinner 0x1809b1ef0, MetalMuncher 0x1809b4ba0, MoabsKilled 0x1809b4bf0, MostGenerous 0x1809b4ca0, PopCount 0x1809b5350, PoweredUp 0x1809b53e0, TowersPlaced 0x1809b5460, WellRounded 0x1809b6170, ZomgZapper 0x1809b6430 | |
| UnityToSimulation.GetFreeplayRoundSeed | 0x1815883c0 |
| CoopVictoryScreen.Open | 0x180a153c0 |
| CoopVictoryScreen.InitialisePlayerStatsPanel | 0x180a14e90 |
| CoopDefeatScreen.Open | 0x1808580e0 |
| CoopDefeatScreen.InitialisePlayerStatsPanel | 0x180857bf0 |
| CoopPlayerStatsPanel.Initialise | 0x180a11750 |

Constants (read from the binary): floats 0x183e4ffd8=0.85, ffd4=0.84, fddc=0.75, ffd0=0.74,
ffcc=0.65, ffc8=0.64, ffc4=0.55, fc2c=0.8, ffb8=0.44, fd1c=0.40, ffbc=0.51, ffc0=0.52,
fc28=0.5, ffb4=0.38, ffb0=0.37, ffac=0.36, fef8=0.35, ffa8=0.34, ffa4=0.33, ffa0=0.32,
fc24=0.30; doubles fcb8=10.0, fca8=1.0, fcb0=5.0, 0x183e50000=5000.0, 50008=10000.0,
ffe8=100.0, ffe0=9.0, 50010=50000.0, **50018=-1.0** (the "unset" sentinel), fe08=20.0,
fff0=500.0, fff8=1000.0. Hex float 0x3f0a3d71 = 0.54.

## 1. PlayerCalloutTypes (enum, declaration order = value)

0 BuildMaster, 1 LessIsMore, 2 PopMaster, 3 PopPacifist, 4 MonkeyFinancier, 5 NoBananas4U,
6 BossSkillz, 7 WhatMOABs, 8 EndlessPower, 9 WellRounded, 10 BossCrusher, 11 HeadDetective,
12 MetalMuncher, 13 Fumigator, 14 FiredUp, 15 BfbBrawler, 16 ZomgZapper, 17 DdtDestroyer,
18 MostGenerous, 19 Activator, 20 PoweredUp, 21 InstaWinner, 22 ParticipantAward, 23 NotSet.
(Values confirmed by the constructor's literal ids, GetCalloutForPlayer's 0x16 = ParticipantAward,
CalloutType.GetPairedCallout's 0x17 = NotSet, and the prefab's CalloutUiData.calloutId values.)

## 2. Structures (field offsets from field_offsets.json)

- `CalloutType` (class): `float weight`@0x10, `double exclusionRange`@0x18, `double minThresholdValue`@0x20,
  `List<string> difficultiesAwardedIn`@0x28, `List<PlayerData> playersSortedData`@0x30,
  `PlayerCalloutTypes callout`@0x38.
- `CalloutPairs : CalloutType`: `float weightCalloutLow`@0x40, `double lowMinValue`@0x48,
  `PlayerCalloutTypes calloutLow`@0x50.
- `PlayerData` (struct): `int playerId`, `AnalyticsGameSessionInfo playerInfo`, `double value`.
- `CalloutData` (class): `PlayerCalloutTypes callout`@0x10, `double data`@0x18, `float weight`@0x20,
  `bool isPairedCallout`@0x24, `bool isHighPairedCallout`@0x25, `PlayerCalloutTypes pairedCallout`@0x28.
- `CalloutPlayerData` (class): `AnalyticsGameSessionInfo playerData`@0x10, `CalloutData assignedCallout`@0x18,
  `CalloutData assignedLowCallout`@0x20, `List<CalloutData> callouts`@0x28 (new list in ctor),
  `List<CalloutData> calloutsLow`@0x30 (new list in ctor).
- `CalloutManager`: `listCalloutTypes`@0x10 (co-op), `singlePlayerCalloutTypes`@0x18,
  `coopGame`@0x20, `Dictionary<int, CalloutPlayerData> playerCallouts`@0x28, `System.Random seededRandom`@0x30.
  `CHANCE_TO_ASSIGN_LOW_CALLOUT` is a static int; TryAssignLowCallouts compares against the
  immediate **50** (`cmp eax, 0x32` at 0x1809b2d23), so its value is 50 (the static getter itself
  was not decompiled).

### Constructors
- `CalloutType(float weight, double minThresholdValue, double exclusionRange, List<string> diffs)`:
  `callout = 22` (field initializer), then weight/exclusionRange/minThresholdValue stored;
  **if diffs == null it becomes a new list ["Easy", "Medium", "Hard"]** (literals 184fd72b8 'Easy',
  184f63768 'Medium', 184f8dc68 'Hard'); finally `callout = 23 (NotSet)`.
- `CalloutPairs(float wHigh, float wLow, double highMin, double lowMin, double excl, diffs)`:
  `lowMinValue = -1.0` (initializer); `base(wHigh, highMin, excl, diffs)`; `weightCalloutLow = wLow;
  lowMinValue = lowMin; callout = 22; calloutLow = 22`. Subclasses (e.g. CalloutMoabsKilled,
  CalloutEcoEarned) do the same with their own ids (6/7, 4/5). The CalloutManager ctor then
  overwrites `callout` (and `calloutLow`) explicitly anyway.

## 3. Co-op list (listCalloutTypes), constructor order

All 18 entries are appended in this order (constructor lines ~85-430). "all" = null diffs =
Easy/Medium/Hard. `-1` = unset sentinel. Pairs: `callout`/`calloutLow` set after the ctor call.

| # | Class (type token) | callout (high) | calloutLow | weight | weightLow | minThreshold | lowMinValue | exclusionRange | difficulties |
|---|---|---|---|---|---|---|---|---|---|
| 1 | CalloutTowersPlaced (184f261b0) | 0 BuildMaster | 1 LessIsMore | 0.85 | 0.84 | 10.0 | 1.0 | 5.0 | all |
| 2 | CalloutPopCount (184f25f48) | 2 PopMaster | 3 PopPacifist | 0.75 | 0.74 | 0.0 | 1.0 | 5000.0 | all |
| 3 | CalloutEcoEarned (184f250d8) | 4 MonkeyFinancier | 5 NoBananas4U | 0.65 | 0.64 | 10000.0 | 100.0 | 5000.0 | Medium, Hard |
| 4 | CalloutMoabsKilled (184f25a78; ctor inlined) | 6 BossSkillz | 7 WhatMOABs | 0.55 | 0.54 | 10.0 | 1.0 | 9.0 | Medium, Hard |
| 5 | CalloutBossCrusher (184f24d40) | 10 BossCrusher | - | 0.8 | - | 50000.0 | - | -1 | all |
| 6 | CalloutWellRounded (184f262e8) | 9 WellRounded | - | 0.44 | - | 5.0 | - | -1 | all |
| 7 | CalloutEndlessPower (184f25210) | 8 EndlessPower | - | 0.40 | - | 1.0 | - | -1 | all |
| 8 | CalloutPoweredUp (184f26080) | 20 PoweredUp | - | 0.51 | - | 10.0 | - | -1 | all |
| 9 | CalloutInstaWinner (184f256e0) | 21 InstaWinner | - | 0.52 | - | 10.0 | - | -1 | all |
| 10 | CalloutMostGenerous (184f25bb0) | 18 MostGenerous | - | 0.5 | - | 5000.0 | - | -1 | all |
| 11 | CalloutDdtDestroyer (184f24fa8) | 17 DdtDestroyer | - | 0.38 | - | 10.0 | - | -1 | all |
| 12 | CalloutZomgZapper (184f26418) | 16 ZomgZapper | - | 0.37 | - | 10.0 | - | -1 | all |
| 13 | CalloutBfbBrawler (184f24c08) | 15 BfbBrawler | - | 0.36 | - | 20.0 | - | -1 | all |
| 14 | CalloutMetalMuncher (184f25948) | 12 MetalMuncher | - | 0.35 | - | 500.0 | - | -1 | all |
| 15 | CalloutFiredUp (184f25340) | 14 FiredUp | - | 0.34 | - | 500.0 | - | -1 | all |
| 16 | CalloutFumigator (184f25478) | 13 Fumigator | - | 0.33 | - | 1000.0 | - | -1 | all |
| 17 | CalloutHeadDetective (184f255a8) | 11 HeadDetective | - | 0.32 | - | 1000.0 | - | -1 | all |
| 18 | CalloutActivator (184f24ad8) | 19 Activator | - | 0.30 | - | 20.0 | - | **10.0** | all |

Notes:
- Row 18's exclusion range is 10.0 (xmm3 = xmm8 = [0x183e4fcb8], confirmed in the disassembly at
  0x1809b3bbf); every other non-pair row passes -1.0.
- Row 2's minThreshold is the literal 0.0 (not -1), so "value >= 0" (the separate value > 0 test
  still applies).
- All weights are distinct, so sorting by weight is deterministic.
- Co-op-only entries (absent from the single-player list): BossCrusher (10), EndlessPower (8),
  MostGenerous (18), and the low halves actually matter only in co-op. Single player has the
  same 4 pair classes (with exclusion 0, lowMin 0, wLow 0.84/0.74/0.64/0.54) plus WellRounded,
  PoweredUp, InstaWinner, Ddt, Zomg, Bfb, MetalMuncher, FiredUp, Fumigator, HeadDetective,
  Activator (single-player values already in renderer/src/callouts.rs; Activator there has min 5.0,
  exclusion 0.0). ParticipantAward and NotSet are never in a list; ParticipantAward is only
  GetCalloutForPlayer's fallback.

## 4. DataToGet per class (AnalyticsGameSessionInfo fields)

| Class | Value (double) | Field(s) (offset) |
|---|---|---|
| CalloutType (base) | -1.0 | - |
| CalloutTowersPlaced | `towersPlaced.Count` | towersPlaced@0x88 (List<TowerPlaceInfo>) |
| CalloutPopCount | `bloonsPopped` | bloonsPopped@0x128 (int) |
| CalloutEcoEarned | `ecoEarned` | ecoEarned@0xF0 (double, returned as is) |
| CalloutMoabsKilled | `moabsPopped + bfbsPopped + zomgsPopped + ddtsPopped + badsPopped + bossesPopped` (int sum) | @0x12C,0x130,0x134,0x138,0x13C,0x158 |
| CalloutBossCrusher | `damageDoneToBoss` | damageDoneToBoss@0x1E8 (long) |
| CalloutWellRounded | see below | towersPlacedByTowerSet@0x28 (Dictionary<string,int>) |
| CalloutEndlessPower | max `paragonDegree` over `upgradesPurchased` entries that are `ParagonUpgradeInfo` (start 0) | upgradesPurchased@0x80; ParagonUpgradeInfo.paragonDegree@0x48 |
| CalloutPoweredUp | `powersActivated.Count` | powersActivated@0xA0 |
| CalloutInstaWinner | `instaMonkeysUsed` | instaMonkeysUsed@0xF8 (int) |
| CalloutMostGenerous | `coopCashSent - coopCashRecieved` | coopCashSent@0x178, coopCashRecieved@0x180 (doubles) |
| CalloutDdtDestroyer | `ddtsPopped` | @0x138 |
| CalloutZomgZapper | `zomgsPopped` | @0x134 |
| CalloutBfbBrawler | `bfbsPopped` | @0x130 |
| CalloutMetalMuncher | `leadPopped` | @0x154 |
| CalloutFiredUp | `ceramicsPopped` | @0x14C |
| CalloutFumigator | `regrowPopped` | @0x150 |
| CalloutHeadDetective | `camosPopped` | @0x148 |
| CalloutActivator | `abilitiesActivated.Count` | abilitiesActivated@0xA8 |

WellRounded:
```
d = info.towersPlacedByTowerSet
if d.Count < 4 return 0
if !d.ContainsKey("Primary") || !d.ContainsKey("Military") || !d.ContainsKey("Magic") || !d.ContainsKey("Support") return 0
m = int.MaxValue; foreach v in d.Values: if v < m: m = v
return m == int.MaxValue ? 0 : m
```
(The minimum is over *all* keys present, so an extra set key, e.g. a hero set if the tracker
records one, would take part. **UNVERIFIED** which keys the analytics tracker writes into
towersPlacedByTowerSet; the clone's `SessionStats::well_rounded` filters zero counts, which the game
does not need to since keys only exist once placed.)

All the per-player values are the player's own AnalyticsGameSessionInfo
(UnityToSimulation.GetAnalyticsSessionInfoById(playerNumber)).

## 5. Algorithm

### 5.1 Who builds it
- CoopVictoryScreen.Open: `calloutManager = new CalloutManager(<field 0xF0>.<+0x18> /* the Btd6CoopGame */)`,
  then `coopCalloutUiData.AddRange(gameObject.GetComponentsInChildren<CalloutUiData>())`, ..., then
  `InitialisePlayerStatsPanel()`.
- CoopDefeatScreen.Open does the same (calloutManager@0x160, coopCalloutUiData@0x158) and calls
  CoopDefeatScreen.InitialisePlayerStatsPanel, which is the same code as the victory one.
- Single-player VictoryScreen/DefeatScreen call `new CalloutManager(null)`.

### 5.2 Constructor
```
listCalloutTypes = <co-op list, section 3>
singlePlayerCalloutTypes = <single-player list>
playerCallouts = new Dictionary<int, CalloutPlayerData>()
this.coopGame = coopGame
seed = InGame.Bridge.GetFreeplayRoundSeed()   // = simulation.model.randomSeed (GameModel@0x88)
seededRandom = new System.Random(seed)
types = coopGame == null ? GetAvailableSinglePlayerCallouts() : GetAvailableCallouts()
foreach t in types: t.AssignCalloutToPlayer(this)          // virtual: CalloutPairs overrides
foreach cpd in playerCallouts.Values:                       // dictionary insertion order
    cpd.callouts.Sort(b__6_0)      // weight descending
    cpd.calloutsLow.Sort(b__6_1)   // weight descending (same body)
    if cpd.callouts.Count > 0:
        cpd.assignedCallout = cpd.callouts[NextRandom(cpd)]
TryAssignLowCallouts()
```
Comparator b__6_0 / b__6_1 (a, b): `b.weight < a.weight -> -1; b.weight > a.weight -> 1; equal -> 0`
(NaN branches irrelevant). List.Sort is the .NET introsort; weights are all distinct so the result
is unique.

### 5.3 GetAvailableCallouts / GetAvailableSinglePlayerCallouts
```
result = new List<CalloutType>()
foreach t in listCalloutTypes (resp. singlePlayerCalloutTypes):
    if t.difficultiesAwardedIn.Contains(InGame.instance.SelectedDifficulty): result.Add(t)
```
(IsAvailable is inlined; the standalone IsAvailable also returns false for an empty list.)
SelectedDifficulty is "Easy"/"Medium"/"Hard".

### 5.4 GetPlayersAnalyticsData
```
d = new Dictionary<int, AnalyticsGameSessionInfo>()
if coopGame == null:
    d.Add(bridge.<vtable 0x4e8: own player id>, bridge.GetAnalyticsSessionInfo())
else:
    foreach p in coopGame.AllPlayers:            // interface slot 15 = get_AllPlayers (metadata slot)
        d.Add(p.PlayerNumber /*byte @0x20*/, bridge.GetAnalyticsSessionInfoById(p.PlayerNumber))
return d
```
So every player in AllPlayers (including disconnected ones still listed) is ranked. A new
dictionary is built for every CalloutType.

### 5.5 CalloutType.AssignCalloutToPlayer(manager)
```
playersSortedData = new List<PlayerData>()
foreach (id, info) in manager.GetPlayersAnalyticsData():
    playersSortedData.Add(new PlayerData { playerId = id, playerInfo = info, value = DataToGet(info) })
playersSortedData.Sort(b__9_0)                 // b.value.CompareTo(a.value): value descending
hs = playersSortedData[0]                      // HighScoreData
// IsHighScoreValid:
if hs.value <= 0 return false
if !IsScoreUnique(hs) return false
// TestCheckMinThreshold:
if minThresholdValue != -1.0 && hs.value < minThresholdValue return false
// TestExclusionRange:
if exclusionRange > 0:
    ok = playersSortedData.Count > 1 && (playersSortedData[0].value - playersSortedData[1].value) >= exclusionRange
    if !ok && playersSortedData.Count != 1 return false
data = new CalloutData {
    callout = this.callout, weight = this.weight, data = hs.value,
    isPairedCallout = (this is CalloutPairs), isHighPairedCallout = true,
    pairedCallout = GetPairedCallout() }       // CalloutType: 23 NotSet; CalloutPairs: calloutLow
manager.AddPlayerCalloutData(data, hs)
return true
```
IsScoreUnique(p): `foreach q in playersSortedData: if q.playerId != p.playerId && q.value == p.value return false; return true`.
With the list sorted descending this is "strictly greater than everyone else" for the top. Ties at
the top or bottom always fail uniqueness, so the sort's instability never changes the outcome.

### 5.6 CalloutPairs.AssignCalloutToPlayer(manager)
```
if !base.AssignCalloutToPlayer(manager) return false        // the high callout must succeed first
first = playersSortedData[0]; low = playersSortedData[Count - 1]   // LowScoreData
if first.playerId == low.playerId return true               // only one player
if low.value <= 0 return true
if !IsScoreUnique(low) return true
data = new CalloutData {
    callout = calloutLow, weight = weightCalloutLow, data = low.value,
    isPairedCallout = true, isHighPairedCallout = false, pairedCallout = this.callout }
manager.AddPlayerCalloutData(data, low)
return true
```
`lowMinValue` is **never read** (not here, not in TestCanAssignLowCallout). TestCanAssignLowCallout
(0x1809b5000) holds the same three low checks but is not called by any function above.

### 5.7 AddPlayerCalloutData(data, player)
```
if !playerCallouts.ContainsKey(player.playerId):
    playerCallouts.Add(player.playerId, new CalloutPlayerData { playerData = player.playerInfo })
cpd = playerCallouts[player.playerId]
if !data.isPairedCallout || data.isHighPairedCallout: cpd.callouts.Add(data)
else: cpd.calloutsLow.Add(data)
```
So playerCallouts holds only players that won at least one high or low callout, in the order of
their first win (types in list order, high before low within a pair).

### 5.8 NextRandom(cpd)
`return seededRandom.Next(0, cpd.callouts.Count)` (Random vtable +0x198 = slot 6 = Next(int,int);
System.Random slots from metadata: Sample 4, Next() 5, Next(int,int) 6, Next(int) 7).
Next(0, n) = `(int)(Sample() * n)` (Knuth subtractive generator, as callouts.rs's DotNetRandom).

### 5.9 TryAssignLowCallouts (as compiled, confirmed in the disassembly)
```
foreach p in playerCallouts.Values:
    if p.calloutsLow.Count == 0 || p.assignedCallout != null: continue
    foreach other in playerCallouts.Values:
        if p == other: continue
        if p.assignedLowCallout == null: continue          // <- 0x1809b2c40: cmp [r14+0x20],0 ; je next
        if other.assignedCallout == null || !other.assignedCallout.isPairedCallout: continue
        foreach low in p.calloutsLow:
            if other.assignedCallout.pairedCallout == low.callout:
                if seededRandom.Next(100) >= 50:            // CHANCE_TO_ASSIGN_LOW_CALLOUT
                    p.assignedLowCallout = low; break
```
`assignedLowCallout` starts null and is only ever set inside that block, so the block is
**unreachable**: no low callout is ever assigned and **no Next(100) is ever drawn**. (The intended
condition was presumably `!= null`; the shipped game behaves as above.) Consequently LessIsMore,
PopPacifist, NoBananas4U and WhatMOABs are never shown.

### 5.10 Random draws, in order (complete)
1. `new System.Random(GameModel.randomSeed)` once per CalloutManager construction (each end screen
   opening builds its own).
2. For each `cpd` in `playerCallouts.Values` (insertion order, 5.7) with `callouts.Count > 0`:
   one `Next(0, callouts.Count)`, indexing the weight-descending list.
3. Nothing else (5.9 never draws).

### 5.11 GetCalloutForPlayer(playerId)
```
if playerCallouts.ContainsKey(playerId):
    cpd = playerCallouts[playerId]
    if cpd.assignedLowCallout != null return cpd.assignedLowCallout
    if cpd.assignedCallout != null return cpd.assignedCallout
return new CalloutData { callout = 22 ParticipantAward, data = 0.0, weight = 1.0 }
```
Players with no high callout (none at all, or only low ones) get ParticipantAward.

## 6. End-screen panels

### 6.1 CoopVictoryScreen / CoopDefeatScreen.InitialisePlayerStatsPanel
```
for i in 0 .. playersStats.Count-1 (byte):
    n = i + 1
    player = coopGame.AllPlayers.Where(p => p.PlayerNumber == n).FirstOrDefault()
    if player == null:
        playersStats[i].Initialise(isDisabled: true, playerId: -1, name: "", calloutEnabled: false,
                                   sprite: null, titleLoc: "", subLoc: "", data: 0, disconnected: false)
        continue
    c = calloutManager.GetCalloutForPlayer(n)
    sprite = null; header = ""; sub = ""
    foreach ui in coopCalloutUiData: if c.callout == ui.calloutId: sprite = ui.sprite; header = ui.headerLoc; sub = ui.subTextLoc   // last match wins
    playersStats[n-1].Initialise(false, n, player.Info.DisplayName, c.callout != 22 /*ParticipantAward*/,
                                 sprite, header, sub, c.data, player.IsDisconnected)
```
coopCalloutUiData = GetComponentsInChildren<CalloutUiData>() of the screen, hierarchy order
(CoopVictoryUI.json, `.../CalloutData/Data/*`):

| order | GameObject | calloutId | headerLoc | subTextLoc (English) |
|---|---|---|---|---|
| 0 | BuildMaster | 0 | CalloutMasterBuild "Master Builder" | CalloutMasterBuildDesc "{0} Towers Placed" |
| 1 | LessIsMore | 1 | CalloutLessIsMore "Less is More" | CalloutLessIsMoreDesc "{0} Towers Placed" |
| 2 | PopMaster | 2 | CalloutPopMaster "Pop Master" | CalloutPopMasterDesc "{0} Bloons Popped" |
| 3 | PopPacifist | 3 | CalloutPopPacifist "Pop Pacifist" | CalloutPopPacifistDesc "{0} Bloons Popped" |
| 4 | MonkeyFinancier | 4 | CalloutMonkeyFinancier "Monkey Financier" | CalloutMonkeyFinancierDesc "{0} Cash Generated" |
| 5 | NoBananas4U | 5 | CalloutNoBananas4U "No Bananas 4 U" | CalloutNoBananas4UDesc "{0} Cash Generated" |
| 6 | BossSkillz | 6 | CalloutBossSkillz "Boss Skillz" | CalloutBossSkillzDesc "{0} MOABs Popped" |
| 7 | WhatMOABs | 7 | CalloutWhatMOABs "What MOABs?" | CalloutWhatMOABsDesc "{0} MOABs Popped" |
| 8 | Activator | 19 | CalloutActivator "Activator" | CalloutActivatorDesc "{0} Abilities Used" |
| 9 | PoweredUp | 20 | CalloutPoweredUp "Powered Up" | CalloutPoweredUpDesc "{0} Powers Used" |
| 10 | InstaWinner | 21 | CalloutInstaWinner "Insta Winner" | CalloutInstaWinnerDesc "{0} Insta Monkeys Used" |
| 11 | ParticipantAward | **1** (prefab data) | CalloutLessIsMore | CalloutLessIsMoreDesc |
| 12 | HeadDetective | 11 | CalloutHeadDetective "Head Detective" | "{0} Camo Bloons Popped" |
| 13 | MetalMuncher | 12 | CalloutMetalMuncher "Metal Muncher" | "{0} Lead Bloons Popped" |
| 14 | Fumigator | 13 | CalloutFumigator "Fumigator" | "{0} Regrow Bloons Popped" |
| 15 | FiredUp | 14 | CalloutFiredUp "Fired Up" | "{0} Ceramic Bloons Popped" |
| 16 | BfbBrawler | 15 | CalloutBfbBrawler "BFB Brawler" | "{0} BFBs Popped" |
| 17 | ZomgZapper | 16 | CalloutZomgZapper "ZOMG Zapper" | "{0} ZOMGs Popped" |
| 18 | DdtDestroyer | 17 | CalloutDdtDestroyer "DDT Destroyer" | "{0} DDTs Popped" |
| 19 | MostGenerous | 18 | CalloutMostGenerous "Most Generous" | "{0} Cash gifted" |
| 20 | EndlessPower | 8 | CalloutEndlessPower "Endless Power!" | "Degree {0} Paragon created" |
| 21 | WellRounded | 9 | CalloutWellRounded "Well Rounded" | "{0} of each of the 4 tower types" |
| 22 | BossCrusher | 10 | CalloutBossCrusher "Boss Crusher" | "{0} Damage to Boss" |

No entry has calloutId 22, so ParticipantAward panels get sprite null, "" texts (and the banner is
off anyway). Id 1 matches twice (the ParticipantAward object wins, with its own sprite), but id 1
is never assigned (5.9). The CoopDefeatUI prefab was not re-listed here (**UNVERIFIED** that its
CalloutUiData set/order equals CoopVictoryUI's; the code path is identical).

### 6.2 CoopPlayerStatsPanel.Initialise(isDisabled, playerId, playerName, calloutEnabled, sprite, titleLoc, subLoc, data, disconnected)
```
if isDisabled || playerId == -1: gameObject.SetActive(false); return
loc = LocalizationManager.Instance
monkeyStarDetailsPanel.SetActive(true); monkeyStarPopPanel.SetActive(true); monkeyStarCashPanel.SetActive(false)
gameObject.SetActive(true)
playerHeader.text = playerName
glowPanel.SetActive(playerId == bridge.<vtable 0x4e8: own player number>)
if !calloutEnabled:
    calloutBanner, mainHeaderInfoTxt.gameObject, subHeaderInfoTxt.gameObject -> SetActive(false)
else:
    all three -> SetActive(true)
    mainHeaderInfoTxt.text = loc.GetText(titleLoc)
    subHeaderInfoTxt.text = loc.Format(subLoc, new object[] { (int)data })   // boxed 32-bit int, truncated toward 0
towerIcon.sprite = sprite != null ? sprite : towerIcon.sprite (keeps the prefab's)
info = bridge.GetAnalyticsSessionInfoById(playerId)
if info == null: hide monkeyStarDetailsPanel, monkeyStarCashPanel, monkeyStarPopPanel
else:
    outputStatTxt[0] = loc.FormatLong(info.GetTowersPlacedByPlayerId(playerId), "N0")
    outputStatTxt[1] = loc.FormatLong(info.damageDealt /*long @0x120*/, "N0")
    outputStatTxt[2] = loc.FormatDouble(info.ecoEarned, "N0")
    outputStatTxt[3] = loc.FormatLong(moabs+bfbs+zomgs+ddts+bads+bosses popped, "N0")
    outputStatTxt[4] = loc.FormatLong(info.GetPowersActivatedByPlayerId(playerId), "N0")
    outputStatTxt[5] = loc.FormatLong(info.instaMonkeysUsed, "N0")
    outputStatTxt[6] = loc.FormatLong(info.GetAbilitiesActivatedByPlayerId(playerId), "N0")
    outputStatTxt[7] = loc.FormatLong(info.bloonsPopped, "N0")
    outputStatTxt[8] = loc.FormatDouble((double)info.totalCashSpent /*float @0xE0*/, "N0")
    // (each index is bounds-checked against outputStatTxt.Length; headerStatTxt is untouched)
    // Monkey star: the towersPopInfo entry with the largest damageDone (strictly greater, start 0, first wins)
    best = none; bestDmg = 0
    foreach t in info.towersPopInfo: if bestDmg < t.damageDone: best = t; bestDmg = t.damageDone
    if best == none: hide the three monkey-star panels
    else:
        ResourceLoader.LoadSpriteFromSpriteReference(best.towerDisplay, instaTowerIcon)
        if !best.shouldShowCashIconInstead: popPanel on, cashPanel off, popInfoCountTxt.text = FormatLong(best.damageDone, "N0")
        else:                               cashPanel on, popPanel off, cashInfoCountTxt.text = FormatLong(best.damageDone, "N0")
        towerInfo.text = best.isHero ? loc.Format("Loot.InstaRank.Description" /*"Lvl {0}"*/, [loc.FormatInt(best.heroLevel, "N0")])
                       : best.isParagon ? "5-5-5"
                       : resultTiers[0] + "-" + resultTiers[1] + "-" + resultTiers[2]
disonnectedPanel.SetActive(disconnected && !calloutEnabled)
gameObject.SetActive(true)
```
- The callout number is `(int)data` passed through LocalizationManager.Format into "{0}"; how
  Format renders a boxed int (thousands separators or not) is **UNVERIFIED** (not decompiled).
  The single-player clone uses the plain integer.
- The cash-panel count shows `damageDone` too (the code reads the same field in both branches).
- The boxed type for the sub-text argument is a 32-bit value boxed with class `_DAT_185257b18`;
  **UNVERIFIED** that this class is System.Int32 (it is a runtime class pointer, not a token), but
  the value is the 32-bit truncation of `data`.
- Disconnected panel: shown only for a disconnected player *without* a callout banner.

## 7. Gaps / UNVERIFIED
- CHANCE_TO_ASSIGN_LOW_CALLOUT = 50 is from the inlined immediate, not the static getter/cctor.
- Which keys the analytics tracker puts into towersPlacedByTowerSet (affects WellRounded's min).
- LocalizationManager.Format number rendering for the sub-text; the class of the boxed argument.
- CoopDefeatUI's CalloutUiData set/order (assumed identical to CoopVictoryUI).
- The bridge vtable 0x4e8 method name (own player number) was not resolved; it is used only for
  the single-player dictionary key and the glow panel.
