# Double Cash and Fast Track (BTD6 58.2, VERIFIED-DECOMP)

Decompiles under `research/dumps/decomp/` (private). Addresses are 58.2 VAs. Enum values were checked
against Setup* writes (Race 2 in SetupRace @0x180e01c00, Quest 6 in SetupQuest @0x180e01780, Rogue 13
in SetupRogueGame @0x180e01d00), so the declaration order is the ordinal.

## Double Cash

**Flags.** It is on only when both of these hold:
- `GameModel.doubleCashAllowed` (+0x7e). LoadGameEnumerator (`UI/<LoadGameEnumerator>d__8::MoveNext`
  @0x180841fd0) sets it from `ReadonlyInGameData.IsDoubleCashAllowed()` right after `UI.CacheRequiredModels`.
- Per player: `CashManager.doubleCash` (+0x18), which comes from `PlayerInfo.doubleCash` (+0x60).
  `Simulation.CreateCashManager(player, doubleCash, isActive)` @0x180bef390 is called from
  `UnityToSimulation.Initialise` @0x1807de440 (player -1, `players[-1].doubleCash`),
  `NetworkedUnityToSimulation.Initialise` @0x1807f2070 (each peer's `PlayerInfo.doubleCash`) and
  `CouchUnityToSimulation.Initialise` @0x1807ccc80.

**IsDoubleCashAllowed** @0x180e0a220 (ReadonlyInGameData):
`selectedMode != "Clicks"` (CHIMPS) and `gameType != Race(2)`. If `dcModel` is set, it also needs
`!dcModel.disableDoubleCash` (+0x74) and `!IsCreationMode`. `get_IsCreationMode` @0x180e0ac00 is
true when `dcModel.chalType` has the raw value 2, 6, 11 or 15. In declaration order those are
Advanced, Odyssey, Quest and Rush, which doesn't fit the name, so the enum may have explicit values.
There's no other mode check here. Odyssey, boss, CT and daily challenges are blocked only through
their dcModel's `disableDoubleCash`. Co-op is not blocked; sandbox isn't checked here either.

**Multiplier: x2.** It is applied in three places:
1. `Simulation.AddCash(c, CashType, player, CashSource, tower, allowDoubleCash)` @0x180bee580. This
   runs the sim-behaviour cash modifiers first, then `if allowDoubleCash && model.doubleCashAllowed &&
   cashManager[player].doubleCash: c += c`.
2. `Simulation.AddSharedCash(c, CashType, CashSource, tower, allowDoubleCash)` @0x180beeb80. This splits
   `c / playerCount` among the players, doubles each share for players whose CashManager has
   doubleCash, then calls AddCash with allowDoubleCash=0.
3. Starting cash: `Simulation.DistributeCash(players)` @0x180bf00e0 splits `(int)model.cash` evenly
   between players, giving the remainder +1 each to the first players. It then doubles the share of
   each player whose `PlayerInfo.doubleCash` is set, when `model.doubleCashAllowed`. **Starting cash
   is doubled.** This is the only place that sets `Simulation.WasDoubleCashUsed` (+0x2c0).

**The allowDoubleCash argument at each call site** (read from the disassembly):
- Doubled (1):
  - pops/staged cash: `UpdateStagedCash` @0x180bfc570 -> AddSharedCash(..,1)
  - `DistributeCash` (bloon) `PostDegrade` @0x181328e30
  - round-end income: `BonusCashPerRound.OnRoundEnd` @0x181245c70
  - `GiveCashOnBloonHit.Damage` @0x18132e880
  - `Cash.Pickup` (shared path) @0x180fbf2c0
  - `PerRoundCashBonusTower` (shared) @0x1810a6c60
  - `GainCashAction` @0x18138a680
  - `RoundSkipBehavior` @0x1813933d0
  - `UnityToSimulation.AddCash_Impl` @0x1807d3790
  - `DepletionToCash.Pickup` @0x180fdd9a0
  - `SkimBloons.OnBloonCreate` @0x1810c0e60
  - `VigilanteTowerBehavior.OnBloonLeaked` @0x1810eb180
  - `BossRushManager.GiveCashReward` @0x181246420
- Model flag:
  - `Cash.Pickup` (direct path, farm bananas and similar): `CashModel.isDoubleable` (+0x4b)
  - `GiveCashOnPop.PreDegrade` @0x18132eeb0: `GiveCashOnPopModel.allowDoubleCash` (+0x4c)
  - `CashIncrease.OnBloonDamaged` @0x181030eb0: `CashIncreaseModel.allowDoubleCash` (+0x40)
- Not doubled (0):
  - `TowerManager.SellTower` @0x180e251a0 (sell value)
  - `Bank.Collect` @0x1810206a0 (both adds)
  - `ImfLoan.Activate` @0x181169b80
  - `CashPerTowerInRange.Activate` @0x181155630
  - `CashPerTowerInMakeshiftArea` @0x181031130
  - `Nourishment.Cast` @0x1812fe080
  - `PerRoundCashBonusTower` (direct AddCash) @0x1810a6c60
  - `EndOfRoundCashBoostBehavior` (artifact) @0x181388580
  - `AwardCashOnRound` (all 3) @0x181245a30/ab0/b10
  - `SendCash` @0x180bf8ad0
  - `PropManager.SellProp` @0x181280440
- `ContinueAction_Impl` @0x1807d5920 passes a register value (not traced).

**Co-op:** per player. Each peer's own `PlayerInfo.doubleCash`, which travels in the lobby's
`CoopPlayerInfo.Info`, decides that peer's CashManager flag. Shared income is split first, then each
recipient's share is doubled on its own. `GameModel.doubleCashAllowed` is the same on every peer.

## Fast Track

**IsFastTrackAllowed.** ReadonlyInGameData @0x180e0a2c0 and the static `InGameData.IsFastTrackAllowed(mode,
gameType, subGameType)` @0x180dfee70 require:
- `selectedMode` not "Deflation" and not "Clicks"
- `gameType != Quest(6)` and `subGameType != Rogue(15)`
- with a dcModel: `!dcModel.disableFastTrack` (+0x75) and `!IsCreationMode`

**`UI.ApplyFastTrack(Btd6CoopGame coopGame, GameModel gm)`** @0x18084b0c0 is called from LoadGameEnumerator
before the bridge and simulation are built. It returns early when:
- the game isn't allowed (above)
- `gm.bossRankedMode` (+0xa9) is set
- the switch is off. Single player reads `ProfileModel.fastTrackActive` (+0x372). In co-op it reads
  `PlayerInfo.fastTrack` (+0x79) of the first `coopGame.AllPlayers` entry (interface slot 15,
  then a generic helper @0x181bab970, probably First()).
- `skip < 1`

Otherwise:
- `skip = (int)((gm.endRound - gm.startRound) * 0.25)` (const @0x1843efd0c);
  `newStart = Math.Min(startRound + skip, endRound)`.
- For each skipped round `r = min(startRound - 1 + i, roundSet.rounds.Count - 1)`, with
  `m = incomeSet.IncomeMultiplierForRound(r)`:
  - `total += m * Σ BonusCashPerRoundModel.GetCashForRound(r)` (@0x1813d5f40, gm behaviors)
  - for each bloon group in the round: `total += GetTotalLayers(bloon) * m * group.count * Π(bloon
    behavior float at +0x30)`. The generic behavior type is not resolved; it is probably a cash
    multiplier model.
  - `xp += Simulation.GetXpForRound(r)`
- `gm.cash += (int)(total / 500) * 500` (rounded down to $500 steps; const @0x1843f0098).
- `gm.startRound = newStart`.
- In co-op: `xp /= coopGame.NumPlayers`.
- Adds `HeroXpInjectionModel("FastTrackXp", xp, 0, true)` to `gm.behaviors`.
- Sets `gm.wasFastTrackApplied` (+0xd8) and fires a static event.

The caller then runs `MapLoader.SetStartRound(gm.startRound)`. Lives are not changed. Because
`gm.cash` is raised before `DistributeCash`, **Double Cash also doubles the fast-track cash**.

## Turning them on for a run (recorder)

LoadGameEnumerator reads the local profile (`Btd6Player.Data`, ProfileModel) when it builds the
local `PlayerInfo` (`PlayerInfo..ctor(hero, names, doubleCash, fastTrack)` @0x1813c5b90). Set these
before `UI.LoadGame`:
- Double Cash: `ProfileModel.inGameSettings.doubleCash` (ProfileModel+0x2a8, then InGameSettings+0x10).
- Fast Track: `ProfileModel.fastTrackActive` (+0x372). `unlockedFastTrack` (+0x371) is not read in
  this flow.
- The flow doesn't check `PurchaseModel.PurchasedDoubleCashMode`; only the settings UI depends on it
  (not decompiled).
- The game must also pass IsDoubleCashAllowed / IsFastTrackAllowed (not CHIMPS, not a Race, no dcModel
  that disables it).
- Restore the profile settings afterwards; they are saved user settings.

Open: the ContinueAction double flag, the generic bloon behavior type in the fast-track sum,
the "first player" helper @0x181bab970, and the ChallengeType values in IsCreationMode.

## In the clone (2026-12-17)

- P-DOUBLECASH (RRBTD6_NO_DOUBLECASH), renderer/src/game/double_cash.rs: `apply_double_cash`
  (allowed: not CHIMPS, no challenge `disable_double_cash`), `earn_x2` / `earn_for_x2` / co-op
  `coop_credit_x2` for the allowDoubleCash=1 sites (pops staged and unstaged, Village
  CashIncrease extra, GiveCashOnPop, MOAB takedown worth + its GiveCashOnPop, skim, Vigilante
  leak, the round bonus, PerRoundCashBonusTower's shared part, Cash.Pickup's
  distributeBonusIncome part). Decoded 58.2 data: every GiveCashOnPopModel (56) and
  CashIncreaseModel (40) has allowDoubleCash true; every CashModel isDoubleable false (farm
  bananas' own value never doubles). Not doubled: sell, bank, IMF loan, Jungle's Bounty, area
  cash, Bloonscrapper scrap-to-cash (not traced: its AddSharedCash flag is open).
- P-FASTTRACK (RRBTD6_NO_FASTTRACK): `apply_fast_track` before `apply_double_cash`, and the
  "FastTrackXp" hero XP injection on each player's first hero (amount - the hero's base cost).
  INFERRED: TowerModel.cost is the clone's base cost (difficulty scaling of the model not checked).
- Co-op: `PlayerProfile.double_cash` / `fast_track` (protocol 33); each player's own Double Cash,
  the lowest slot's Fast Track, XP / player count.
- Harness: `# double_cash 1` / `# fast_track 1` (SimRecorder options `double_cash` /
  `fast_track`, scenarios extras_*).
