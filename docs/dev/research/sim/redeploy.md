# Support Chinook "Redeploy" (Heli Pilot 0-4-0 / 0-5-0): decomp design note

Status 2026-12-10: design only, nothing ported. All addresses live 58.2
(tools/external/ghidra_tmp/methods_live.tsv); decompiles in research/dumps/decomp/Redeploy/,
HeliMovement/, RedeployMutator/, RedeployModel/, TowerManager/. The clone today maps RedeployModel to a
Darkshift with radius 0 (tools/assets/build_game_data.py ~2854: "the pad moves to any picked spot"),
i.e. it teleports the heli itself. That is the pre-58 behaviour and is wrong for 58.

## Field map (research/dumps/field_offsets.json)

Redeploy (Simulation...Abilities.Behaviors.Redeploy): +0x60 ability (AbilityBehavior), +0x68
redeployModel, +0x70 targetTower, +0x78 placeholderTower, +0x80 heliMovement, +0x88 airUnit, +0x90
doorGunner, +0x98 isMovingToTower, +0x99 isRedeployingTower, +0x9c redeployStartLoc (Vector2), +0xa4
towerSuspendedFrames, +0xa8 pausedAbilities, +0xb0 pausedAttacks, +0xb8 temp, +0xc0 rData
(Abilities.CustomInputData: +0 objectIdValue, +4 vector2Value, +0x10 vector2ValueArr).
Statics (+0xb8 of the class): +0 towerBanList, +8 upgradeBanList, +0x10 pausableAttackList.
RedeployModel: +0x40 effectOnRedeploy, +0x48 towerSuspendFrames, +0x60/+0x68/+0x70 activate / pickup /
dropOff sound, +0x78 isDoorGunnerActive, +0x80 mutator. Every 58.2 RedeployModel: effectOnRedeploy null,
towerSuspendFrames 0, isDoorGunnerActive false (MK DoorGunnerModModel sets it, tools/assets/mk_mutate.py).
Tower: +0x21 isDestroyed (RootObject), +0x48 behaviors, +0x90 display (DisplayBehavior), +0xbc IsSuspended
(sim-fixes-done P-TEMPLE), +0x197 isBeingRedeployed, +0x1a0 towerModel, +0x1e8 areaPlacedOn.
TowerModel: +0x30 baseId, +0x70 tiers, +0x78 towerSet, +0xa8 areaTypes, +0xc0 footprint, +0x108
isSubTower, +0x134 isParagon. Ability +0xa8 hideAbility; AbilityModel +0xa0 cooldownFrames.
HeliMovement +0xa0 customMovement; CustomMovement: +0x10 targetTower, +0x18 ignoreTargeting, +0x19
isActive, +0x1c position, +0x24 dontStrafe, +0x25 onlyMoveDuringRound.
FootprintModel +0x30 doesntBlockTowerPlacement, +0x31 ignoresPlacementCheck.

## 1. State machine

Input: one ApplyCustomInputData (@0x1811841f0) stores rData (tower Id + drop point); then
Ability.Activate -> Redeploy.Activate.

**Activate @0x181184110**: targetTower = TowerManager.GetTowerById(rData.objectIdValue); if found,
StartRedeploy(rData.vector2Value). No IsBanned check here (the UI's validTowerIds filtered it; Process
checks next). Then, only if model.isDoorGunnerActive: DoorGunner (GetBehaviorInDependants<DoorGunner> of
the heli, get_DoorGunner @0x181189a10) ability's CooldownRemaining = this ability's
AbilityModel.cooldownFrames (+0xa0; disasm: movss xmm1,[rdx+0A0h]). The Redeploy cooldown itself is the
ordinary Ability.Activate one (spent even if the target is null or turns out banned).

