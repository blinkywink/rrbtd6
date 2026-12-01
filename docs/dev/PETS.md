# Trophy Store pets (TowerPet items)

What a pet is and how it moves, from the game's code (Steam build; decompiled with
tools/il2cpp/decompile.py, files under research/dumps/decomp/Wander). Implementation notes for
renderer/src/trophy_cosmetics.rs and the pet drawing in main.rs.

## Data (game/trophy_changes.json, type "TowerPet")

`Assets.Scripts.Data.Cosmetics.Pets.Pet`: towerId, skinId, isFlying, display (prefab GUID), behaviours
(managed references, exported inline with "class"). All 44 pets have the same five behaviours:

- **Wander**: stayInArea, speed, innerRadius, outerRadius, idleTimeMin, idleTimeMax (seconds),
  motionCurve (AnimationCurve), startAtTower, useSyncedRandom.
- **PetCreateEffectOnPlace / PetCreateEffectOnSell**: effect (prefab GUID), lifespan.
- **PetCreateSoundOnPlace**: sound, delay (seconds).
- **PetCreateSoundOnIdle**: sound1..4, idleMin..idleMax (frames between sounds).

Exclusivity groups are per tower ("DartMonkeyPet"): one pet per tower kind.

## Wander (Assets.Scripts.Simulation.Towers.Pets.Wander, simulation side, 60 frames a second)

Fields: state (0 none, 1 Idle, 2 FindTarget, 3 Movement), elapsedMovementTime, totalMovementTime,
totalRotationTime (frames), startPosition, targetPosition, startRotation, targetRotation (degrees),
leaveIdleIn (frames). Random: the simulation's synced random when useSyncedRandom, else its unsynced
random (`BufferedRandom`, a different stream per player: pets never had to match between players).

Constants read from GameAssembly: 0.5, 1, 60 (frames per second), 5, 100, 4, pi, 720.

- **OnPlace / StartWander** (@0x180c33e80, @0x180c34940): only from state 0. startAtTower: the pet
  starts on the tower's position. Else up to 100 tries of FindInitialPosition(tower, innerRadius);
  the first success places it (all failing: it stays where it is). Then SwitchState(Idle).
- **FindInitialPosition** (@0x180c33410): angle = NextDouble * 2pi; point = tower + (cos, sin) *
  innerRadius. Fails if !Map.IsPointOnMap(point). With stayInArea: fails if the segment from the
  pet's position to the point crosses any map Area (Area.Intersects); else succeeds.
- **Entering Idle** (EnteringState 1, @0x180c33300; BeginIdle): leaveIdleIn = random.Next(
  (int)(idleTimeMin * 60), (int)(idleTimeMax * 60)); display animation state 0 (idle), the
  animator's pet-idle bool set.
- **Idle** (Process, state 1): if leaveIdleIn >= 0: leaveIdleIn -= 1; at < 1 SwitchState(FindTarget).
- **FindTarget** (state 2; FindTargetPosition @0x180c33730), each frame until it succeeds:
  - r = sqrt(NextDouble); angle = NextDouble * 2pi;
    target = tower + (cos(angle), sin(angle)) * r * outerRadius.
  - Fails if !Map.IsPointOnMap(target).
  - innerRadius > 0: the segment pet -> target against the circle (tower, innerRadius)
    (Math.FindIntersectionLineCircle); with 1 or 2 intersections, target = the first one.
  - stayInArea: if the map area at the pet's position isn't the tower's own area (areaPlacedOn),
    the segment starts at the tower instead; then every map area clips it: Area.IntersectsClosest(
    start, target, ref target).
  - target += normalize(start - target) * 5 (5 units back towards the start).
  - Succeeds when |target - start| squared >= 100 (at least 10 units). Then startPosition = the pet's
    position, targetPosition = target, SwitchState(Movement).
- **Entering Movement** (EnteringState 3; BeginMovement @0x180c32fc0): animation state 1 (walk), pet
  idle off; elapsed = 0; d = target - position; totalMovementTime = (int)(|d| / speed * 60);
  startRotation = the pet's rotation, targetRotation = Vector2.Rotation(d) (degrees);
  totalRotationTime = min((int)(|target - start rotation| / 720 * 60), totalMovementTime).