**StartRedeploy @0x181188ea0** (point p): SpawnRedeployEffect (@0x181188cf0; effectOnRedeploy null: nothing).
area = Map.GetAreaAtPoint(p) (null: NRE, no area -> nothing more); z = area.GetTerrainHeight.
- airUnit != null (the Chinook): redeployStartLoc = p; fake = CreateFakeTower (@0x1811843a0: a new
  TowerModel with the target model's footprint Clone and areaTypes copy, +0x48 float copied (OPEN: field
  name)); placeholderTower = TowerManager.CreateAreaPlaceholderTower(fake, (p, z), area.Id, heli owner)
  (@0x180e1f190: a new Entity with TransformModel at (p,z), AddBehaviorFromModel(fake) -> Tower,
  OnAreaChanged hook, set_AreaPlacedOn, set_owner); placeholder display ScaleOffset = static +0x3c
  (display); placeholder.towerModel.towerSet = target's; isMovingToTower = 1;
  HeliMovement.SetCustomMovement(target, ignoreTargeting=false, position=(0,0), dontStrafe=false,
  onlyMoveDuringRound=false) (args confirmed by disasm at the PickupTower call 0x181187a7a; same shape
  here); activate sound.
- airUnit == null (no heli; not reachable for Heli Pilot): instant move: SetSelectionBlocked(true),
  DisableTower, AreaPlacedOn = area, PositionTower(p), Z = z, towerSuspendedFrames =
  model.towerSuspendFrames; Process counts it down -> EnableTower, scale back, effectOnRedeploy,
  SetSelectionBlocked(false), targetTower = null. Not needed for the port.

**SetCustomMovement @0x1810587d0**: EndCustomMovement first; ignoreTargeting -> PauseAttacks (not here);
sets targetTower / position / isActive=1 / dontStrafe / onlyMoveDuringRound.
FindCustomMovementDestination @0x181055e90: targetTower != null -> its current 2D position (followed
every frame), else position. EndCustomMovement @0x181055dc0: isActive / ignoreTargeting / dontStrafe = 0,
UnpauseAttacks if it had paused, lastGroupOffset = (0,0).

**Process @0x181188320** (each frame, heli's turn): targetTower null -> return.
- isMovingToTower: target destroyed, placeholder destroyed, or the inline IsBanned rules (section 3) plus
  placeholder.IsSuspended or target.IsSuspended -> EndRedeploy. Else if
  DistanceSquared(airUnit 2D pos, target 2D pos) < 16.0 (constant 0x1843efd2c = 16.0; comiss, strict)
  -> PickupTower(playSound=true).
- isRedeployingTower: target destroyed or placeholder destroyed -> EndRedeploy. Else if
  DistanceSquared(airUnit, placeholder) < 16.0 -> DeployTower.
- No timer besides towerSuspendedFrames (0 on every model). Process does NOT move the carried tower
  each frame (no PositionTower in it; see OPEN).

**PickupTower @0x1811879d0**: isMovingToTower = 0, isRedeployingTower = 1 (one word store 0x100);
SetCustomMovement(placeholder, false, (0,0), false, false); DisableTower; from = target 2D pos;
target.isBeingRedeployed = 1; SetSelectionBlocked(true); target.AddMutator(RedeployMutator, time -1);
AreaPlacedOn = ObjectId.Invalid; target Z = heli Z; PositionTower(target, heli 2D pos); display scale
offsets (target + DisplayBehaviors in dependants, display only); UpdateThrowCache; pickup sound.
Then Map.CanPlace(placeholder pos, placeholder model, placeholder, ...): true -> return (fly on). False ->
placeholder.PositionTower(from) and DeployTower at once: the tower goes straight back where it stood.

**DeployTower @0x181184970**: isRedeployingTower = 0; RemoveMutatorsById("RedeployMutator");
AreaPlacedOn = placeholder.areaPlacedOn; Z = placeholder Z; PositionTower(target, placeholder 2D pos,
true); scale back (display); isBeingRedeployed = 0; SetSelectionBlocked(false); EnableTower;
Tower.OnPlace(target); drop-off sound; analytics counter; placeholder.IsSuspended -> target.Suspend;
UpdateThrowCache; targetTower = null; destroy placeholder; isMovingToTower = 0; EndCustomMovement.
No CanPlace at the drop itself: the check was at pick-up (and the placeholder's footprint reserved the
spot during the fetch).

**EndRedeploy @0x1811864f0**: destroy placeholder; isMovingToTower = 0; if isRedeployingTower and target:
EnableTower, then if the target is not destroyed **TowerManager.SellTower(target)**; isRedeployingTower =
0; targetTower = null; EndCustomMovement.

## 2. The carried tower

- **DisableTower @0x181185020**: (1) GetPauseableAttacks (@0x181186a30): the heli's own Attacks in
  dependants whose AttackModel._name is NOT in pausableAttackList {AttackCash, AttackLives, firstAttack,
  secondAttack, Downdraft, Spawner} -> PauseCount++, into pausedAttacks. (2) every Attack in the target's
  dependants: PauseCount++, into pausedAttacks. (3) every Ability in the target's dependants:
  PauseCount++, hideAbility = 1, into pausedAbilities. (4) TechBotLink in the target's dependants:
  UnlinkTower(target) (not relinked later). (5) target FreezeNearbyWater.isDisabled = 1; (6)
  Simulation.AbilitiesChanged; (7) CreateNearbyWater.isDisabled = 1.
- **EnableTower @0x181185dc0**: pausedAttacks PauseCount--, cleared; pausedAbilities PauseCount--,
  hideAbility = 0, cleared; FreezeNearbyWater / CreateNearbyWater isDisabled = 0; AbilitiesChanged.
- **RedeployMutator** (RedeployModel.get_Mutator @0x1815fd2a0: BehaviorMutator id "RedeployMutator";
  Mutate @0x1815fd3a0): footprint.doesntBlockTowerPlacement = 1 and ignoresPlacementCheck = 1.
- **isBeingRedeployed** (+0x197) set at pick-up, cleared at drop; SetSelectionBlocked (@0x180d14ed0) the same.
- **Placeholder**: a real Tower entity at the drop point with the target's footprint and areaTypes; it
  blocks other placements there during the whole fetch + carry.
- **AreaPlacedOn**: Invalid while carried; the placeholder's area at the drop (so deck / lake / ice areas).

## 3. Bans, cooldown, destruction

**IsBanned @0x181187020** (CanUseAbility @0x181184220: some Tower in the factory list not banned):
destroyed; paragon; isBeingRedeployed; another owner; !Tower.IsSelectable; isSubTower and baseId !=
"Marine"; baseId in towerBanList; upgradeBanList hit; GetBehavior<TowerExpire> and baseId != "Marine";
GetBehaviorInDependants<Darkshift>.shifting (+0x70); baseId "Sauda" and LeapingSword or SwordCharge
virtual +0x8f8 true (OPEN: slot name, presumably IsActive); TowerModel.IsBeastHandlerPet.
Process adds: placeholder or target IsSuspended.
.cctor @0x181189390 (VERIFIED-DISASM, store order): towerBanList = HeliPilot, MonkeyAce, BananaFarm,
MonkeyVillage, MonkeyAcademy, Pontoon, PortableLake, PetRabbitBase, BeastHandler, DungeonStatue, Rosalia,
PortableLakePro. upgradeBanList (banned when every tier >= the triple): MonkeyBuccaneer [4,0,0],
SuperMonkey [4,0,0], Bloonscrapper [0,0,3]. Differences from the clone's door_gunner_banned (powers.rs:71):
Redeploy has no Sheriff, no hero ban, no tier>4 ban; it has IsSelectable, the Sauda rule and the
suspended checks.

Destroyed / sold mid-flight:
- Target destroyed (fetch or carry): next Process -> EndRedeploy (no sell: it is destroyed).
- Placeholder destroyed while carrying: EndRedeploy -> the carried tower is SOLD.
- Heli sold / destroyed: **OnDestroy @0x1811877f0**: if target and pausedAttacks non-empty: EnableTower,
  scale back, SetSelectionBlocked(false); then EndRedeploy (carrying -> the tower is SOLD, its sell value
  paid to its owner); clears its references.
- The player can't sell the carried tower (selection blocked).

## 4. Port plan (onto the Hovercraft code, renderer/src/game/powers.rs hover_turn / door_gunner_*)

Data (tools/assets/build_game_data.py ~2854): emit `redeploy: {helper, helper_invalid, door_gunner_active,
sounds}` instead of the darkshift entry; `crate::data::Ability.redeploy: Option<Redeploy>`.

Tower state: reuse `hover_target` (targetTower while fetching), `hover_carry` (carrying), `redeploying`
(isBeingRedeployed + selection blocked). New: `redeploy_ph: Option<Placeholder { pos, z, area_on, deck,
def }>` (the placeholder; footprint of the target's def), `redeploy_from: [f32; 2]` (unused once
dropped back), and a `redeploy_paused` flag on the heli (its non-listed attacks paused) and on the target
(attacks + abilities paused: the clone already pauses abilities via `redeploying`; attacks must also stop).

HmCustom: add `follow: Option<u64>` (CustomMovement.targetTower): its position re-read every frame (the
door gunner does it by hand: c.pos = p). Redeploy uses pause false, dont_strafe false, only_round false.

Logic: `redeploy_start(h, target, p)` (Activate + StartRedeploy), `redeploy_turn(h)` beside
`hover_turn(h)` (game.rs:26148), `redeploy_banned(h, target)` (section 3), `redeploy_end(h)` (with the
sell), heli removal hook calling the OnDestroy path (next to game.rs:21570's hover_carry cleanup).
can_place must treat a placeholder as an occupied footprint (other towers can't be placed there) and
skip a carried tower (RedeployMutator). Pickup and drop threshold: d2 < 16 (strict), as hover_turn.

Harness (game.rs ~40940): `tabilityat` already carries target and point; when target >= 0 and the
ability has `redeploy`, call `ability_redeploy(t, name, tt, p)`; others unchanged. Co-op: the ability
input must carry both too.

Switches: RRBTD6_NO_REDEPLOY (whole port; old Darkshift teleport), RRBTD6_NO_REDEPLOYPAUSE (heli's own
attacks paused while carrying), RRBTD6_NO_REDEPLOYBACK (CanPlace fail at pick-up -> dropped back),
RRBTD6_NO_REDEPLOYSELL (carried tower sold when the heli / placeholder goes). Check against
scenarios/chinook (tools/mod/make_targeted_scenarios.py) and the heli set.

## OPEN

- CreateAreaPlaceholderTower: whether the placeholder takes an ObjectId / sits in the tower list (affects
  later ids, tower iteration order, CanUseAbility's list). Needs a recording (towers placed during a
  fetch) or Tower.Initialise decomp.
- Carried tower's sim position during flight: Redeploy.Process never repositions it (stays at the heli's
  pick-up position); whether another behaviour (as DoorGunner.Process for the Hovercraft) moves it.
- Tower.OnPlace on the drop: which TowerBehaviors react (CreateEffectOnPlace known; others to list).
- Map.CanPlace argument meaning at pick-up (the 4th-7th args) and why the target's own footprint is
  ignored (RedeployMutator vs the ignore-tower argument).
- Order of Redeploy.Process vs HeliMovement.Process within the heli's turn.
- CreateFakeTower's copied TowerModel +0x48 field; LeapingSword / SwordCharge vtable +0x8f8 slot.
- Support Chinook attack names (which of its attacks GetPauseableAttacks pauses): read from the model data.
- When a placeholder can be IsSuspended (-> target.Suspend at drop).