- **Movement** (state 3; ProcessMovement @0x180c33ff0): elapsed += 1 (the old value compared):
  while old <= totalMovementTime: animation state 1; position = LerpUnclamped(start, target,
  motionCurve.Evaluate(Clamp01(elapsed / total))); rotation eased from start to target by
  EaseRotation(Clamp01(elapsed / totalRotationTime)) (the lerp itself is inlined:
  INFERRED Mathf.LerpAngle). After that: state Idle (as Entering Idle).
- **EaseRotation** (@0x180c332c0): t < 0.5: 2t^2, else (4 - 2t) t - 1.

## Here

renderer/src/pets.rs has Wander step for step (with Polygon.IntersectsClosest @0x180f22d00,
Area.IntersectsClosest @0x180f48fd0, Area.Intersects @0x180f494b0 and Math.FindIntersectionLineCircle
@0x180f1efb0); main.rs steps every tower's pet by simulation frames and draws it. Models in
models/pets (export_trophy_changes.py export_pets), the place / sell effects in effects/.

INFERRED: the random stream (the game's unsynced one differs per player anyway), the rotation lerp
(Mathf.LerpAngle with EaseRotation), the map areas as map.json has them (a map
event switching one doesn't move them). Sounds: PetCreateSoundOnPlace (@0x180c23830) and PetCreateSoundOnIdle (@0x180c23590: Next(0, 6), 0..3 sound1..4, 4 and 5 sound1; INFERRED a new delay after each). Not done: isFlying heights.

## Look

The pet displays aren't in the Generated (flattened) bundle: they draw with their own materials,
all `NinjaKiwi/SimpleUnlitOutline` without the BAKED_MESHES keyword and without an `_Outline` float
(the shader has none: its properties are `_MainTex` and `_OutlineColor`). Its outline pass's
keyword-free variant (DXBC, pass 0 / 1) pushes each vertex out by 0.7 x view normal x vertex
colour alpha x `_OutlineColor.a` and fills it with `_OutlineColor.rgb`. Most pet meshes have no
colours (read as white: alpha 1); the Frog's and the Sheep's have UNorm8 ones, alpha 0 where a
part has no outline. export_animated.py writes that per vertex into outline.bin (meta
"vertex_outline"); before, every pet exported with width 0 (no outline).

Eleven displays carry particle systems (the Fox's burning tail, the Tortoise's torch, the Rubber
Duck's and Narwhal's wakes, the Wolf's wisps...): export_particles.py `pet:<prefab>` exports them
to effects/pet_<display>, drawn on the joints they hang from (attach.bin) like a tower tier's.

The Chameleon is the exception: `BTD6/ChameleonShader` (body lerp(_MainTex, _SecondTex, _Lerp), _Lerp
0 on its material) draws its outline itself in an ExtraPrePass (ZWrite Off, Cull Back, before the
body): each vertex out along its object-space normal by `_OutlineColor.a` x 0.0016 (the root bone's
scale makes that 0.79 world units), filled with `_OutlineColor.rgb`.

## Animations

Wander only drives the display's Animator: `DisplayNode.AnimationState` sets the "State" int (1 while
moving, 0 idle) and `UnityDisplayNode.SetPetIdle` the "PetIdle" bool (CommonParameterNames.kPetIdle;
only the Possum has it). Every clip choice is in each pet's own controller
(tools/assets/export_pet_animators.py -> models/pets/<display>/animator.json): an entry state (Placement /
DropIn), Idle and Movement sub-state machines, and `AnimatorRandomIdleSelector` state machine
behaviours (@0x1804dcff0: on entering their state, "Idle" = the first cumulative weight above
Random.value; missing weights are weightOverrides[0] x 0.03, @0x1804dcc50) picking which fidget the
idle state jumps to; the Dad of Quincy's `AnimatorRepeat` (@0x1804dd250) counts repeats in its
"IsRepeating" bool. pets.rs `PetAnimator` runs that graph (one transition per frame: the first whose
conditions hold and whose exit time has passed; selectors at 30000+) and crossfades over each
transition's duration (fixed seconds, 0.1-0.25 s; every pet transition has interruption source
None and offset 0): both states play on, the new one's weight rising linearly. INFERRED: the
two poses' vertices are lerped (Unity blends the bones before skinning).
