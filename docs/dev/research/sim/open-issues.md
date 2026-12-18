# Open issues

<!-- Moved verbatim from docs/dev/HANDOFF.md on 2026-12-02 (handoff split). Historical and
     detailed notes: current status and priorities live in docs/dev/HANDOFF.md. Append new
     findings for this topic here, newest at the end of the matching section. -->

### STRICT STATE COMPARE (2026-11-30)
- MATCH now also needs every frame's cash (F field 4), lives (F field 5, recordings from 2026-11-30),
  bloon health (B field 6), projectile pierce (P field 4; a game projectile with a clone one at the same
  bits) and no frame-count drift. SimRecorder also writes BM lines (every bloon mutator id:removeAt).
- Baseline run (1219 recordings): 53 matched only before; now 1206/1219 (2026-11-30). FIXED: pickups /
  traps spend pierce (CollideBloon); the Full trap's own pierce 500; a PierceSupport % (Shinobi) leaves
  ActivateAttack attacks; "Ice" state counts Arctic Wind's zone slow (Bloon.ice_zone); Paragon money is
  worth / the difficulty-scaled Paragon cost, and CreateTowerAt towers start at worth 0; Takedown cash x the
  round's income multiplier. Open:
  - ninja_050 / 052 / 250, glue_250, mortar_040: MOAB health (unlooked).
    (2026-12-01) glue_250 FIXED: Bloon.Damage -> ExecuteDamageTask -> GetModifiedBloonDamage (VERIFIED-DECOMP
    @0x180fb33b0) adds BloonModel.bonusDamagePerHit (+0xcc; AddBonusDamagePerHitToBloonModel's Mutator.Mutate
    @0x1811cb8e0 raises it) to every Damage, so DamageOverTime ticks (and the zone-exit ticks) take it too: Glue
    Storm's 1-damage CorrosiveDot takes 3 off the MOAB under its DamageBoost (+2). RRBTD6_NO_DOTBONUS.
    (2026-12-01) mortar_040 rt 191: shell 787 expires and its Explosion 995 (radius 20, damage 2, pierce 25) hits MOAB
    446 (centre 43.7 away) in the game, by the back circle (0, -11, r 13.18): with the MOAB's own heading (rot 90,
    moving +x) that circle is 31.6 from the blast (< 33.18). The clone's blast hits nothing: its circle_off uses the
    family rotation `mrot` (kind_rot), which must not be 90 there (another family member's last SetRotation). Same
    family-rotation theme as the DDT bolt note; check kind_rot's value at 190 and who set it.
    (later) Not the rotation: kind_rot is 90 there. It's the broad phase: grid_hit's centre test uses blast radius +
    BloonModel.radius (20 + 21 = 41 < 43.66), while the back circle reaches 24.18 from the centre. TRIED: the
    MOAB's circle extent as the broad-phase radius: mortar_040 MATCH but 634 others break (2409 -> 1776). So the game's
    CollisionGrid reaches this MOAB some other way (its bucket span / the blast's instant first pass).
    TRIED 2: a per-circle grid_hit (each MOAB circle offset tested with its own radius): mortar_040 MATCH again but 636
    break (2411 -> 1776), e.g. wizard_032 rt 218 MOAB health 112 vs clone 110 (pierce 5 vs 4: an extra hit) and
    ability_ace_040 "0 vs 36 throws". Extra MOAB hits are wrong in general: the game's broad phase must be the
    centre test, and this blast reaches 446 through something else (its position, or a second bucket pass).
  - wizard_040 rt 1075: a bloon at 0 health hit again before it goes (pendingDamageTasks, see Obyn).
  - ezili_l10_r40 rt 464 / l20_r80 rt 1087: round-end cash (game +521, clone +141; l20 +1400.2 vs
    +180.2, the difference 1220 = that frame's HX amount at l20).
  - sky_052 (and likely sky_320 / sky_rod_super): an Explosion hits a bloon already at 0 health (as
    wizard_040).
    (2026-12-01) sky_052 rt 436 in detail: Skywarden 0-5-2 shot 896 expires at frame 453 and makes ThunderLightning
    916 (hits Black 889 to 0 health, "HB 889 Black True") and Explosion 925 (model pierce 10, P shows 10.5) at
    889's spot. 925 first collides in frame 454 (H lines after F 453: 889 at 0 health, no pierce cost, then Black
    909 10.5 -> 9.5); 889 stays in the L lists through rt 437. The clone's state at rt 436 has two projectiles
    there, pierce 1.0 and 6.0: its Explosion collided in its creation frame (4.5 spent) and the game's 739 (pierce
    1, z 20, at the same spot) is still listed. Next: when an Explosion made by an expiring shot's on-expire
    projectile first collides, and what removes 739.
    (later) Not timing: the Explosion's pierce. CreateDistanceProjectileOnExhaustFraction measures the tower to the
    shot's Target; the clone found no Target when the shot's hit had destroyed it and used n = 0. Fixed by
    P-PERDISTGONE (RRBTD6_NO_PERDISTGONE): sky_052 and sky_rod_super MATCH, full Mac regression 2347 -> 2349. sky_320 rt 2541 is something else: Windlash arrows 1857 / 1878 (radius 2, 675
    speed, parallel 2.3 apart, made 2539): in the game 1857 hits only Yellow 1383 and 1878 hits Red 1067 and Blue
    1273; the clone's 1857 also takes one of them (game 3 / 2 pierce, clone 2 / 3). Next: the arrows' first-frame
    collision sweep (spawn spot to moved spot) against those bloons.
    druid_upgrades_r30 rt 2310: tornado 1831's first hit (no damage) a frame apart.
    (2026-12-01) Detail: 1831 (pierce 60, radius 7, made 2309 at (-121.04, -33.17), PT 1742 valid) hits its Target, Black
    1742 at (-140.32, -22.9), 22.7 away, in its first pass at 2310 (H 1831 1742 1 59) before shot 1860 pops it. The
    clone's tornado (uid 115) has no Target and its grid query at its prev spot finds no candidate. Next: how the
    tornado meets its Target at that distance (a Target-collision behaviour on the Druid's tornado, or its emission).
    (later, 2026-12-01) Not a Target rule: projectile ORDER. All five weapons threw at 2306 (animationOffset 3) and
    released at 2309; the game made them as Weapon (1757-1813), Lightning (1821), Tornado (1831, attack 1),
    BallLightning (1847), SuperstormTornado (1860): W index order (attack 0: Weapon, Lightning, BallLightning,
    Superstorm; attack 1: Tornado) is NOT the release order. The release follows the process list: Lightning came with
    the 2xx upgrade, the Tornado Attack with 3xx, BallLightning 4xx and Superstorm 5xx are weapons added to the kept
    attack 0 later (P-NEWWEAPONS' weapon_born stamps). So the Tornado collides before the Superstorm and gets Black
    1742 first. The clone emits attack 0's weapons, then attack 1, so its Superstorm (uid 113) pops 1742 before its
    tornado (uid 115) looks. Fix to do: release delayed throws (and fire weapons) in stamp order across attacks
    (weapon_born / attack_born), i.e. the towers_phase attack loop iterating (attack, weapon) by process-list stamp.
    FIXED (2026-12-01, HYPOTHESIS P-RELEASEORDER, RRBTD6_NO_RELEASEORDER): after a tower's attack loop the shots it made
    that turn are stably reordered by their weapon's stamp (weapon_born, else attack_born) when it has several attacks
    and a young weapon; uid / cseq handed out again in that order. druid 35/35; full regression nothing lost (the
    Sanctuary map recordings that differ are the map-features agent's work in progress: they differ with it off too).
  - combo2_big rt 410: StickyBombExplosion (model pierce 10) has 13 in the game (Stronger Stimulant's +3?);
    adding pierce_all to effects[].projectile didn't change it (the clone's 10 comes another way) and
    pushed combo7_lotus to 13 where the game has 10: reverted (RRBTD6_NO_PIERCEEFFECTS draft).
  - combo_abilities rt 243: Berserker Brew (+1 dmg, 40 shots) still on shot 751 in the clone, off in the
    game (739 does 3, 751 does 2 to ZOMG 516); one state frame.
  - map_haunted_beast_402_r60 rt 3135: a Zebra-regrow pop's cash, game +19.000000476837 (f32 just above
    19, as 95 x 0.2f32 in f32), clone +19.0.
  - Grand Sabotage FIXED (ActivateDamageModifierSupportZoneModel, kind tag_damage). DanD's level-11+
    zone of that type has a DamageModifierForBloonStateModel with no states (bloonStates []): no effect
    in dand_l11-l14, left unported.
  - map_sanctuary_rosalia (hero_maps_bm) rt 474: Kinetic Charge 212 spends its pierce a frame early in
    the clone (bloons agree).
- Lives set pending/lives (2026-11-30, 41 recordings, one late-round scenario per tower set, F lines with
  lives + BM lines): 41/41 strict after two fixes it found: abilities' livesCost (Sacrificial Totem 10)
  and Hex pops paying every layer (ezili_l10 rt 464). Add `lives` to the regression run.
- Lives batch 2 (pending/lives, +34: every hero *_l20_r80 and *_l10_mk): FIXED Benjamin's Skimming
  (SkimBloons.OnBloonCreate, +1 a spawned bloon) and a Trojan-stripped bloon leaking its own leakDamage
  only (benjamin_l10_mk). lives 72/75 + those. OPEN dand_l10_mk rt 3062: Green 963 (a Black's copy, last
  hit at 2422 by LightningProj 1271, no BM statuses at all) leaks for 2 lives in the game, 3 in the clone;
  later Green leaks cost 3 on both sides. Look at GetModifiedTotalLeakDamage for a copy (its lowestLayer /
  layer bookkeeping; 2026-11-30 later: likely 1 extra shield point instead, see below). Not ReduceLeakDamage (the Taunt's 0.5 mark isn't on it); a draft for that mark
  (half, ceil) changed nothing here and was dropped.
  (2026-11-30, LEAKDBG on a Mac copy) The clone's Green has lowest 3 = its layer (no regrow), so a leak counted to
  lowest (as cash_in_paid) changes nothing. Likelier the shield: the MOAB at rt 1898 (the round 39 -> 40 frame) costs
  616 before the shield in the clone, 591 after in both, so a 25 shield empties there. A 2-life Green means the game
  had 1 shield point again by 3062. ShieldPerRound.OnRoundStart (@0x180f29c40) is the clone's rule (skip when
  Simulation +0x260 hasTakenLeakDamage). So check which round the 1898 leak counts for in the game (before or after
  RoundStart in that frame) and the MK shield numbers (mk_shield: starting / max / perRound).
- (2026-11-30 later) Ruled out for the DanD shield family: ProjectileCreateShieldOnPop is only on DanDMonke
  19 / 20 (shield_on_pop [1, 100]), and DanDMonke 10's model graph has no behaviour type naming shield /
  lives / leak / health. dand_quad (map_quad_dand_l10_r40, level 10, no knowledge, CHIMPS) still
  absorbs 5. Next: GameModel / the CHIMPS mode's shield fields, and DanD's level 1-10 abilities.
  No shield exists there without knowledge (modes: no shield fields; mk_sim empty), so read the 6 as
  LEAK DAMAGE instead: 6 = Black 1 + ONE Pink 5 (the clone's 11 = 1 + 5 + 5). Look at
  Bloon.GetModifiedTotalLeakDamage / leak-damage children walk for a bloon a DanD effect touched
  (or a child already counted / despawned that frame), not at shields.
  FOUND (decomp research/dumps/decomp/Bloon/GetModifiedTotalLeakDamage@180fb3710.c): the leak is
  BloonDegradeStepper.GetStep(bloon).GetEffectiveHealth(), the CURRENT DEGRADE STEP's effective health,
  not a children sum. A Black's single chain Black>Pink>Yellow>Green>Blue>Red is exactly 6 layers: the
  game's 6 for Black 411, while 434 cost 11. Next: decompile BloonDegradeStepper.GetStep /
  BloonDegradeStep.GetEffectiveHealth and see why 411's step (spawned 871, never hit) differs from 434's
  (a step cache keyed by model, a shared stepper reset by a DanD effect?). The same rule likely gives
  dand_l10_mk's Green leaking 2 vs 3.
  Decompiled both (research/dumps/decomp/BloonDegradeStep/GetEffectiveHealth@180faf9f0.c,
  BloonDegradeStepper/GetStep@180fc7e10.c): GetStep looks the step up by the bloon MODEL NAME
  (bloonDegradeStepsByName); GetEffectiveHealth = maxHealth + every descendant step's, computed ONCE and
  cached in the step (effectiveHealth != -1). So a plain Black is 11; 411's 6 means its model name maps to
  a step whose chain has one Pink (a different Black model, e.g. one made by a mutation / DanD effect), or
  the cached value was computed while that model's children list was different. Check 411's model name in
  the recording (M / PO lines around its spawn at 871) against 434's.
- dand_l10_mk extra shield point (2026-11-30): set_Shield (@0x180b534e0) is called only by
  MapSaveLoader.LoadMapSaveData and ProjectileCreateShieldOnPop.OnBloonDegrade (ported; DanD 19-20 only).
  GainShieldOnAttackModel is SwordOfPower's. So the point comes from a direct write to the shield field
  (TakeDamage / ShieldPerRound inline) or the leak value; next: xrefs on Simulation's shield field.
- (2026-12-02, [read] run) dand_l10_mk rt 3062 / dand_quad rt 1281 port plan. Read Bloon.Leaked (@0x180fb48b0) and
  Simulation.TakeDamage (@0x180b50840, re-read in full). Leaked: leak = BloonModel.GetTotalLeakDamage ->
  CalcDamageFromBloon; Tower.OnPreLivesLost per tower, LeakDamageMultiplier.CheckMutator (if any true the leak is
  recomputed), then Tower.GetModifiedLeakLivesLost per tower, CalcDamageFromBloon again, then
  max(x, 0) -> TakeDamage(leak x the product of the bloon's behaviours' multipliers (type at +0x130 check)).
  NEW: Simulation has TWO shields: shield (+0x270) and extraShield (+0x278). TakeDamage order: shield > 0 or
  extraShield > 0 enters the shield branch: shield -= dmg; if shield < 0 the overflow goes to extraShield
  (extraShield -= overflow; a still-negative extraShield zeroes and its overflow hits health); shield is then
  set to 0. NOTE the branch is entered when only extraShield > 0 (shield 0): shield goes to -dmg, overflow = dmg,
  so extraShield absorbs it. The clone (game.rs ~29455) models shield only ("extraShield is never set here").
  No decompiled Simulation method writes +0x278 (set_Shield writes +0x270 only, capped by GetModifiedMaxShield =
  maxShield + max(maxShieldMods)); RoundStart / RoundEnd / ResetHealth don't touch it either. So who fills
  extraShield is the open question; the missing 1 point (dand_l10_mk) and 5 points (dand_quad, no knowledge)
  fit extraShield, not leak math. PORT PLAN: (1) find the writer: grep the decomp for stores at +0x278 on a
  Simulation (candidates: ProjectileCreateShieldOnPop / Bloon.Degrade / Tower sell or Mana Shield code via a
  KonFuze set_Value on `extraShield`; also the Simulation constructor and MapSaveLoader); (2) add
  `extra_shield: f32` to Game, applied in the leak path exactly as TakeDamage above (shield first, then
  extra, then health; noLivesLost bookkeeping unchanged); (3) set it where the writer does, behind
  RRBTD6_NO_EXTRASHIELD; check with `sh tools/rec/compare.sh lives` and mk_up (dand_l10_mk, dand_quad).
- FIXED round-end / leak cash family (2026-11-30): Desperado's Vigilante (OnBloonLeaked pays 2x worth,
  GetModifiedLeakLivesLost caps Rainbow-and-under leaks at 1, lives-lost hooks only on a real loss).
- Mermonkey damage multiplier (mermonkey_040_mk rt 623, mermonkey_050_mk rt 607): no statuses on the MOAB
  (BM), base 8 + Moabs 8 (040) / 15 + 15 (050); the clone's hit is 17.6 = 16 x 1.1 / 33.75 = 30 x 1.125, the
  game's 18 < d <= 19 / 37.5 (= 30 x 1.25). Look at the Mermonkey damage scaling the clone applies (where the
  1.1 / 1.125 come from) against the game's. Found: ScaleDamageWithTime (scale_damage [1, 0.75, 3]):
  GetDamageMultiplier (VERIFIED-DISASM @0x180cd98c0) = clamp(base + (Simulation.time - startedAt + 1) x
  scalePerSecond / 60, low, max); Initialise (@0x180cd9a10) sets startedAt = Simulation.time and base = the
  model's +0x38. The game's multiplier fits 20 frames (050) / 10-15 (040) where the clone's pr.age gives 10 / 8;
  adding just the +1 breaks mermonkey_032, so the clone's age start differs (a pooled object's Initialise, a
  returning trident's restart?).
- supermonkey_500_mk (mk_t5 / lives, Standard): pop cash +142.5 at rt 290 = three Ceramics x 1.5. BM lines
  show BonusCash on bloons: the Sun Temple's Support group (TempleTowerMutatorGroupTierOne/Two
  Support_15001: AddBehaviorToTowerMutator with BonusCashZoneModel x1.5, stackName TempleBonusCash /
  TrueTempleBonusCash; range = towerModel.range, BonusCashZone.GetRange @0x180c36130). The clone's
  temple_created presets Support's worth to 0; giving it 40001 (with the zone exported into TempleMut)
  turned the zone on but also the group's other mutators, which the game doesn't show (weapon 5 throws
  55 vs 11), so reverted. RESOLVED which group: MonkeyTemple.OnInstaPlacement (@0x180d3fb40) presets the
  4xx model's sets 1/2/4 at the preset and 8 (Support) at 0 (as the clone), and for a tier 5 the 5xx model's
  all four: the zone is the True Sun God's tier-two Support group, which the clone already applies; only its
  BonusCashZone (TempleMut cash_zones) is missing. Semantics from the BM lines (rt 270-290): the zone's
  mutator stays on a bloon while within towerModel.range (70 with knowledge; the MOAB at 69.8 keeps it); a
  degrade that keeps the object (MOAB 1088 -> its first Ceramic) removes it BEFORE that layer's cash (the
  MOAB layer pays 1, not 1.5) and the zone doesn't give it back to that object while it stays in; the new
  children (1727 / 1737 / 1747) get it at the zone's next tick (same frame as made) and pay 1.5 x their
  worth when popped. Needs per-object zone membership (enter / exit), not a range test at pop time.
- Round-end cash family (older notes) (mk_up desperado_022/202_mk +762, supermonkey_500_mk (mk_t5) +190,
  druid_paragon_mk +100, sniper_paragon_mk +200, bananafarm_022/202_mk +22.1): cash stays flat through the
  round on both sides and jumps at the round change. desperado_022_mk rt 1837: MOAB (hp 113, dist 1098 =
  the leak point) leaks; the clone pays nothing (no staged cash), the game 762 = 2 x 381. Lead:
  AbilityCancelLeakModel / ActivateNearbyOnLeakAbilitiesOnAbilityModel (45 / 22 with all knowledge vs
  18 / 11 base): a knowledge pre-leak ability cancelling the leak and paying the bloon's worth.
  supermonkey_500_mk rt 292: the clone stages 380 for the four Ceramics popped that frame, the game 570.
- Mac-only DIFFs are gone: the PC gives the Mac's results (mk_maptowers, t5_maps, mk_t5); RRBTD6_REC_FD
  prints a per-frame sim digest for future platform diffs.
- Game self-nondeterminism: same-seed re-records (pending/hero_maps_bm) of 14 hero_maps DIFFs: the
  game's own bloon states part between launches in 7 (peninsula_psi 2802, cargo_silas 2030,
  erosion_corvus 2462, fourcircles_etienne 1000, resort_etienne 763, encrypted_etienne 829,
  muddypuddles_obyn 1786); past those frames an old recording can't be matched. map_peninsula_psi
  MATCHES its re-record. Reproducible (clone bugs): dand_quad, sanctuary_rosalia, chutes_corvus,
  coveredgarden_corvus, erosion_etienne, endoftheroad_etienne, firingrange_etienne.
- dand_quad (hero_maps_bm, 2026-11-30 later): first difference now rt 1281, lives. Game losses: 616 (MOAB, rt 851),
  then Black 411 (spawned 871, never hit: no HP / M / S lines) costs 6 at 1281 and Black 434 costs 11 at 1283; another
  6 at 2123. The clone charges 11 for both. So 5 of 411's 11 are absorbed: a 5-point lives shield present in a
  no-knowledge CHIMPS game (dand_l10_mk's 25-shield / 1-point puzzle is the same family). TRIED: DanD's Taunt
  (ReduceLeakDamage mark x0.5, ceil) on the leaking bloon: the clone's Blacks carry no effects and the game's 411 was
  never hit, so not that. Next: what gives a shield without knowledge (GameModel / CHIMPS startingShield? DanD level
  1-10 behaviours? set_Shield callers besides ProjectileCreateShieldOnPop) and when it refills (ShieldPerRound).
- dand_quad rt 2684: DanD's lightning (targetLast off) asks for TargetType.random (static 0xa8);
  the game's bounce picks [1736, 1503] skipping 1743 (prev_dist 196.0033, 0.0033 into segment 28).
  (2026-12-01) DONE, HYPOTHESIS P-LTNTPREV: Quad's path 0 is nonTargetable to point 166 (dist 196.14); 1743 is newer
  than the bolt, so at the bounce it still has the flag its last Bloon.Process set (frame-start 196.0033, in the
  tunnel); the clone read it at its moved 196.52. The bounce's nonTargetable test now uses prev_dist for bloons
  newer than the bolt. map_quad_dand (hero_maps, hero_maps_bm) MATCH; full Mac regression 2341 -> 2343.
  RRBTD6_NO_LTNTPREV.

### REGRESSIONS ON THE MAC (2026-11-29)
- Builds / regressions run on the owner's Mac (~/rrbtd6-regress, ssh -i ~/.ssh/verity_mac
  evan@10.1.10.221; sync the repo with `git ls-files -z | tar --null -cf - -T - | ssh ... tar -xf -`, the
  .rec files the same way; RRBTD6_JOBS=8). After a tools/assets/build_game_data.py change, rebuild the knowledge subsets the harness reads (`python -I tools/rec/mk_subset.py build <masks> --force`, the full set ffffffff,3fffffff,3fffff,1fffff,1fff,7fff included) and game_mk_all.json: `python -I tools/assets/mk_mutate.py local_extracted local_extracted/decoded_mk_engine` then `RRBTD6_DECODED=local_extracted/decoded_mk_engine RRBTD6_GAME_JSON=game_mk_all.json python -I tools/assets/build_game_data.py local_extracted tutorial <root>`, compact it, and copy it (and game.json) to the Mac's local_extracted/game (refreshed 2026-11-29; the Mac's was from 11-28; MK counts unchanged). Mac baseline (0.697, with DetMath: sim trig / powf return Windows' CRT bits) matches the PC's except mk_maptowers 24/26, mk_t5 74/75, t5_maps 24/25 (left Mac-only differences, check on the PC before chasing). The root sets (dart, boomerang) aren't copied.

### OPEN one-frame differences (2026-11-28, small leads)
- monkeyace_040_ab_mk / monkeyace_050_ab_mk rt 401: the Ace's PM spot the frame after the ability
  (steps 0.93, 1.12, 0.75, 0.94: two steps' worth over 401 + 402, so only the logged spot at 401 is
  ahead; the non-knowledge ace_040 / 050 match). Look at what knowledge does at Ground Zero / Tsar.
  (2026-12-15, SETTLED as P-GZPMSWITCH, sim-fixes-done.md) Not knowledge: every Ground Zero / Tsar Bomba cast does it
  (types_t*/ace_040 rt 693 -> 694, 2793 -> 2794). The ability's GroundZeroBombBuff.Activate (58.2 @0x181169890) adds a
  tower mutator; the plane is off its path the next Process, as after the boss stun / Glacial freeze mutators. Open:
  which call under Tower.UpdatedModel (@0x180d17cb0) clears the supplier. (The MK recordings more_mk / mkt_military
  ace_0x0 match with the patched game.json alone.)
  (2026-12-02, read lane) What knowledge changes (research/dumps/mk/all.mkdump, MonkeyAce-040/-050 `AbilityModel`):
  only the ability's attack (`ActivateAttackModel`/`AttackAirUnitModel` weapon): projectile pierce +1 (and the
  explosion child +1, Tsar's SlowModel lifespan 480 frames), ability cooldown x0.97 (35 -> 33.95), and the weapon
  rate scaled (99999 -> 87299, rateFrames 5999940 -> 5237947). Nothing touches the plane's PathMovement, speed or
  the AirUnit; the main attack gets Wingmonkey (+1 targetType, WingmonkeyPatternModel, offsetStart 180, faster
  dart, rate x0.873) and the bomb attack pierce +1 / rate x0.873. ActivateAttack.Activate (@0x180e01df0) sets each
  weapon's lastEmission to INT_MIN then Weapon.ApplyStartingCooldown (@0x180c4e660: only if model+0x71, lastEmission
  = now, + startingCooldownFrames - rateFrames when startingCooldownFrames > 0), so the only timing knowledge feeds
  into the ability is the weapon's rateFrames (5237947, not 5999940) and cooldown; neither moves a plane. The game's
  PM at 396-404 is smooth (tpf 0.0019894 constant, steps 0.99-1.00, no kink at 400-402; the recording is the same
  track as mk_t4/monkeyace_040_mk shifted one frame, so nothing happens in the game at the ability). So the lead is
  a clone-side extra/irregular step (the clone's steps 0.93 / 1.12 / 0.75 / 0.94 are not the game's constant 1.0).
  Plan: run the clone on monkeyace_040_ab_mk with the PM dump and print its PathMovement `t` per frame 398-403: if
  its tpf changes at 400-402 the cause is the ability's Process order (an Attack added at the ability activation
  moving/priming the plane, "Attacks the tower has when its plane first moves come before its PathMovement"); if t
  stays linear the difference is the heading/position truncation (TruncateVector2) after the ability's Ground Zero
  (fires from the tower, not the plane). Not a knowledge-model gap.
  (2026-12-02, research lane, plan run; NO PORT, cause pinned down but not its trigger.) The game's PM lines
  of monkeyace_040_ab_mk / _050_ab_mk, frames 399-403: t is linear (tpf 0.0019894368 every frame, so the clone's
  linear t is right; the earlier "steps 0.93/1.12/0.75/0.94" are the GAME's position steps), but at rt 401 the
  plane's heading is `110.843` and x/y are 3-decimal values (-140.636, -105.906) while the on-path frames have
  float-noise values and headings (ace_040 at the same index: `110.84375`, -140.82341, -105.836). That is the
  OFF-path branch of PathMovement.Process (@0x180d58bd0 line ~187-278: step catchUp x speed x DT = 1.2 along the
  heading, TruncateVector2(3), heading truncated to 3 places) which then rejoined in the same frame (onPath 1 in
  the logged line, goal within the step and < 25 deg), so the next frame is on the path again (0.752 step back to
  the circle). So at the START of Process 401 the game's onPath was false. Only two things clear it in the
  decompile: (a) FindCurrSupplier (@0x180d583f0, called every Process via SetupPathSuppliers @0x180d599b0) found
  the current supplier's target id no longer equal to the tower's target id (+0xc8) and re-picked one (onPath = 0,
  tpf recomputed to the same value, t untouched); (b) Process line 61-71: the current supplier's vcall +0x9e8
  returned true (onPath = 0, tpf recomputed, t untouched). The clone has neither (a)'s transient mismatch nor (b)
  (fly_pattern only resets on pm_switch / pattern change). Facts that narrow the trigger: it happens only with
  Monkey Knowledge (the non-MK ace_040/050 ability at rt 120 has no hiccup; no other MK recording has an Ace
  ability, so it is MK + ability at rt 400 -> off-path at 401); MK gives the Ace a 4th TargetType "Wingmonkey"
  (intID -1) plus the Wingmonkey pattern on the attack (mkdump), and Tower.UpdateTargetType (@0x180c19880) is
  the only code that rewrites the tower's target id (callers: Tower.Initialise / UpdatedModel / SetSaveData /
  SwitchTargetSupplierOnUpgrade / Submerge / CreateTower...; none is the ability path in the decompile).
  Open: the vtable slot +0x9e8 of PathSupplier subclasses (CirclePattern has no decompiled override; the slot's
  name is unknown, needs the il2cpp dump of PathSupplier's vtable) and whether the ability activation calls
  Tower.UpdatedModel (MK ability cooldown x0.97 mutation). Without that the one-frame off-path would be a
  recording-fit; not ported. Next step (new read chunk): map vtable +0x9e8 / +0x8f8 of PathSupplier to names.
  (2026-12-02, read lane, slots NAMED; no port.) Vtable offset = 0x138 + 16 x slot (slot numbers from
  `python tools/il2cpp/methods_of.py <Type>`, live 58.0 build; NB research/dumps/methods-all.jsonl and
  addr_map.json VAs are an older build: disassembling or decompiling those VAs gives garbage, use methods_of /
  `decompile.py Type::Method`). So in PathMovement: +0x8f8 = slot 124 = `GetName` (string, first TargetSupplier
  virtual; every PathSupplier subclass overrides it, CirclePattern @0x1810e8530 / WingmonkeyPattern @0x181131670
  just return a cached string literal); FindCurrSupplier compares it (String.Equals) with the target id (the
  PathMovementModel +0x60 string when non-empty, else the tower's +0xc8). +0x9d8 = slot 138 = `GetPathLength`
  (float, the tpf divisor). **+0x9e8 = slot 139 = `PathSupplier.RecalculatePathSpeed`** (bool); the next slot
  140 is `UseTowerPosition` (overridden only by CenterElipsePattern and FigureEightPattern, reads the model
  +0x4c), 141 `GetPathPosition`. Nothing overrides slot 139 in CirclePattern, CenterElipse, FigureEight,
  FighterPilot, PathMovementFromScreenCenter, PathSupplierHeli, TakeOffPath or WingmonkeyPattern (checked slot=139
  in each type's methods_of), and the base `RecalculatePathSpeed` @0x18052be90 is a folded `return 0`. So
  branch (b) of the rt 401 note (Process line 61-71, vcall +0x9e8) is DEAD in 58.0: it can never set onPath = 0;
  the only possible trigger for the one-frame off-path is (a), FindCurrSupplier re-picking because
  GetName(current) != target id, i.e. the tower's +0xc8 target id (rewritten only by Tower.UpdateTargetType,
  which Tower.UpdatedModel @0x180c1a0d0 line 302 calls) changed at rt 400-401. Ability.Activate @0x180df7e20
  and ActivateAttack.Activate @0x180e01df0 contain no Tower.UpdatedModel / UpdateTargetType call (their calls are
  Tower.OnPreLivesLost/OnLivesLost, ApplyStartingCooldown, AddProcess); callers of Tower.UpdatedModel are not in
  the decompiled set (it is reached through the model-updated callback, e.g. a mutator/knowledge re-apply), so
  whether the MK ability path ends in UpdatedModel is still unread. NB `+0x8f8` in ActivateAttack / Attack /
  HeliMovement decompiles is a different class's slot (Attack.SetActiveTargetSupplier etc. call TargetSupplier
  GetName on a TargetSupplier); only the PathMovement uses name PathSupplier slots. Remaining open (needs a
  recording or the Wingmonkey/target-type reads, nothing portable now): which call rewrites the Ace tower's
  target id around rt 400 with MK (Wingmonkey is the 4th target type, mkdump).
  (2026-12-02, read lane, callers of Tower.UpdatedModel / UpdateTargetType; 58.0 VAs Tower.UpdatedModel 0x180d2bc10,
  UpdateTargetType 0x180d2b3c0, PathMovement.UpdatedModel 0x18109fb80, decompiled with decompile.py; 57.4 twins
  @0x180c1a0d0 / 0x180c19880 / 0x180d59ed0 read the same.) NB `xrefs.py` takes the INSTALLED build's VAs: with the
  57.4 VAs it prints nothing. Direct callers of UpdateTargetType (58.0): Tower.Initialise (0x180d21620),
  Tower.LateSetSaveData (0x180d22d90, save load) and Tower.UpdatedModel itself; so at run time it only follows
  UpdatedModel. UpdatedModel has NO direct caller: it is Tower vtable slot 20 (+0x278 = 0x138 + 20*16), called by
  Mutable.ApplyMutation (57.4 @0x180f353b0 ~line 213, and via Mutable.UpdateModelIfDifferent) whenever the mutated
  model differs, i.e. after a mutator add / remove / expiry (AddMutator, RemoveMutator, RemoveExpiredMutators,
  RemoveMutatorsById, CopyMutatorsFrom call ApplyMutation). Ability.Activate / ActivateAttack.Activate add and remove
  no mutator, so an MK Ace ability only reaches UpdatedModel if some mutator on the Ace changes at rt ~400 (none known).
  And even then it cannot move the plane: UpdateTargetType keeps the current id (+0xc8, or lostTargetType +0x208) when
  the model's targetTypes still contain it (`String.op_Inequality(+0xc8, id)` false -> return; Wingmonkey only ADDS a
  4th type), and PathMovement.UpdatedModel only stores the new model at +0x50 (no re-pick, no t reset). So the UpdatedModel
  route is ruled out as the off-path trigger; the rt 401 one-frame diff stays open (needs a recording with PathMovement
  fields logged at 399-402). No port.
- monkeysub_050_mk rt 2205: projectile 3328 (no target at 2204) snaps onto White 3358, a child made
  that frame, in the game; the clone's takes no target that frame.
- map_quad_dand_l10_r40 rt 2685 (2026-11-29): LightningProj 1757 (made 2683, PT Red 1503, 1 bounce
  left) hits 1503 at 2684 and sits at its spot at 2685; the clone's bolt (uid 67, DBGE "DBGAIM
  bounce rt 2684") bounces on to copy 1743 (clone 444) instead, so the Red and the bolt swap spots.
  The game's LG line has the family's shared list as 1740, 1755 (two layers); the clone's has only
  [202]: a sibling bolt of the family claimed another layer in the game (1740, likely one of 1503's
  copies 1736 / 1743 / 1750 made 2681) that the clone's family never claims. Next: list the family's
  bolts and splits at 2683-2684 in both.
  (2026-12-02, read lane, Lightning.Process @0x180cc84d0 / CreateSplit @0x180cc7cc0 / Initialise @0x180cc82d0 /
  HaveAlreadyCollidedWithBloonInLineage @0x180cc80a0 / BloonFilter @0x180cc7c60.) sharedCollidedWith is the
  behaviour's field +0x90, a list of LAYER IDS (Bloon +0x170 layerId; Bloon +0x180 is its lineage list of layerIds,
  Bloon.UpdateLayerId @0x180fb72d0). Initialise does NOT set +0x90 (it sets only lightningModel +0x68), so the list
  comes from somewhere unread (a field initializer / the projectile copy path; no decompile of it in the dump).
  The only place the list is passed on is CreateSplit: the split's Lightning gets `+0x90 = parent's +0x90` (same
  reference), after `+0x198` (the projectile's owner / generation int) is copied and before the split's own Process
  runs. Process (after delayFrames, hitTarget off): GetTargets(BloonFilter, lightningModel +0x30 count, range at
  lightningModel +0xa8 / +0x30 by targetLast); the FIRST valid target becomes this bolt's own Target (SetTarget) and
  its layerId is added to +0x90; every further target gets a CreateSplit(...) (called BEFORE that target's layerId is
  added to +0x90) and then its layerId is added. BloonFilter rejects a bloon when HaveAlready... is true: any id of
  the bloon's lineage list (+0x180) equals any id in the shared list (so a bloon whose lineage contains a family
  layer is skipped, children of a hit layer too), then the usual filter list (+0x178 models). So within a family
  every bolt, split and split-of-split shares ONE list and adds every picked layer to it; a bolt not made by
  CreateSplit (a fresh LightningProj made by CreateProjectileOn*/Emission) is a different family with its own list.
  The clone does the same in `lt_shared` keyed by `lt_group` (game.rs ~9929 / ~10053, extend(layers) for all n
  picked), so the model matches the decompile; the 2685 difference is WHICH bolts belong to one family. Game list
  [1740, 1755] = two layerIds (1740 is a 1503 copy's layer; the layerId of a copy 1736/1743/1750 made 2681 is
  the layer it was made as), so in the game 1757 shares a list with a bolt that picked 1740 (a sibling of 1757's
  family, made from the same contact), while the clone's 1757 (uid 67) has group list [202] alone: its
  `lt_group` came from a different parent. Port plan: print `lt_group` of uid 67 and the bolts around 2681-2683
  (DBGAIM line) and compare with the game's LG lines (the family = bolts whose LG shared lists are the same
  ref); the clone must assign `lt_group` from the parent bolt ONLY in CreateSplit, and must NOT inherit it when a
  LightningProj is made by CreateProjectileOnContact / OnExhaust (DanD's BasePlusLightning); check where the clone
  copies `lt_group` into a child (grep lt_group) and whether a bolt made by a copy of the parent projectile (the
  "projectile copy" path) shares the list in the game (unread: the +0x90 field's initialisation, Lightning
  ctor / Clone not in research/dumps/decomp/Lightning; decompile `Lightning::.ctor` or `ProjectileBehavior::Clone`
  first).
  (2026-12-02, read lane, +0x90 init read on the INSTALLED 58.0 build: the Lightning decomps with `@180cc..`
  addresses are 57.4 vintage, the 58.0 ones are `@180fe9..`/`@180fea..`; I decompiled the 58.0 Process
  @0x180fe9e50, CreateSplit @0x180fe9660, Initialise @0x180fe9c50, UpdatedModel @0x180fea910, OnDestroy
  @0x180fe9e10, .ctor @0x180fea990, BloonFilter @0x180fe9600: same logic as 57.4.) Result, negative:
  * .ctor sets only `hitTarget (+0x88) = 1` plus the Entity base's event list (+0x30); NO `+0x90` store.
  * Initialise = ProjectileBehaviorOnEmit.Initialise (@0x180c897d0: EntityBehavior.Initialise, projectile +0x60)
    + `lightningModel (+0x68)`; UpdatedModel only stores +0x50; OnDestroy only clears effectMaker (+0x80).
  * Process writes +0x80 (effectMaker, lazily from projectile +0x48 GetBehavior), +0x78 (delay), +0x88; reads
    +0x90 with a null test whose null branch is the NRE throw (swi(3)), so a Lightning that reaches its first
    Process always has a non-null list: it is created by the code that builds the projectile / its behaviours
    (not Lightning's own methods; not in any decomp we have, grepping the decomp dir for sharedCollidedWith
    hits only Lightning). CreateSplit (58.0 @0x180fe9660) emits the split projectiles through the model's
    emission (+0x70) using the PARENT projectile's model (+0x158) and, for each emitted projectile i:
    `child.+0x198 = parent.projectile.+0x198`, then `GetBehavior<Lightning>(child.+0x48).+0x90 = this.+0x90`
    (same reference). Nothing else assigns the field, so a root LightningProj made by CreateProjectileOnContact /
    OnExhaust / a weapon has whatever the projectile builder gave it; it cannot share with the parent bolt unless
    that builder passes the parent's list (no evidence of it in Lightning's code).
  * Clone check: game.rs 9929 uses `lt_group == 0 ? own uid : lt_group` (lazy per-root list) and 10114 sets
    `pr.lt_group = group` only on CreateSplit children; 34424 inits 0. That equals the decompile (root = own
    list, split = parent's). So 1757 sharing [1740, 1755] means 1757 IS a CreateSplit child (or parent) of a
    bolt that picked 1740 first. The remaining step is runtime, not reading: print `lt_group`/uid of the
    DBGAIM bolts at 2681-2683 and check which clone bolt CreateSplit-ed 1757 (maybe the clone makes 1757
    as a root from a contact/emission where the game's Process split it: an emission-vs-split difference).
    Tool: `python tools/_tmp_fo.py Behaviors.Lightning` prints a type's field offsets.
- helipilot_040_ab_mk rt 3585 (3 bloon frames from 3588, 2026-11-29): Projectile 8624 (PO 3584, speed
  256.8, D (-0.798, -0.603), PT 7061) and a second one start 0.3 off ((5.30, 12.00) vs the clone's
  (5.01, 12.09)); no W line threw at 3584 (an ability / sub-tower shot). Heli 420's HM rotation
  turns -113.87 -> -111.09 over 3580-3584, then jumps to -127.06 at 3585, so the eject offset's
  rotation is the suspect. Next: which behaviour fires 8624, and its origin.
  (2026-12-02, read lane, EmissionWithOffsets.Emit @0x180c3d170) The rotation is fixed per Emit call, not per emission:
  `rot` (uVar15) is set once before the offset loop = FUN_1824b5050(tower, DAT_184f34ce8) (the tower's rotation getter),
  overridden by param_7's chain +0x60 -> +0x48 -> +0x50 -> +0x60 -> +0x10 (a float, when the chain is non-null), and
  again by the loop over the tower's components at param_6[9] (type DAT_184f730a0; each item's component DAT_184f85750
  gives a spot and a rotation, the LAST valid item wins: spot = FUN_181e23380, rot = FUN_181e23490). Every emission i
  then does offset = model.offsets[projectileCount % n] (+0x28/+0x2c/+0x30), `Vector2.Rotate(offset, rot)`,
  AddDisplaySpaceHeight, and Emission.BaseEmit at tower pos + offset. So two shots of ONE Emit call share `rot`; direction
  (+0x3c false) = normalised (target pos - tower pos), same for all. A 0.8 deg difference between the two offsets
  therefore means either two separate Emit calls (second at a different HM rotation) or the component loop yields a
  different spot/rot (display-node eject point). Port plan: in the clone's emit for helis, compute `rot` once per call and
  apply to all offsets of that call; check whether the clone rotates offset i by a rotation re-read per emission (heli
  rotation moved -111.09 -> -127.06 within 3585). Still to read: FUN_1824b5050, the +0x60 chain owner, the component type.
  (2026-11-29) It is weapon 0 (W 420 0 last 3585, rate 33; PO 3584): two shots, 8617 from (-7.96, 29.55) and 8624 from
  (5.30, 12.00), both D (-0.798, -0.603) at 7061, heli at (11.28, 34.28). The clone's 8617 matches; its 8624 is
  (5.01, 12.09): same 23.07 from the heli, 0.8 deg round (-105.8 vs -105.0). So the second emission's eject offset
  is turned by another rotation than the first's (the heli snapping toward its target between them? HM -111.09
  -> -127.06 that frame). Next: print the clone's rotation per emission of that throw.
  (2026-12-02, research lane) STALE LEAD, can't be tested on this recording any more. (1) The clone now diverges
  at rt 2229, 1350 frames before 3585: Yellow 4051 is blown back by Downdraft for 38 WM steps; the game's 38th
  step moves 0 and it is back on the track at 2230 (dist 427.0092), the clone moves it a 38th time (y -64.12 vs
  -62.46). That is the 58.0 MoveWithWind landing limit (speed x speedMultiplier x 1.2, VERIFIED-DECOMP
  @0x1813535c0, game.rs ~29238) against 57.4's 3 x speedFrames that this Nov-28 recording was made under
  (RRBTD6_WIND57 = the old rule; not run: no env prefix in this runner). helipilot_050_ab_mk differs the same way
  (mk_ab 21/25). (2) The per-emission question is answered from the code: game.rs sets `emit_rot` once per
  weapon throw (~27545; a heli's rotation is `fighter_rot` = hm_rot, read once at the throw) and Emission
  rotates every offset of that throw by it (~34103), the same as the decompile's one `rot` per Emit call. So no
  port: the 0.8 deg gap between 8617 and 8624 cannot come from a per-emission re-read in the clone. If it
  survives a 58.0 re-recording of helipilot_040_ab_mk, the cause is the game's two Emit calls (two throws, or the
  component loop at param_6[9] giving a different rot), which needs the unread FUN_1824b5050 / +0x60 chain.
  (2026-12-02, read lane, 58.0 reads: EmissionWithOffsets.Emit @0x180f3d350, Weapon.Emit @0x180f50450, Weapon.SpawnDart
  @0x180f52e40, FireFromAirUnit.EmitPosition @0x180f96160 / EmitRotation @0x180f96270; the 57.4 Emit @0x180c3d170 has the
  same logic.) Emit is (this, def, eject, target, elapsed, owner, weapon, created, doubleShot). (1) ONE EMIT PER THROW:
  SpawnDart calls Weapon.Emit once (doubleShot 0), then once more per whole 1.0 left in missedRate (`while (1 < missedRate)
  { missedRate -= 1; Emit(..., doubleShot 1) }`); a heli weapon at rate 33 frames has no missed frames, so 8617 and 8624
  are the two offsets of ONE Emit call (the model's loop count at +0x40; the two shots lie exactly perpendicular to the
  throw direction D, i.e. a left and a right gun), not two throws. (2) The offset index is the emission's projectileCount
  (+0x84): `if (!doubleShot && (model +0x4c/0x44 || i == 0)) projectileCount++` before the offset is taken, so a
  doubleShot Emit re-uses the marker the throw just used; game.rs ~27371 does the same for `emission.markers`
  ((emits-1) % n, no +double; `abs_markers` is the separate throw-marker path, mortar_040). (3) `rot` (one value per call)
  = the owner Tower's rotation (FUN_182abb470 = tower +0xa0 -> +0x60 -> +0x10, a boxed float), replaced by the weapon's
  owner-transform rotation chain (param_7 +0x60 -> +0x48 -> +0x50 = TransformBehavior -> +0x60 = `rotation` -> +0x10,
  only when non-null), then replaced by each IWeaponBehavior found through the owner's behaviours (param_6[9] =
  Entity.behaviors +0x48 via a LINQ-style filter, FUN_181b8c360) whose EmitPosition (vtable slot 124, +0x8f8) and
  EmitRotation (slot 123, +0x8e8) are both Some; the LAST such behaviour wins. FUN_1823905d0 / FUN_182389c50 are just
  Nullable<float>.Value / Nullable<Vector3>.Value. The only overrides in 58.0: FireFromAirUnit (BOTH: position = the
  AirUnit's transform position via vcall +0x558, rotation = `AirUnit.Rotation` read now, `airUnit` cached at +0x70 on
  first use), UseAttackRotation (rotation only), FlipFollowPath / SwapProjectile / UseParentEject (position only, so this
  loop skips them). So a HeliPilot's offsets turn by the AirUnit rotation at Emit time, and `spot` (the air unit
  position) only gives the direction `Normalize(target - spot)` when the target is valid (else the unit vector turned by
  `rot`). Per emission: currentEjectOffset (+0x78) = the model offset (x, y, z), Vector2.Rotate(rot),
  AddDisplaySpaceHeight(.., z at +0x80), BaseEmit at ejectPoint + that; then the projectile's rotation is set, plus
  `Vector3Boxed.Rotate(random * spread - spread * c)` when model +0x48 != 0. (4) VERDICT: nothing in the decompile can
  rotate the two offsets of one call differently, so the 0.8 deg gap on 8624 alone is neither a rotation nor a
  per-emission re-read. Remaining candidates (need a 58.0 re-recording; the stale Downdraft divergence above blocks this
  one): the second offset's model z (AddDisplaySpaceHeight moves y only, but the gap is mostly x: (5.30,12.00) vs
  (5.01,12.09)), or the clone using a different offset vector (offsets[projectileCount % n], count start after the
  weapon was rebuilt by the ability/MK). No port, no new chunk: the lead stays stale until a 58.0 recording.
- (2026-12-01) etienne_l03_mk MATCH, two causes. (1) Hero XP under knowledge: DistributeXpToHeroes (@0x180b45920)
  passes the share through Tower.TransformXp (@0x180c17c40) before Hero.AddXp: each TransformTowerXp behaviour
  (TowerXpModModel; heroes: MonkeyEducation 0.08 then SelfTaughtHeroes 0.1) does xp x m + xp (@0x180dbd130).
  HX 1248: 420 -> 498.96 (x 1.05 MonkeysTogetherStrong = 523.908), HX 3168 levels him 3 -> 4. Exported as the hero's
  `xp_transform` (build_game_data.py; mk/*.json and game_mk.json rebuilt). The level-up at 3168 is what strips
  Range:Etienne from the pet (P-SYNCFROM: sup_sig(3) == sup_sig(4)). (2) The harness re-ran sync_pets on the placed
  hero after place_at (meant for towers placed at a tier), which counted as a sync at level 3: with EmpoweredHeroes
  he is made at 3, so from 3 -> 3, the support stripped and darts 29 frames from rt 2 (game 32). Heroes now skip that
  call, and `# herolevel` at the level he already has does nothing (Hero.UpgradeToLevel @0x180d2eec0 returns
  before any upgrade when no level is gained).
- (old) etienne_l03_mk rt 3199 (first bloon diff 3270, 2026-11-29): drone 473's BaseProjectile 1949 (made 3169,
  speed 250, lifespan 0.48 s) expires after 29 frames in the game; the clone's lives 32 (0.5333 s),
  because the drone carries Etienne's own RangeSupport "Range:Etienne" (x1.1, range_life; inherited
  from the parent's supports in buff_for). The game's drone has it too (ATR 473 66 from rt 1) but
  loses it at the round start of 3168 (ATR 66 -> 60), not at the one of 1249; Etienne doesn't level
  (DBGXP: level 3 both times) and the drone stays ~22 from him (range 62). Find what removes the
  BiggerRadiusBuff from a drone at a round start (SyncMutators? the swarm drones of 401 gone by
  then?) and drop the inherited support then.
- churchill_l14_r60 / l15 rt 3287 (1 bloon frame each, 2026-11-29): the clone's lingering Explosion
  (uid 612) sits at (-87.58, 32.56), the game's 9958 at (-87.32, 34.11), 1.6 nearer the track, so it
  reaches Purple 9878 (at -111.57) a frame early. The spot comes from the shell, whose path already
  drifts from rt 1118 (projectile 2946 starts 0.2 off: the turret angle). Fix the turret angle first
  (see the Churchill turret notes); these follow.
- mk_up/bucc_paragon_mk (first bloon diff 109, 2026-11-29): the clone's Paragon makes a plane at 62 that
  the game's doesn't (the game's first comes at 183), and that plane pops a MOAB early. Cause: (1) weapons
  carry through the upgrade by (name, nth among the tower's weapons); the 5-0-0's Plane Spawner "Weapon" is
  its 2nd "Weapon" but the Paragon's 1st, so the Paragon's spawner starts fresh (NEVER) and fires at 61;
  the game keeps it with its Attack (W 232 0 last 59, rate 73, paused to 181, plane at 183). (2) The
  upgraded tower's OLD model still acts in the purchase frame before the switch: in bucc_paragon_r40 (no
  MK) the 5-0-0's spawner (rate 60, last 1) fires at 61 and that throw makes the Paragon's plane 807 at
  62, and the Paragon's spawner shows last 61. The clone switches before rt 61's weapons, which matched
  r40 only because a fresh spawner also fires at 61. TRIED: keying by (attack, name, nth in attack):
  bucc_paragon_mk 109 -> 186, but r40 breaks (no plane at 62). Fix both together: let the upgraded
  tower's old model act in the purchase frame, then rebuild its weapons keyed by attack. (Note: the
  game's W lines list a kept weapon first: slot numbers in the throw report differ from the clone's.)
  (later 2026-11-29) TRIED P-PARAGONLATE (old model acts in the purchase frame, its subs removed at that
  frame's start, weapons kept by attack): engineer / tack / wizard / kartsndarts paragons (exact) break
  and bucc r40 still lacks the plane, so the old model does NOT act. A rule fitting both bucc recordings:
  the kept Plane Spawner keeps its old READY time (last + the old rate): r40 1 + 60 = 61 = the purchase
  frame (not paused), so it fires and plane 807 comes at 62; MK 59 + 58 = 117, inside the pause, so it
  fires at 181 and the plane comes at 183. The W line still shows lastEmission 59 at 61 (MK), so the
  game's Weapon keeps a separate cooldown / next-fire time through Weapon.UpdatedModel. Next: decompile
  Weapon.UpdatedModel / Weapon.Process for the field it counts down; then keep weapons by attack and
  carry that.
  (2026-11-29) HYPOTHESIS P-PARAGONRATE, in: Weapon.UpdatedModel (@0x180c51b50) leaves rateFrames
  (+0xa0) alone, so on the Paragon purchase a weapon is kept with its Attack (attack + weapon name, nth
  within it) and a tower-making one (max_subs) holds its old rateFrames until it next fires (WeaponState
  ::hold_rate). bucc_paragon_r40 still matches, bucc_paragon_mk 1926 -> 1689 bloon frames (first 109 ->
  186); boomerang_paragon_mk shows a non-spawner weapon must NOT hold it. RRBTD6_NO_PARAGONRATE.
  Next (bucc_paragon_mk from rt 181): the Navarch's ten Grapple attacks (AttackModel_Grapple1_.. _10_, range
  9999999, Moabs only, rate 0.06 s) are exported as plain attacks: build_game_data only exports MOAB Takedown
  (TargetGrapplableModel + MoabTakedownModel -> `takedown`) inside ActivateAttackModel (the x-4-x / x-5-x
  ability), so the clone's grapples throw every 4 frames (11 throws of Grapple1 by 3600; the game's one at 181,
  MOAB 501 tagged GrappleTagMutator 30 frames at 180, destroyed at 185). Port: export the takedown fields on a
  tier's own attacks too and run Game::takedown for them (hooks, the tag, its hold), then re-check
  bucc_paragon_r40 / _mk and map_*_bucc_paragon recordings.
  (Raw model: AttackModel_Grapple1_ (object 210181) has its TargetGrapplableModel as the attack's targetProvider,
  hooks 1, zomgHooksRequired 2, badHooksRequired 9999999; the export's ability path looks in behaviors.)
  (2026-11-30, decompiled with Ghidra 12.2) MultiHookManager (the Navarch's tower behaviour; fields hooks +0x70,
  availableHooks +0x80, model +0x68, hookReelSpeedFrames +0x78, hookDestroyBloonRadius +0x7c):
  - CanFireAtBloon(bloon, model) @0x180d49b20: n = TargetGrapplable.GetHooksRequired; counts hooks whose
    availableAt (+200) <= Simulation time (+0x38 -> +0x10); fires only when count >= n.
  - SetHooksNoLongerAvailable(bloon, model, ..) @0x180d4a020: for the first n available hooks: availableAt = now +
    model+0x34 + (int)((Distance(from, bloon.Position.xy) - hookDestroyBloonRadius) / hookReelSpeedFrames); every
    other one (index >= n) gets now + model+0x2c (a shared short reload).
  - GetTimeUntilBloonDestroy @0x180d49dd0: (int)((Distance - hookDestroyBloonRadius) / hookReelSpeedFrames).
  - UpdateHooks @0x180d4a610: builds the hook list once from the tower's display (its hook nodes).
  Port plan: tier.multi_hook {count, reel_frames, destroy_radius, reload (+0x2c), extra (+0x34)} from the
  MultiHookManagerModel; per-tower Vec<i64> availableAt; a Grapple attack (export `grapple` = the takedown fields
  from its TargetGrapplableModel + projectile MoabTakedownModel) fires only if CanFireAtBloon, then books the hooks
  and throws a Hook (Game::takedown's hook) instead of a projectile; its target filter skips grappled bloons
  (GrappleTagMutator, 30 frames). Check against bucc_paragon_mk (one hook at 181, MOAB 501 gone at 185, cash 381).
  Model values: MultiHookManagerModel minTimeBetweenHooks 1.0 s, reloadTime 10.0 s (so +0x2c / +0x34 are likely
  their frame counts, 60 / 600). SetHooksNoLongerAvailable's two branches: n == the number of available hooks ->
  EVERY hook in `hooks` gets now + 600 + reel; else the available hooks from index n on get now + 60 and the first n
  aren't touched there, so something else (the hook projectile in flight?) must hold them. Find that before
  porting (decompile the Grapple weapon's projectile behaviours / GrappleEmission.Emit's hook bookkeeping), or the
  port won't give the recording's single hook in 3600 frames. ANSWERED: GrappleEmission.Emit @0x180c41090 calls
  SetHooksNoLongerAvailable(manager, bloon, model, eject) when it fires; with a manager and a live bloon (+0x21 == 0)
  the hooks needed are 1. So with several free hooks the used one stays free and the rest wait 60 frames; when the
  last free one goes, every hook waits 600 + reel. TargetGrapplable.FilterBloon @0x180de4010 counts free hooks
  (availableAt <= now) >= needed, as CanFireAtBloon. In bucc_paragon_mk only MOAB 501 is hookable and the hook
  destroys it at 185, so the port's essentials are the hook (Game::takedown's Hook from the weapon's eject) and the
  grappled filter; the booking only matters with several MOAB-class bloons out. Clone anchor: after the weapon's emit chain in
  towers_phase (before "Once per SpawnDart"), swap the new projectiles for a Hook (Game::takedown's), and a grapple
  check in visible_spot (it already finds the tower by pos).
- combo3_engineer_sniper_mk rt 1760, combo4_beast_mermonkey_mk rt 1404: one projectile frame each.
  (2026-12-02, read lane, from the .rec, no decompile needed) combo4_beast_mermonkey_mk's lead is STALE: the
  recording was re-recorded for 58.0 (Dec 2) and uids 1109 / 1887 / 1403 no longer exist in it; re-check it against
  the new file before reading anything (Mermonkey is on the 58.0 impact list).
  combo3_engineer_sniper_mk (recorded Nov 28, tower not 58.0-impacted): the sentry 9774 shots 10903 / 10910
  (rec lines 240174-240179, D (0.73025, 0.68318) = 43.07 deg, z 7.78) are explained by ONE angle: take each
  offset (game (4.75, -2.10) / (2.70, 0.09), clone (4.20, -1.23) / (1.76, 0.52)) minus the display-height shift
  (0, -z/tan60 = -4.49, i.e. add +4.49 to y): lengths are 5.32 / 5.32 on BOTH sides (so the markers and the shift
  match), the angles are game 26.7 / 59.5 deg (mean 43.1 = the shot direction D), clone 37.8 / 70.6 (mean 54.2).
  So the clone rotates the two eject markers 11.1 deg further than the game, which rotates them by exactly the aim
  direction D (the sentry's W rot 21.78 is constant and unrelated). Not an offset-table or height problem.
  Port plan (for the [research] chunk): run `RRBTD6_DBGR=1 sh tools/rec/compare.sh --one pending/mk_combo/
  combo3_engineer_sniper_mk.rec` and read the `DBGAIM EM rt 1760` line for the sentry: which of `grot` /
  `fighter_rot` / `body_rot` / `dir` / `face` gives 54.2 (likely the sentry's stored base rotation from its previous
  target, i.e. a turn applied after the throw, or `face` used where the game uses D). The game's value is the
  throw's own aim direction; use that for the sentry's eject rotation only if the same rule already holds for the
  non-MK combo3_engineer_sniper (check it still matches).
- OPEN mk_up/sniper_paragon_mk rt 593 (2026-11-29): the Paragon's weapon 0 fired at 181 (rate 7.275, leakDanger 1)
  waits 412 frames in the game, 413 in the clone: its danger at 181 is 0.05805 (r 6.8759 s); 412 needs >= 0.05947.
  That frame the leading MOAB 553 (235.47 at 180) pops into Ceramics (553 at 235.995, 742 at 229.32); even the
  Ceramic's next-frame 237.3 gives only ~0.0585.
  SOLVED (HYPOTHESIS P-DANGERLIVE): Tutorial's spawn 183.6 / leak 1077.22; GetRate works PercThroughMap out live, and
  the Paragon, newer than the bloons in the process list, sees this frame's moves: the Ceramic at 235.995 gives
  0.05889, 6.8704 s, 412 frames. The clone now calls compute_danger at the rate calc. First bloon diff 593 -> 1473
  (2988 -> 1981 frames), nothing else changes. RRBTD6_NO_DANGERLIVE. Next there: rt 1471, the shot that makes six
  Shrapnel leaves Black 1748 (509.2) whole in the game; the clone pops it.
  Detail: bullet 2201 (not instant, speed 48.27) bounces at 1470 to Black 1578 (rotation -90) and pops it at 1471;
  its six Shrapnel fan -112.5..-67.5 as the clone's (heading 180, grots the same) and move 6 a frame from 1472->1473
  (P lines). Black 1748 is 5.86 from the hit (radius 8 + 0.2), yet no hit in the game: the game's Shrapnel are
  already out when it collides. The clone's have vel 0 at their first collision (rt 1472, their adora step skips
  born-this-frame projectiles) and hit it at the origin. Tried (reverted): letting collision-pass births (phase 0)
  step that frame: both sniper_paragon_mk (first 614) and sniper_paragon_r40 (662) much worse. Next: whether
  the Shrapnel's first collision is skipped (Projectile created during the CollisionChecker not checked until
  after its first move) rather than moved.
  SOLVED (HYPOTHESIS P-PASSBORNSKIP): a TrackTargetAfterDelay projectile made in the last frame's collision pass
  (born == (now - 1) x 4, vel still 0) skips this pass's collisions but ages (frames_left / age). sniper_paragon_mk
  MATCH (mk_up 94 -> 95), nothing else changes (paragon_probe 8/10 as before: its r40 / _pool 60 position frames
  are older). RRBTD6_NO_PASSBORNSKIP.
- paragon_probe/sniper_paragon_r40 and _pool rt 2952 (60 position frames, older): projectile 5517 (pierce 10, z 20, D
  (-0.888, -0.460), PT -1) sits 60 frames at (-145.79, -75.58), where Shrapnel 5138 was destroyed (X destroy, no
  hit, not an expire) at 2951; these probes have no PO lines, so its maker is unknown. The clone has nothing there.
- (2026-11-29) HYPOTHESIS P-CELLCIRCLE: CreateProjectileOnInterval's carried bloons (BloonGrid query) come only from
  cells whose centre is within range + half a cell diagonal (7.07) of the point: mk_up/druid_400_mk rt 2673, carried
  Black 2969 in cell (7, 14), centre 51.96 from the Ball Lightning, isn't zapped at range 43 (its cell's nearest
  corner 44.97); druid_502_strong rt 1903, cell (6, 14) at 49.3 (nearest corner 43.11) is taken. druid_400_mk
  831 -> 320 bloon frames (first 2674 -> 3040), nothing else changes. RRBTD6_NO_CELLCIRCLE. (A plain cell-square
  vs circle test breaks druid_502_strong; the real rule may be another, both fit this.)
  (2026-12-01) druid_400_mk now to rt 3571 (bloon frames 320 -> 27). Fixed:
  - rt 3040: a lightning split (CreateSplit) was stamped `born` = frame x 4 (phase 0), so Yellows a
    lightning pop made earlier in the same pass (phase 2, lower cseq) counted as newer and the hit
    rolled them back to their frame-start spot. Splits now take the current phase, so cseq orders
    them (game ids: Yellows 4256 / 4264 < split 4272). RRBTD6_NO_SPLITPHASE.
  - rt 3312 HYPOTHESIS P-LTWINDPREV: a bounce's carried (wind) candidates are tested at their spot at
    the bolt's turn, the frame-start one when their MoveWithWind is newer than the bolt (as
    `carried_key` already sorted them): split 5099 leaves Yellows 4643 / 4635 51.18 / 51.19 away
    (range 43 + radius 8), split 5221 takes them. RRBTD6_NO_LTWINDPREV.
  - rt 3408 P-CELLCIRCLE's limit is now range + the bloon's radius (8), not + half a cell's diagonal
    (7.07): Blue 5584's cell centre 50.1 from Ball 4880 is taken in the game (2673's 51.96 is
    still left, druid_502_strong's 49.3 taken). RRBTD6_CELLHALFDIAG restores the old limit.
  - OPEN rt 3571: split 6234 (clone uid 371, from -120.63) bounces to carried Blue 1075 (game, at
    -86.89 after the move), the clone to 1077 (-93.56): both in grid cell (11, 14) with 1080 in
    (10, 14); same-cell order (slot / P-OFFCELL) or the hit-by list differs. DBGE=1 prints the
    candidates ("DBGAIM bounce").
    (2026-12-02, read lane) No decompile of the query exists: `CollisionGrid<T>` (the BloonGrid's class, also
    PropCollidableGrid / MapBlockerGrid; CollisionChecker.Process @0x180f500a0 reads them at +0x60 / +0x70 / +0x68)
    has 12 methods in methods-58.0.jsonl, all with rva/va null (generic shared code, never dumped; no file under
    research/dumps/decomp mentions it). So the same-cell order cannot be read; the rules above stay INFERRED
    (druid.md "Druid 22/34": cell rank, same cell by creation / bucket fill order). Only a recording can settle
    rt 3571: re-record druid_400_mk with the SimRecorder logging each bounce's candidate list order (needs the
    real game, not a read-lane job). To get the generic bodies, dump the instantiation CollisionGrid<Bloon>
    (il2cpp generic instance VA via the Il2CppDumper script's generic-inst table) and decompile it.
    (2026-12-02, read lane, 2nd pass) No static VA exists: addr_map.json, methods-all.jsonl, update/code-57.4.json and
    research/dumps hold no CollisionGrid<Bloon> instance address (all 12 methods rva/va null; no Il2CppDumper script.json
    or il2cpp.h is local). The generic bodies' addresses were only ever found at run time: SimRecorder.cs ~1110-1140 reads
    il2cpp_class_get_method_from_name(...).methodPointer for CollisionState.MoveNext (GetInLine 0x18281ef30) and the
    GetInRange state's MoveNext/Initialize/Reset. Same probe on the BloonGrid object's class (Add / Remove / Query /
    GetInRange, MakeGrid) prints the VAs; then decompile those in the existing Ghidra project (needs the real game once).
- DONE (2026-12-01, P-DOTSAMEMODEL, RRBTD6_NO_DOTSAMEMODEL) combo4_dartling_sky_mk (ZOMG 5238 vs 5239 at rt 244): a
  DamageOverTime put on again by the same model (same damage, interval and lifespan) refreshes the mutator it has
  (M lines "LaserShock1 ... before 48 after 60"), which keeps its own damage and tag modifiers: the Laser Shock from
  rt 130 carries the acid dip's +1 vs MOABs and ticks 3 after the dip ran out. Another model with the id (Blazing
  Sun's 363 / 723-frame burns, desperado_502_village_r102) still goes in as its own copy. combo4_dartling_sky_mk and
  glue_205_village_r102 MATCH; full Mac regression 2345 -> 2347.
- (was) OPEN mk_combo/combo4_dartling_sky_mk (first bloon diff 942, 2026-11-29): DDTs 4180 / 4830 have 6 more health in the
  clone at 940 (139 vs 133, 29 vs 23): one Dartling bullet hit (damage 6) missing. First position diff 533: bullet
  3682 (clone uid 270, made 512 at (-123.87, -24.84), Dartling 2-0-4 Projectile, lifespan 99999, no edge expire)
  flies on to (-244.6, 129.7) at 534 in the game; the clone's is destroyed at rt 517 by blocker_hit from its frame
  start (-141.12, -2.76 game). No Tutorial tree circle is within its radius of that point (nearest: Entrance
  (-155.1, -7.26) r 3.98 at 14.7), so it is the `k == 0` rule (any blocker listed in the projectile's own cell).
  The game's bullets heading straight left do end at x -150..-160 and the up-left ones at ~(-240, 130) (hits or
  none). (Wrong guess: it isn't a blocker.)
  FIXED (0.709) with two: HYPOTHESIS P-BREWLASTSHOT, the shots that spend a brew's last charge are still made from its
  mutated model (the 0-0-4's pellets released at 512, the brew's 40th shot, keep the runtime TravelStraitSlowdown
  copy: maxDistance 200 under the village, not 182; the clone dropped the brew before building them). And the 6
  missing health was HYPOTHESIS P-ACIDDOT: the Acidic Mixture dip's lead-popping reaches the shot's DamageOverTime
  (LaserShock1, immune 1) too, so its 2 + 1 ticks land on the DDTs (rt 834). mk_combo 14 -> 15, no losses.
  RRBTD6_NO_BREWLASTSHOT / RRBTD6_NO_ACIDDOT.
- combo_open/combo4_dartling_sky (no MK; 4 position frames, 2026-11-29): at rt 919 Chilled.EmitIceShrapnel gives two
  IceShards (5864 / 5873 from (-69.04, -22.9), rotation -90) in the game; the clone makes a third, at (-72.17, -16.09)
  by 921 (heading ~114 deg): one more bloon within shrapnelRange of the projectile in the clone (or the hit one not
  left out). Check the range test (<= vs <, centre vs radius) against the shard targets.
  (2026-12-02, read lane: Chilled.EmitIceShrapnel @0x180c9a170, Chilled.BloonFilter @0x180c99ba0, BloonManager.GetTargets
  @0x180fcacc0, Targetting.GetTargets @0x180fdbe70.) The shard targets are NOT "the N closest bloons by distance":
  EmitIceShrapnel calls BloonManager.GetTargets(count = chilledModel +0x5c, range = +0x60, position = the projectile's
  position, filter = Chilled.BloonFilter, three bool flags all 0). Chilled.BloonFilter rejects a Bloon whose model has
  TypedTags bit 0x1000 or 0x8000 (the same two bits IsBossOrImmune tests) and otherwise accepts it only when
  model +0x93 == 0 (a per-bloon-model flag, name unread). Targetting.GetTargets then (1) runs GetGlobalBest (the tower's
  targeting strategy, not the nearest) and adds that bloon first via AddTemporaryTarget(count), (2) walks the path
  segments in range (PathManager.GetPathSegmentsInRange, brackets, bracket ordering CompareBracketClose) and per bloon
  skips isDestroyed (+0x21), +0x43 (held-type flag) and vfunc 0x778, skips camo (model +0x8a) unless the camo flag
  (param_8 = 0 here) is set, then tests the filter; the first `count` accepted fill the list (bracket order, not a
  sort by distance), (3) only when the segment path lacks enough (+0x69 flag) falls back to a plain bloon list with
  the isTargetLineClear test. The clone (game.rs ~32140) sorts every non-held bloon by squared distance <= range^2
  and takes `count`: it does not apply the boss / tag / +0x93 filter, the camo skip, the isDestroyed check, or the
  bracket order. So the third IceShard at (-72.17, -16.09) can be a camo, a filtered type, or a bracket-order pick.
  Port plan (new [research] chunk): print the clone's shard candidates at rt 919 with kind + camo + distance; if the
  extra bloon is camo or a 0x1000 / 0x8000-tagged / +0x93 type, add that filter to the clone's `c` list (small,
  decompile-backed); the bracket-order claim needs CompareBracketClose @0x180fc9650 read first.
  (2026-12-02, read lane, second pass: CompareBracketClose @0x180fc9650, BloonManager.GetTargets @0x180fcacc0 lines
  107-190, Targetting.GetTargets @0x180fdbe70 lines 149-282, PathSegment.IsInRange @0x180f6ced0.) RULES, and two
  corrections to the paragraph above:
  1. Bracket order. BloonManager.GetTargets fills `brackets` (one 16-byte struct per segment from
     PathManager.GetPathSegmentsInRange(range + 40 when param_7 == 0, else range)) and sorts it by the target type, a
     List.Sort(Comparison) (the static TargetType strings at +0x18 / +0x30 / +0x48; +0x48 is the one Chilled passes, so
     it is Close; the other two are First / Last by order, unconfirmed): First and Last compare PathSegment.distanceUntilLeak
     (+0x38) ascending / descending (Attack.CompareBracketFirst / Last @0x180dacb90 / 0x180dacbe0, mirrored); Close first
     stores the query position in compareClosePosition (+0x80) and compares Vector2.DistanceSquared(segment.point (+0x2c),
     position) ascending (CompareBracketClose; equal keys return 0, Sort is unstable above 16 entries, insertion below);
     any other type (Strong) is not sorted. It is the SEGMENT POINT, never the bloon, that is measured.
  2. Per bloon, no distance test at all. The bracket's byte0 = PathSegment.IsInRange(position, range + 2.0)
     (DistanceSquared(point, pos) <= (range+2)^2, the clone's `near`). byte1 = !param_8, byte2 = 1. In
     Targetting.GetTargets a bracket with byte0 set accepts EVERY bloon on the segment that passes isDestroyed (+0x21),
     held (+0x43), vfunc 0x778, camo (below) and the filter; a bracket with byte0 clear (segment only inside range + 40)
     accepts only MOAB-class bloons (model +0x88) that pass Targetting.CanHitMoab (circle test), non-MOABs there are
     skipped. This is what the clone's `typed_target_from_ex` already does (reach = range + 40, near = range + 2).
  3. CORRECTION: the camo test is `model.+0x8a == 0 || byte1 != 0` and byte1 = !param_8; Chilled passes param_8 = 0,
     so byte1 = 1 and camo bloons are NOT skipped. The shard list needs no camo filter (the earlier "can be a camo" guess
     is out). Likewise BM.GetTargets' param_2 is the RANGE and param_5 the COUNT (call: this, chilledModel +0x5c, type,
     position, +0x60, filter); +0x5c / +0x60 are shrapnelRange / shrapnelCount (field_offsets 100 / 104 minus 8).
  4. Chilled.BloonFilter (@0x180c99ba0) is static in effect (uses only the bloon: tags 0x1000 / 0x8000 reject, else
     model +0x93 == 0); EmitIceShrapnel lines 176-237 do not compare against param_2 (the hit bloon, kept in
     shrapnelEmittingBloon +0xb0), so the hit bloon is NOT excluded by what was read: it sits on the closest segment and
     would be first in Close order, taking one of the shrapnelCount slots. The clone drops it (`b.id != hid`). Unread:
     EmitIceShrapnel past line 237 (does the emission skip a target equal to param_2?).
  Port plan (the [research] chunk "combo4_dartling_sky shard bracket walk"): replace the `c` list at game.rs ~32140 (sort
  all by bloon distance <= range^2) with the typed_target_from_ex walk for Close that collects `count` accepted bloons
  instead of one: segments with dd <= (range+40)^2 sorted by dd ascending (stable), per segment bloons in list order,
  `near` => all, else MOAB circle test, filter = not off-track, not held, tags 0x1000 / 0x8000 absent, +0x93 clear; no
  camo skip; the hit bloon included unless the unread tail excludes it (print both variants at rt 919, the recording has
  two shards, the clone three). Behind RRBTD6_NO_SHARDBRACKET, HYPOTHESIS P-SHARDBRACKET; compare sky / combo4_dartling_sky
  with RRBTD6_BASELINE.

  (2026-12-02, read lane, EmitIceShrapnel @0x180c9a170 read to the end, 477 lines: the "unread tail" is answered.)
  The hit bloon is NOT excluded from the target list. Flow: shrapnelEmittingBloon (+0xb0) = param_2; a new
  List<int> holding param_2's +0x170 (the bloon's layerId, as in Lightning) is passed to the emission's virtual
  (+0x298, the 10th argument); BloonManager.GetTargets(chilledModel +0x5c range, type, position, +0x60 count, a
  BloonFilter delegate) returns the list; the first loop (no compare with param_2 anywhere) emits one shard per
  target; the second loop (label a920, over the created projectiles) turns each toward its Target.Position (starting
  from the hit bloon: SetStartPosition), and finally calls FUN_180006ea0(projectile +0x160, param_2 +0x170) = adds
  the hit bloon's layerId to the shard's collided list (the clone's `q.hit.push(hlayer)` already does this). So the
  hit bloon, being on the closest segment, takes a shrapnelCount slot as a target and its shard just cannot hit it
  (this fits "the game has two shards, the clone three" at rt 919: one slot is spent on the hit bloon). Port plan
  update for P-SHARDBRACKET: do not filter `b.id != hid` in the walk (game.rs ~32143); the shard for that target is
  still created, aimed at the hit bloon's own position (d = 0, so no heading is set: the game's `fVar15 < len` test
  is skipped), with hlayer already in its `hit`. Open detail: with d = 0 the game keeps the emission's rotation and
  the clone leaves `dir` as emitted; check both before comparing.
  **CORRECTION (2026-12-02, read lane, 58.0 re-read; the two notes above are void on these points).** (1) The
  delegate EmitIceShrapnel passes to BloonManager.GetTargets is NOT `Chilled.BloonFilter`: the MethodInfo slot
  `0x1856c67a8` (live 58.0 EmitIceShrapnel @0x180fb96a0 line 162; `python tools/il2cpp/type_usage.py 0x1856c67a8`)
  is **`Chilled.ShrapnelFilter` @0x180fbacd0** (method def 9661). ShrapnelFilter = BloonFilter plus a first test
  `candidate == this.shrapnelEmittingBloon (+0xb0)` -> reject. So the hit bloon IS excluded from the shard targets
  (the old clone `b.id != hid` was right and the "addendum: keep the hit bloon as a candidate" plan is WRONG; do not
  port it). The remaining tests are as before, with 58.0 offsets (57.4 is 8 lower): reject TypedTagsBitmask bits
  0x1000 / 0x8000, then accept iff `BloonModel.isImmuneToSlow` (+0x9b, 57.4 +0x93) is false. (2) The "+0x93 flag,
  name unread" IS `isImmuneToSlow`: in the 58.0 data (local_extracted/decoded) it is true for the Tombstone family
  (Tombstone, Tombstone1-5, TombstoneElite1-5; the boss Tombstone is also isBoss) and DiamondBloon and
  RetributionBloon, false for every other bloon model. So the shard filter only ever drops a shard target that is
  one of those (and tag 0x1000 / 0x8000 bloons, the same tags IsBossOrImmune tests). (3) 58.0 Targetting.GetTargets
  is @0x181313c00 (the @0x180fdbe70 read was an older build; same flow): ClearTemporaryTargets, GetGlobalBest
  (filter delegate = param_6) added first via AddTemporaryTarget, then the bracket walk skips the global best
  (`plStack_118 != candidate`), isDestroyed (+0x21), +0x43, vfunc +0x778, camo (model +0x92 isCamo) unless the camo
  flag, then `isMoab` (+0x90) -> CanHitMoab. Offsets: engine/src/data.rs already carries `is_immune_to_slow`
  (export_bloons.py), the renderer's Bloon def does not read it (the game.rs ~32234 "isn't exported" comment is stale).
  So the rt 919 third shard (-72.17, -16.09) is not the hit bloon and not an isImmuneToSlow bloon unless the round has a
  Tombstone/Diamond; the camo skip and the bracket order remain the candidates. Port plan: see the new [research]
  chunk "Chilled shard filter".

### LONG RECORDINGS (2026-11-29, pending/long, tools/mod/scenarios/long_*.json)
- Full games for late-round drift: Tutorial Hard, seeded, abilities auto, 19 towers (Dart Paragon, Adora l20, Village
  2-2-0, Alchemist 4-0-1, 15 mixed tier 4/5). long_mixed_r1 rounds 1-80 (127000 frames, 2.84 GB); long_mixed_r1_mk the
  same with all knowledge; long_freeplay_r75 from 75 through the round-80 victory into freeplay (SimRecorder
  `freeplay`: StartFreePlay at the blocked victory). The harness streams the file (BufReader): 127000 frames compare
  in 22.6 s / 752 MB on the Mac. Not in the regular regression yet (size); copy with scp to the Mac's pending/long.
  Freeplay is NOT recorded yet: SimRecorder's `freeplay` (StartFreePlay at the blocked victory, then StartRound)
  still leaves the game waiting on its freeplay/rewards screen (the user clicked it once: that run was thrown
  away). Next: press the VictoryScreen's FreeplayClick (or what it calls) from the mod. 2026-12-08 (branch
  claude/recorder-features-592163): `freeplay` now mirrors EnterFreeplay_Impl (also blockAutoPlay on, matchJustWon
  off, which StartFreePlay alone left set) and presses a VictoryScreen if one opens; test with test_freeplay. Meanwhile late rounds come
  from long_imp_r81 (Impoppable 81 -> ~99, no end screen).
- OPEN long_mixed_r1: the synced RNG IS in step (RRBTD6_RNG_LOG: the clone's 201 setup draws at rt 0 are before the
  recording's first R line; from there all 3799 draws, d and r alike, match through ~rt 1692). The first difference
  is Engineer 2-0-4's sentry-deploy throw at rt 1: projectile 1118 leaves from offset (-11.04, -1.29) of the Engineer
  (-62.8, 4.47) in the game, (-11.77, -2.62) in the clone (~6 deg and 0.9 longer), so its random target point (and
  the sentry it makes) differs. Lead: the point's radius from the Engineer's range, buffed by Village 2-2-0 placed
  before it: is the buff on at rt 1 in the clone? The first bloon diff (rt 1055, Red 7259 at x -158) follows: the
  clone's sentry shot (uid 544, at (-168.84, 29.02)) pops it; the game's sentry sits at (-116.37, -49.15) and its
  8-way shots fly off far away.
  (2026-11-30) The 201 RES draws (synced, before the .rec opens: 200 `m 102 k` from 0x180f32c85, one `r 5 6`) match
  the clone's 201 rt-0 draws one for one, so the whole stream is in step. The game's first sentry (tower 1237, W
  from rt 11) stands at (-82.41, 0.58), 19.99 from the Engineer at -168.8 deg; no pair of synced doubles (setup or
  rt 0-11) gives it as min + (max - min) x d1, d2 x 360 (8 / 40, either sign, lin or sqrt). So the spawner's point
  isn't RandomPositionBasic on two fresh draws here: look at the Engineer 2-0-4 spawner model (its
  RandomPosition / track-point mode) and compare with what the clone throws at rt 1.
  (2026-11-30) It is RandomPosition (decomp RandomPosition/: CalculatePossibleOffsets, UpdateValidPositions,
  CheckPositions, GetTargets), not Basic: a precomputed offset grid, filtered by what is placeable, taken from the
  32-shuffle (`r 0..k 32` at rt 1, random_pos_init / random_pos_target). So on this crowded board the valid set
  differs (another tower's footprint, the Paragon's, the forced Adora's no-area, the track): print the clone's
  valid offsets and the pick at rt 1 against the game's (-82.41, 0.58). long_imp_r81 (Impoppable 81-98, 736 MB)
  starts with the same rt-1 difference (first bloon diff 547).
  SOLVED (2026-11-30, 0.711 P-CRITATMAKE): the valid set was right (13 unblocked near spots, the same as the game's:
  its sentries from rt 1 to 3901 visit all 13 once, in order, and the order is the clone's shuffle). The shuffle was
  one draw off. The game's first setup draw, `RES r 5 6 5`, is CritMultiplier.Initialise (@0x180c71590, a crit
  weapon on a tower made before the Engineer) and comes BEFORE the 200 `m 102` draws. The clone rolled crits when it
  first built weapons (rt-1 towers phase), so its shuffle took that draw. Now crit_preroll rolls each tower's crit
  weapons (then its ability weapons') when the tower is made, before its RandomPosition shuffle. Also
  P-RANDPOSCANPLACE: CheckPositions' "blocked" uses can_place's tower rule (overlaps_towers: sub-towers,
  rectangles, doesntBlockTowerPlacement); no change in these recordings. Now: long_mixed_r1 positions first differ at
  rt 61 (the Paragon purchase at frame 60), long_imp_r81 at rt 158, long_mixed_r1_mk still at rt 1 (Dartling-area
  projectiles near (-25, 7), an MK path). Full Mac regression unchanged.
  OPEN long_mixed_r1 rt 61 (2026-11-30): the Paragon purchase (after frame 60) makes projectile 1651 (z 250, at the
  5-0-0's spot), which pops Red 1513 at once (HP/H lines in the rt-60 block, health 0, pierce 11 -> 10). Yet in frame
  61 Adora's older bolts (1153, 1161, 1193, all aimed at 1513) still turn and decelerate toward it (P/D: 4.67 ->
  4.33, then 4.67 at 62 with PT -1); PT says 1513 0 at the end of 61. So a bloon popped between frames still counts
  as a valid Target in the next frame's Process for shots older than it (destroyed on its own Process?). The clone
  makes the Paragon's twin (uid 54) in frame 61, pops 1513 in that frame's collide pass, then adora_step sees no
  target and accelerates. Probe idea: a TV line (Target.get_IsValid per tracking shot) or the bloon's IsDestroyed
  frame for 1513.
  READ (2026-12-02, [read] lane, 58.0 decompiles @0xfa4420 Process, @0xfa4ca0 UpdateVelocity, @0xd1aac0 Target.get_IsValid,
  @0x1812e91a0 Bloon.Degrade, @0x181279ce0 RootObject.Destroy; same logic as the 57.4 ones): STALE for the current
  recording, and the rule the clone has is already the decompile's. (1) long_mixed_r1.rec was re-recorded on 58.0
  (2026-12-02 15:25): no PT/bloon 1513 in it, `compare.sh --one long_mixed_r1.rec` now matches through rt 111 (first
  position diff rt 112, first state diff rt 389), so the rt 61 mismatch no longer exists. (2) AdoraTrackTarget.Process:
  stage 1 only runs Projectile.FilterBloon (lineage/behaviour filters) + Map.IsTargetLineClear on the Target bloon, NO
  destroyed test; a failing Target is reset to a zero Target. The every-5-frames branch calls Target.get_IsValid and
  searches again if false. UpdateVelocity then calls Target.get_IsValid on the (possibly new) Target: false =>
  `accelerating = true`, true => angle test. Target.get_IsValid: bloon null => (+8 != 0 true, else +0x20 byte or the
  parent's !isDestroyed); bloon set => false when isDestroyed (+0x21), else false when the id check
  (func @0x180533a40(bloon.id, Target+0x40)) fails, else !vfunc+0x778 (the bloon's invulnerable/untargetable test).
  (3) Destruction is synchronous: Bloon.Damage -> ExecuteDamageTask -> RecieveDamage -> Degrade, which for a
  child-less pop sets health 0 and calls RootObject.Destroy (sets +0x20/+0x21 = 1 at once, unless a bloonBehavior's
  slot-7 delegate vetoes). So a popped bloon is NOT a valid Target for any bolt whose Process runs after the pop; a
  bolt can only still turn for it if its Process ran BEFORE the pop in the same frame (older process-list entry,
  pop done by something processed later): the clone models this (leaked_q, P-LATEKILL destroyed_late for towers
  newer than the bolt). The old rt 61 symptom was therefore a process-order effect of the purchase (the Paragon's
  projectile pops 1513 later in the frame than the bolts' Process in the game), not a validity rule. No port.
  NEW first diff of long_mixed_r1 (58.0): rt 112, 8 far-out projectiles (y 267 ... -92, x -49 ... -437; a ring of 8,
  probably the Tack Shooter 2-0-5 or a blast ring) about 1 unit different from the clone each (game x -49.24, clone
  x -48.29 for the first), and rt 389 pierce 25 vs 28 at (-116, -49). See the new [research] chunk in HANDOFF.
  OPEN long_imp_r81 rt 158: Adora bolt 2480 (Long Arm, adora_mult 2: accel 0.667/frame) decelerates 6 -> 5.33 ->
  4.67, then HOLDS 4.67 for the 158 move, then 5.33. The clone goes 4.67 -> 4.0 (angle 10.02, between accel_in 5
  and decel_gt 30: flag stays false). Process (@0x180c84eb0) always calls UpdateVelocity (+-accel, clamp min 2.33),
  so the hold is unexplained; frame 157 has a repeat CollideBloon of 2480 on BFB 2577 (H 619 -> 619, pierce stays 21)
  right after its real hit at 156. Check whether a no-damage repeat collision changes the frame's Process (e.g. the
  TravelStrait move uses the speed from before UpdateVelocity on a collision frame).
  READ (2026-12-02, [read] lane; decompile AdoraTrackTarget Process/UpdateVelocity/UpdateRotation/Collide, no port): no decompiled
  path explains a hold. Every Process path (target valid, target invalid + every-5-frames GetNewTarget, a failed search)
  ends in exactly one UpdateVelocity; it sets `accelerating` only when angle < accelIn (true) or angle >= decelGt and
  != (false), else keeps the old flag, then vel = clamp(vel +- accel, min, max) and moves pos += dir*vel. Collide
  (@0x180c84860) only zeroes lastTargetSearchElapsed when the collided bloon is the Target (delays the next search),
  it never touches currentVelocity or the flag. UpdateRotation never writes velocity. So a net-zero frame (4.67 -> 4.67)
  needs either (a) a frame where Process did not run / ran in a different order than the clone's (the sequence is off
  by one frame: game 6, 5.33, 4.67 at 155-157 vs clone shifted), or (b) the measured "velocity" is a position delta
  that includes a second displacement on the 157 collision frame. Port plan: first read the frame 154-159 positions
  of bolt 2480 straight from long_imp_r81 (step lengths, not the P/D line) to see which frames really have 6/5.33/4.67
  and whether the 157 repeat CollideBloon frame moved the bolt twice; if the steps match the clone shifted by one
  frame, the fix is in the process order (adora_step vs the collide pass at 157, game.rs ~10559 / ~35515), not in
  UpdateVelocity. No decompile-backed change is possible before that check.
  FIXED long_mixed_r1_mk rt 1 (0.712 P-RECPOINTER): its first frame has the InputManager cursor active at (58.02,
  96.65) (IN line; inactive after). The Dartling 2-0-4 (Normal = TargetPointer, BADS guns turning on their own) turns
  for it at rt 1, then holds: RotateToPointer.Process (@0x180dd6270) returns while the cursor is inactive / ignored
  (unless positionOverride). The harness now sets `pointer` from an active on-map cursor (None when inactive), and
  per-gun turners with no pointer / point hold. Now rt 61, as long_mixed_r1.
- (2026-11-30) hero_maps_bm re-recordings (same seeds), first differences on the reproducible ones (HEAD 522fcb96):
  chutes_corvus 2502 / coveredgarden_corvus 3472 (the Spirit's 1-decimal spot 0.1 off at the map edge: the known
  Spirit edge-target lead), erosion_etienne 754, endoftheroad_etienne 688 (drone HM spots), firingrange_etienne 930:
  drone 7 (HM 668) matches to 929 and its velocity is (23.236, -35.809) vs the game's (23.288, -35.781) at 930. Its
  pursuit point (DBGHELI HELIF) jumps (-71.98, 34) -> (-80.68, 34) at 929 and moves to (-80.58, 34) at 930 (the target
  bloon 0.1 a frame along y = 34); the game's point at 930 is a little further on. Try the bloon's frame-end spot vs
  prev for the drone's pursuit point, or a different target that frame. sanctuary_rosalia re-record: rt 602 (her
  map-edge destination, above), and a state diff at rt 474 (pierce 9999999 vs the clone's 9999998 at (-11.71, 11.71),
  from the new pickup-pierce rule).
- MK near-misses (2026-11-29, position frames only): monkeyace_040 / 050_ab_mk rt 401: plane 420's PM spot steps
  1.122 then 0.752 (normally 0.94) while its path t advances evenly, so only rt 401's position is off (+0.19 along);
  the clone steps evenly. combo4_beast_mermonkey_mk rt 1404: TridentAOE 1887 (PO 1403, PT Bfb 1109) sits at 1109's
  spot after 1109 is moved back 232.8 -> 157.5 at 1403 (-105.35, -22.69); the clone's is at (-63.07, -6.71) (its
  trident 1879 hits 890 / 1109 / 1738 as the game's). combo3_engineer_sniper_mk rt 1760, combo3_druid_spike_mk rt
  1590: LightningProj 3494's split onto DdtFortifiedCamo 3105 (at (-49.75, -67.90)) carries the front circle (0, 10.4)
  turned to (-10.40, 0) in the game, the clone the rear (0, -9.6) at (-9.60, 0): the family's shared rotation `mrot`
  (kind_rot, the model's last SetRotation) is 180 off at the bolt's turn, i.e. another DDT of the family set it last.
  combo3_engineer_sniper_mk rt 1760 (1 position frame): sentry 9774 at (-101.21, -7.63) (W rot 21.78, last 1760, rate
  57) throws two shots at 9702 (D (0.730, 0.683), rot 46.91, z 7.78) from (-96.46, -9.73) / (-98.51, -7.54): offsets
  (4.75, -2.10) / (2.70, 0.09) in the game, (4.20, -1.23) / (1.76, 0.52) in the clone, so their lengths differ too
  (5.19 / 2.70 vs 4.38 / 1.84), not only the turn: check the MK sentry's eject points. combo3_mortar_heli_mk: 1e-5
  float only.
- churchill_l10_mk rt 1307 (2026-12-01: bloons now exact, 9 position frames left): the shell is 0.5 deg
  off because the base is one step ahead since rt 797. Game W: the base steps at 797 (-81.67) and is
  paused from 798; the clone steps once more (-81.17). Both sides have the same bloons: Blue 2367
  popped at 796, 2395 at 797's collisions. ChurchillBaseRotation.Process (decomp) steps, then pauses
  when BloonManager.GetGlobalBest(tower position, 99999, ...) is null (current build: range literal
  99999.0 at 0x1843e910c, capped to 2000.0 (0x1843e8dbc) inside GetGlobalBest @0x181303a70, so
  distance is no factor). GetGlobalBest (decomp @0x180fca710) only looks at PathManager.targets' ONE
  bloon of the type and fails if that one is destroyed (+0x21). So at game 797 the filed best was
  presumably still 2367, destroyed at 796. Tried (reverted): "the First after this frame's moves,
  still alive" for Churchill's turn: churchill_l10_mk 9 -> 18 position frames and churchill_l03_mk
  breaks (non-mk sets still match). Next: find when PathManager files `targets` (PathManager.Process
  / FindGlobalBest) and which type key the base's call passes (static at +0x18..0x28), and whether
  a popped First's object (the first child keeps it) still counts.
  (2026-12-02, [read] run) READ: how `targets` is filed and what GetGlobalBest tests (decomp
  PathManager/Process@180f6c720, FindGlobalBest@180f6a7d0, Path/Process@180f6fe60, AddBloon@180f6d270,
  FindBestBloon@180f8d160, BloonManager/GetGlobalBest@180fca710, ChurchillBaseRotation/Process@180d07d20):
  1. PathManager.Process (a RootBehavior of the Map root, so it runs inside the Simulation process-list pass
     like any root, Simulate@180b4e390 ~l.156-175) clears `targets` (Dictionary<int key, BloonTargetProxy>) and
     for each Path runs Path.Process, then FindGlobalBest(path). Path.Process clears its segments and 12 bests
     (bestFirst/Last/Strong x All / NonMoab / NonCamo / NonMoabNonCamo), walks the Path's bloonsList and for
     every bloon with isDestroyed (+0x21) == 0 and bloon.path (+0x160) == this path: AddBloon (only if
     offTrackCount +0x224 == 0, else hasOfftrackBloons), FindBestBloon updates the bests; the per-path bests
     are written to path.targets[key]. FindBestBloon skips a bloon that is destroyed, for which the virtual at
     vtable +0x778 is true (the same call PreCheckDamageOutcome gates on with ignoreImmune) or whose byte
     +0x218 is set (the param_9 gate there, probably nonTargetable). First = larger path distance
     (`distance < new`), so the FIRST bloon is the one furthest along, ties keep the earlier-listed one.
     FindGlobalBest then merges every path's bests into PathManager.targets with the target comparer
     (cmp(new, old) == -1 replaces), for the four key variants key / key+NonMoabKey / key+NonCamoKey / both.
  2. BloonManager.GetGlobalBest(pos, range, TargetType, filter, camoFlag, moabFlag) reads ONLY
     PathManager.targets[type key + camo/moab offsets]; the answer is that one proxy's bloon, or null when
     (a) nothing was filed, (b) that bloon is destroyed (+0x21) at CALL time (not when filed), (c) its
     distance^2 from `pos` is > min(range, 2000)^2, (d) the optional filter delegate rejects it. It never
     falls back to the next bloon.
  3. Churchill's call (both the resume test after the 240-frame pause and the per-step test) passes
     TargetType = the static at +0x18 (key 0x24 = First), range literal 99999 (capped to 2000), no filter,
     camo/moab flags 0: i.e. targets[First-All]. The per-step order is MoveTowardsAngle first, then
     `reached target || GetGlobalBest == null` pauses (elapsedPaused = frame): matches base_rotation_step.
  So the game's "any bloon" test is "the First bloon of the frame-start list (targetable, on-track, not
  immune) is still not destroyed and within 2000". It differs from the clone's `!bloons.is_empty()` when
  (i) the frame-start First was popped dead earlier in the frame while other bloons remain (game: paused),
  (ii) the only bloons are off-track / untargetable / immune at frame start (game: nothing filed),
  (iii) a spawn this frame (game: not yet filed, which the clone's P-BASESEEN `seen` already models for
  the Paragon), (iv) the First is > 2000 away (maps are smaller).
  PORT PLAN (new [research] chunk in HANDOFF): at the top of the frame (before spawns and before any tower
  or projectile acts) record `first_seen: Option<bloon id>` = the on-track, targetable, non-immune bloon
  with the greatest path distance (the clone already has a First sort key for towers; reuse it); the base's
  test becomes `first_seen.is_some_and(|id| that bloon is still alive)` for Churchill, Brickell, the Dart
  Paragon and the paused resume test, behind HYPOTHESIS P-GLOBALBEST (RRBTD6_NO_GLOBALBEST) replacing
  P-BASESEEN's `seen`. Verify with compare.sh on churchill, brickell, paragon, mk_up, geraldo (all must
  stay) and churchill_l10_mk (9 -> fewer position frames). Not yet read: the process-list order
  (is the Map root registered before towers? it decides whether Churchill's test sees frame-start or
  frame-end state; the clone's "turn a frame ahead for Churchill" note suggests the order differs from the
  clone's phase order) and the identity of +0x778 / +0x218: new [read] chunk.
  (2026-12-02, [read] run, live 58.0 build; decomp RootObject/Create@181279bf0, add_process@18127a790, Destroy@180f414c0,
  ProcessRootObject@180f415e0, Simulation/Simulate@180c0c130 l.149-175, FlushProcessList@180c04020, Map/InitialiseMap@180c06680,
  Map/Initialise@181294200 l.94-106, PathManager/.ctor@1812a51b0, Path/FindBestBloon@1812a6ce0, unknown/0x1822feae0 + 0x182606650.)
  PROCESS LIST (answers the [read] chunk):
  a. Simulation +0x138 `process` is a `LockList<RootObject>` (+0x10 inner List, +0x18 queue of ILockAction, +0x20 lock count).
     Simulate runs two passes over it per frame under a lock (the lock is the enumerable's ctor/Dispose): pass 1 calls
     UnHold (holdUntilNextProcess = 0) on every entry, pass 2 calls RootObject.ProcessRootObject(root, time) in LIST ORDER.
     ProcessRootObject runs the root's `processInternal` delegates (subscription order) only if !isDestroyed, !hold,
     !isPaused, pauseCount < 1; it stops early if a delegate destroys the root.
  b. Appending: RootObject.Create(sim) and `add_process` (a root subscribing a `process` delegate) both do
     LockList.Add(root) when !processAdded (Create only if the root already has >= 1 subscriber, else it sets
     hold = 1 and the first add_process adds it). An Add while the pass holds the lock is queued (LockActionAdd) and
     applied at the lock's Dispose, in order: so every root created during a frame (projectiles, bloons from the
     Spawner, sub-towers, effects) joins the END of the list after the whole pass and first runs the NEXT frame.
     add_process on a root already in the list sets hold = 1 (skip until the next pass 1).
     Order in the list = creation order, NOT type phases: a bloon created before a tower is processed before it.
  c. Removing: RootObject.Destroy sets isDestroyed and removes the root immediately (ordered Remove, keeps the others'
     order) ONLY when its byte +0x28 `isProcessOrderImportant` is set (towers, per tower-parity.md l.105); every other
     destroyed root stays in the list (skipped by isDestroyed) until Simulation.FlushProcessList, every 60th frame
     (elapsedSinceFlush > 59), which clears processAdded of destroyed entries and RemoveAlls them.
  d. The Map: Simulation.InitialiseMap makes the Map root at sim start; Map.Initialise adds its behaviours with
     Entity.AddBehaviorFromModels and reads back `pathManager` (+0x98) then `spawner` (+0xa0). PathManager is itself a
     RootBehavior (a RootObject): its `.ctor` inlines add_process(Process) and adds itself to Sim.process (the decompile
     reads Sim +0x18 inside the ctor, which looks null before Create; unresolved, but the order is unaffected). Both exist
     before any tower, bloon or projectile, so PathManager.Process runs FIRST in every frame, then the Spawner (created
     right after it, not read further), then everything created later in creation order.
  e. Consequence for the P-GLOBALBEST plan: `PathManager.targets` is filed at the very start of the frame, before any
     bloon moves, pops or spawns that frame: it is the frame-start state, so `first_seen` (taken at the top of step) is
     right. The CALL-time test (destroyed flag +0x21, distance <= 2000) runs inside Churchill's own Process, i.e. after
     every root created before the tower processed this frame: bloons alive when the tower was placed (they can leak or
     be destroyed earlier in the frame) but NOT bloons spawned after the placement nor projectiles launched after it
     (those run after it). So "popped earlier this frame" only counts roots older than the tower. The clone's
     step_native order is bloons -> towers_phase -> projectiles: equal to the game's only for bloons older than the
     tower; for a bloon younger than a tower (every round-start spawn) the game processes the tower first. Keep the plan
     (frame-start First still alive at the base's call; the clone's order approximates the call-time part) and check
     churchill_l10_mk; a general creation-ordered process list in the clone is a much bigger change, not planned.
  BLOON VIRTUAL +0x778 / FLAG +0x218 (FindBestBloon skip gates, Path/FindBestBloon@1812a6ce0 l.19-28):
  +0x778 = slot (0x778-0x138)/16 = 100 = `Bloon.get_IsInvulnerable` (methods_of Bloon): true when Bloon +0x241 `isInvunerable`
  (set_IsInvulnerable, slot 101; Initialise zeroes it) or the BloonModel's isInvulnerable (+0x97); NOT tower-set immunity.
  +0x218 = `Bloon.nonTargetable` (get_NonTargetable@1812f02e0), the tunnel flag the Bloon takes from the path's PointInfo
  bloonsInvulnerable/moabsInvulnerable (the clone has it: `bloon_nontarget`, `track_inv`, MAP_FEATURES.md l.27).
  So the per-path First/Last/Strong bests skip invulnerable and in-tunnel bloons: the P-GLOBALBEST `first_seen` must skip
  both (and destroyed ones), with no ignoreNonTargetable exception.
- map_alpinerun_adora rt 623: shot 1311 (made 622) hits 926 / 991 / 88 / 744 / 983 / 975 and keeps
  pierce; Black 753, 0.9 from Green 926, is never hit in the game (a candidate-list question: the
  shot sweeps from Adora at (-18, 36) to (-34.4, 8.4) by 623).

### OPEN etienne_l20_r80 (pending/hero_new, 2026-11-29): first diff rt 1308 (planes), bloons 1481
- (2026-11-30) SOLVED 1308 / 1315 (0.751): the game's 540 heads for Bfb 8687 for exactly rt 1308-1310, the frames
  8696 (prev_dist 231.04 from 1307) and 8687 (237.85-237.98) are both on segment 33 by the frame-start distance; 8687 is
  listed first, so Close (no GetGlobalBest leader; BloonManager.GetTargets @0x180fcacc0 brackets sorted by
  CompareBracketClose @0x180fc9650, PathSegment.point (+0x2c) to compareClosePosition = the parent) takes it until 8687
  moves to 34. HYPOTHESIS P-CLOSESEGNOW: a drone's Close reads the frame-start segments (prev_dist), not seg_dist
  (RRBTD6_NO_CLOSESEGNOW; First / Last keep seg_dist, no recording tells them apart since their leader decides).
  rt 1315: the drone's attack (its supplier is the PursuitSettingCustom) fires at 8696, nearest Etienne, not 599
  nearest the drone: HYPOTHESIS P-DRONECLOSEPARENT, the attack's Close brackets ranked from the parent at range 99999
  (RRBTD6_NO_DRONECLOSEPARENT). bloon frames 2118 -> 1618, positions 2293 -> 2000; mk_hero 49 -> 50.
  NEXT rt 1600: UCAV 2647 is replaced by 15567 in one frame (Deactivate + Activate again, as 573 -> 2647 at rt 400);
  the game's new weapon (W lastEmission MinValue at 1600) fires at 1601, the clone's at 1600 (10 UCAVMissiles at
  (-72.41, 127.65) a frame early). Check the clone's order there: UCAV.Deactivate runs in the destroy pass and the
  re-Activate's `uav` search skips spec.ucav towers.
  (2026-12-01) SOLVED, etienne_l20_r80 MATCH: no re-Activate at 1600; 15567 is level 20's permanent UCAV made again by
  UCAV.Deactivate (W lastEmission MinValue, PM = 2647's of 1599, listed after the swarm drones). UCAV.Process
  (VERIFIED-DECOMP @0x180e7c9a0) deactivates in Etienne's turn, so the tower it makes gets no turn that frame
  (no move, no fire); the clone's expire_subs made it before the tower pass, so it fired at 1600. HYPOTHESIS
  P-UCAVBACKTURN (Game::ucav_back, RRBTD6_NO_UCAVBACKTURN): that tower skips its turn in the frame it is made.
  Etienne's three base recordings (l03 / l10 / l20) all MATCH: moved from pending/hero_new to pending/etienne
  (`sh tools/rec/compare.sh etienne`; website/count_progress.py counts the folder).
- Swarm drone 540 (Close, group offset (12.99, -7.5)) reverses at 1308 in the game (HM x velocity
  -7.05 -> +2.80 -> +12.78), its twin 512 (Last, same offset y +7.5) keeps easing as in the clone.
  The clone's Close and Last drones both pursue BFB 8696 (clone 18, 230.9 along; DBGHELI p
  (-42.82, 18.9), dest (-29.83, -26.40)). Only four BFBs are out (599 / 8678 / 8687 / 8696, x -82 to
  -103) and none is made or popped then; AT 540 is 599 throughout. Measured from Etienne
  (-112.8, 30.9) 8696 is the nearest (54.7 vs 61.7); from the drone 599 is (53.7 vs 74). So the
  game's Close pursuit switched at 1308 (to 599?) while the clone's stays. Next: PursuitSetting
  Custom.GetTarget for Close (from which point, how often it re-picks) and back-solve the 1308
  destination from the HM velocities.
- (2026-11-30, HEAD f0db5db3, DBGHELI) The clone's pets at 1308: 1 First / 2 Strong / 6, 7 Strong / 8 First on 599
  (clone 9), 3 Last / 9 Last / 4 Close on 8696 (clone 18; seg_dist 230.91 -> seg 32, prev_dist 231.04 -> seg 33:
  1308 is the first frame its two segment lists differ). From Etienne (clone (-112.8, 30.9)) 8696 is 13.1 away, 8687
  18.8, 599 31.6, so a plain Close from the parent can't leave 8696. The game's 540 jumps +9.84 in x velocity in one
  frame (others ease by about 1.6), so its destination moved well to the right: 599's (dest x about -9.3) or 8687's
  (about -22.9); both lie right of the drone at -28.9. Since the switch comes exactly when 8696's lagging segment
  differs from its current one, test: Close's GetTargets misses a bloon whose seg_dist and prev_dist segments differ
  that frame (moving between the bracket lists), so 8687 is the nearest; Last keeps it (the 2026-11-25 entry).
  TRIED (Mac-only, not committed): skipping such a bloon in a drone's Close (full_filter): first diff 1308 -> 130
  (another pet, plane at -142.2), so not as a blanket rule.
  Decomp (PursuitSettingCustom.GetTargets @0x180dd0b40): currentTargetType Strong (TargetType +0x78) ->
  BloonManager.GetTargets then a List.Sort with a comparer; Close (+0x48) with the model's +0x40 (useParentForClose)
  -> BloonManager.GetTargets from parentTower's position; else from the drone. Targetting.GetTargets puts
  GetGlobalBest first, but Path.FindBestBloon keeps only bestFirst / bestLast / bestStrong (All / NonMoab), so Close
  has no leader. Still unexplained; next: BloonManager.GetTargets' Close bracket walk (which segments it lists from
  the point and in what order) (answered below, 2026-12-02) against the clone's typed_target_from_ex.
- (2026-12-02, read lane) PursuitSettingCustom pursuit rules, all VERIFIED-DECOMP, and the clone already has them
  (rt 1308 is SOLVED above; this answers the "from which point, how often" question for the record):
  - How often: every frame, no cache. HeliMovement.Process (@0x180d2c950) calls the current path supplier's
    GetPath (vtable +0x9a8 = PursuitSetting.GetPath @0x180dd15e0) whenever customMovement is off; that calls
    GetPursuitTarget (vtable +0xa18: PursuitSettingCustom @0x180dd0aa0 = virtual GetTargets (+0x928) then
    FirstOrDefault; plain PursuitSetting @0x180dd1c40 = PathSupplierHeli.Targets), then GetPursuitDestination
    (@0x180dd1730), then the virtual FinalTweak (+0xa28). Invalid target (Target.IsValid false, or bloon +0x21
    set) -> lastDestination (+0xb0) kept and targetBloon (+0xc8) cleared.
  - GetTargets (@0x180dd0b40) by currentTargetType (+0xd8): Strong -> BloonManager.GetTargets with the static
    TargetType First (+0x18..+0x28) from the drone's transform (+0x58), then Enumerable.OrderByDescending
    (OrderByStrong); Close -> same call with Close from the PARENT tower's position when model +0x40
    (useParentForClose), else from the drone; any other type (First / Last) -> BloonManager.GetTargets from the
    drone with the type as is. Range is 999999999 in all three, filter = BloonFilter(attack model, +0xa1 / +0xa2
    of the attack model as the camo / flag bytes). No re-sort for First / Last / Close, so BloonManager's
    bracket order (CompareBracketClose etc.) decides; nothing else re-picks.
  - FinalTweak (@0x180dd0700, model +0x41 mustBeInRangeOfParent): destination within parent range^2 (TowerModel
    range, +0x5c) -> kept and stored in lastPositionInsideParent; else the stored spot, first set to the target
    bloon if it is inside that range, else the parent's position. game.rs drone_final_tweak matches this.
  - Port plan: none needed (typed_target_from_ex / pursuit_target / drone_final_tweak cover all three branches).

### BAD SET (pending/bad, round 100 BAD vs every tier 5 / paragon / level-20 hero, 2026-12-09)
- Fixed: P-ZONEBAD (SlowBloonsZone mutators filtered by BadImmunity: silas_l20 matches; scrapper_005,
  ice_050, obyn_l20 now only projectile/state frames differ), P-GALVBAD (Galvanized stun not on a BAD:
  sky_050 bloon frames 0), HYPOTHESIS P-STATEBAD (a shot's own filtered mutator doesn't count for
  DamageModifierForBloonState on a BAD). bad 68 -> 69/112.
- Fixed 2 (ability_auto timing; the recorder's `AB tower model` lines give the game's auto activations):
  P-SWITCHACTIVE (SwitchDisplay.IsActive @0x18118fca0 while its mutator lasts: wizard_050's Lord Phoenix
  recast at 1320 not 892; weapons now match, first diff rt 935 = the known Phoenix 1-ulp drift, a
  BaseProjectile hit a frame late), P-CANCELNOTARGET (ActivateAttack.CanUseAbility @0x181129f80 with
  cancelIfNoTargets: an Attack of the tower with fireWithoutTarget or Attack.CanHaveTarget
  @0x1810d58b0; TargetSelectedPointOrDefault @0x18112be60 default = a bloon inside the world bounds;
  Ability.Activate @0x1811248c0 checks IsReady + CanUseAbility even forced, and forced never sets the
  cooldown: mermonkey_050's 120 Snowstorm refused (BAD off screen), first diff now rt 3592 (a pierce
  240 vs 9999999 at the tower)), P-EXHAUSTPASS (CreateProjectileOnExhaustFraction.CheckFraction
  @0x180fc9470, passOnCollidedWith +0x52: children take the shot's collidedWith; tack_paragon's
  SubProjectiles meet the BAD for 0, 6480 of 7393 first contacts; first diff rt 198 -> 1280, a Zomg 20
  health). Set count unchanged at 69/112 (each recording now diverges later, on another cause). Data: tools/rec/patch_activate_cancel.py
  and patch_exhaust_pass.py patch built game.json (build_game_data.py exports both).
- Open, leads:
  - churchill_l20 rt 597: the game's Armor Piercing Shells auto-cast is at 1449 / 3249 (MOAB Barrage
    593 / 2393); the clone casts both at 594. The forced APS at 400 is still on at 593 (IsActive of its
    ChangeDamageType / MutateProjectileOnAbility, 720 frames, not modelled), but 1449 is unexplained.
  - desperado_050 rt 507: the game's shot 552 and its Explosion crit (x6, 288) at 506, the clone's
    don't (48): CritRollWithDistance chance = 0.025 + 0.0025 x round(tower-to-Target distance); check
    the Target.Position (collision circle) the BAD gives.
  - druid_paragon: (FIXED P-BOUNTYCANUSE: CHIMPS, CanUseAbility false) the clone's ability_auto activated Jungle's Bounty (PassiveAbility, cooldown 0)
    every frame, the game never (no AB line); rt 262 -25 from the Far / Medium SpiritOfTheForest DoTs.
  - sniper_005 rt 540: Retaliation's auto-cast frame (game AB 539) skips a hit in the game.
  - engineer_paragon rt 1308 (ProjectileAtEnd 1012, 100, made 1307), spike_050 rt 1050 (one spike, 10),
    ice_paragon rt 5462 (FIXED P-ABILITYSLOWZONE, below).
  - Cash/children at the BAD's pop: sniper_paragon rt 292, wizard_paragon rt 567, super_050 rt 2395,
    bucc_paragon rt 950 (pierce 28 vs 10).

- Fixed 3 (2026-12-10): VERIFIED-DECOMP P-ABILITYSLOWZONE (ActivateSlowZoneOnAbility: Activate @0x181143090 makes a
  zone, FilterBloon @0x1811433c0 = IsImmuneByTowerSet, the zone's filters, then bloonTag / bloonTags / inclusive as
  SlowBloonsZone; BloonEnter @0x181143260 adds the mutator, BloonExit @0x181143330 removes it, Process @0x1811439b0
  destroys the zone once its timer reaches lifetime x 60). The Ice Paragon's Eclipse of Fimbulwinter has three
  (IceParagon:Eclipse: BAD x0.9, Boss x0.95, the rest x0.7, 25 s). Timing from ice_paragon_bad: cast at rt 5460,
  the mutator on the BAD at 5461, the first slowed move at 5462, the last at 6960 (activation + 1500).
  RRBTD6_NO_ABILITYSLOWZONE; data tools/rec/patch_ability_slow_zone.py (patched on the PC and the shared Mac data;
  build_game_data.py exports `slow_zones`). ice_paragon_bad bloon frames 1939 -> 0, still DIFF on 78 position
  frames: from rt 965 the Shard ring the paragon's spawner makes on expiry (CreateProjectileOnExpireModel,
  ArcEmission 6 / offset 45, useRotation false) starts at -4.4767 deg in the game, -4.537 in the clone. Set counts
  unchanged (bad + types_t* + lives + hero_levels 3787/4438, the 183 Ice recordings 166).
- Fixed 4 (2026-12-10): VERIFIED-DECOMP P-PICKUPTRAVEL (Pickup.Process 58.2 @0x180ff5180 runs before
  ArriveAtTarget.Process @0x180face00, which places the projectile absolutely on its curve until arrivedAtTarget:
  a cursor-found cash pickup still flying counts its collect frames but shows the 0.25 lerp only once arrived;
  village_005_bad rt 52-73, a Monkeyopolis crate; RRBTD6_NO_PICKUPTRAVEL). VERIFIED-DECOMP P-STEPPERCASH
  (Bloon.RecieveDamage @0x1812f43d0 passes the distribute flag to BloonDegradeStepper.UpdateDamageResult
  @0x181308e40; a bloon whose children differ in total health (the BAD) goes to
  UpdateDamageResultForDifferentTotalHealths @0x1813088b0: each damage point takes 1 off every current step, a
  step at 0 counts and adds its children's steps; cash = GetCashForLayers(model, count, lowest) @0x181307330, its
  own cash + each child's for count - 1. A BAD popped through its DDTs pays its whole tree, the untouched ZOMGs
  included: bomb_050_bad rt 2602 +1334.6; RRBTD6_NO_STEPPERCASH). Newly match village_005_bad, bomb_050_bad,
  bananafarm_001/002 in t17, t20 and t22 (bad + types_t* + lives + hero_levels + 363 farm / village / heli
  recordings: 8 newly match, none newly differ).
- Fixed 5 (2026-12-10): VERIFIED-DECOMP P-WILLDESTROYMOAB (Bloon.WillDestroyBloon 58.2 @0x1812f6770 is false
  for an isMoab bloon unless the DamageModel has overrideDistributeBlocker, so SpawnZombieOnBloonDestroyed makes
  no zombie on a MOAB pop: wizard_paragon_bad rt 566, 17 zombies on 31 popped MOABs popped 52 Ceramics; bloon
  and weapon frames now all match, only 106 projectile position frames (1e-5 drift from rt 5);
  RRBTD6_NO_WILLDESTROYMOAB). VERIFIED-DECOMP P-TADUNINIT (TrackTargetAfterDelay's completedIntialDelay is false
  from creation: shrapnel made in a collision pass, before its first Process, meet nothing; sniper_paragon_bad
  rt 292, four Shrapnel no longer pop DDT 776 at their spawn point; bloon frames 297 -> 0, one Ceramic health
  frame at rt 588 and shrapnel position drift left; RRBTD6_NO_TADUNINIT). VERIFIED-DECOMP P-WITHINANGLE
  (FilterBloonsToWithinAngle.FilterBloon @0x180e16520, the Buccaneer Paragon turrets' attack filter: origin the
  tower position (useTowerOrigin, set once), Vector2.forward turned by originDegrees, |AngleBetween| <=
  angleDegrees x 0.5 (0.5 = 0x3f000000 @0x1843efc28); the axis is fitted to the recording: (1, 0)
  counter-clockwise in the recorder frame; data: tools/rec/patch_within_angle.py, build_game_data.py
  `within_angle`; RRBTD6_NO_WITHINANGLE). bucc_paragon_bad: Right1-3 / Left1-2 now hold fire as the game's do;
  TurretLeft3 still fires at rt 942 (the game's never takes the BAD: check the Target position FilterTarget
  gives for a MOAB, a collision circle?). Its first state diff (rt 950, a pierce 28 vs 10 at the BAD) is a
  separate cause. Before/after: bad + types_t* + lives + hero_levels + Wizard / Sniper / Buccaneer recordings
  (4769 + 217): nothing newly differs.
- Fixed 6 (2026-12-10): VERIFIED-DECOMP P-SUPPORTZONEACTIVE (ActivateTowerSupportZone.IsActive @0x180b34430 =
  isActive +0x80, set by Activate @0x181145400 with the start time, cleared by Process @0x181145d80 once the
  model's lifespan frames < time - start; Ability.IsReady refuses meanwhile): ice_050's Absolute Zero forced at
  120 keeps its 10 s rate zone, cooldown ready at 495, ability_auto's cast at 720. ice_050_bad, ninja_050_bad,
  sky_050_bad and 7 types_t* 0-5-0s now match. CallToArms left out (its own class). RRBTD6_NO_SUPPORTZONEACTIVE.
  VERIFIED-DECOMP P-ALTOVERTIME (AlternateProjectile.GetEmission @0x180c69170 makes and keeps its own Emission,
  +0x78): each alternate's EmissionOverTime has its own delayCompleted. dand_l20: the 2-shot alternate's first
  volley (thrown 274) made at 275 / 278, its next (334) at once; the 3-shot one's first (304) at 305. First diff
  rt 304 -> 606. RRBTD6_NO_ALTOVERTIME.
  dand_l20 next: Transform's morph abilities (Warcry, LeapingSmash) go off at 577 in the clone, right as the
  15 s Transform ends; the game's Warcry is at 891 (2700 x 0.33), LeapingSmash at 1613.
- Fixed 7 (2026-12-10): more IsActive classes that keep Ability.IsReady refusing after the scenario's forced cast
  (compare the game's AB lines with DBGE's DBGAB: same cast, 0.33 x cooldown in the clone, cast + lifespan in
  the game). VERIFIED-DECOMP P-FLIGHTBOOSTACTIVE (FlightBoostAbility.IsActive @0x181167ac0: time < lifespanFrames
  + activation time), P-CTAACTIVE (CallToArms.IsActive: lifespan +0x78 > 0, Process @0x18114d720 counts it
  down), P-DMGTYPEACTIVE (ChangeDamageType.IsActive @0x181156590: its mutatorId on the tower; Churchill's Armor
  Piercing Shells, 1050 frames), P-UCAVACTIVE (UCAV.IsActive = isActive +0x74, cleared by Process @0x1811a29c0 at
  activatedAt + lifespan: etienne_l20's UCAV casts now at 1599 / 6099). P-ROSAEJECT: Rosalia's Scatter Missile weapon has no FireFromAirUnit, so its
  OriginProjectile starts at the tower's spot. P-BOOSTRECAST: Mutable.AddMutator resets a boost of the same id
  on a recast. HYPOTHESIS P-BARRAGESTACK: a MOAB Barrage recast keeps the earlier bloon behaviour too (churchill
  rt 597 / 654 hit cadences). rosalia_l20_bad and village_050_bad now match; churchill_l20 first diff 597 -> 879.
  Left: churchill_l20 rt 879: every Churchill L20 MachineGunProjectile hit on a DdtCamo is 24 in the game (bad and
  types_t93/churchill_l20_t93, barraged or not), 16 + 4 in the clone; CeramicRegrowCamo / Bfb / Moab / Zomg / Bad
  get 20 / 16 / 16 / 16 / 16 in both. Ruled out: the barrage mutator, BloonModel/Tag enum (58.2 values are single
  bits, Ddt 0x800, Lead 0x2: no combined value), BloonModel.HasTag(string) @0x1814b78c0 (plain tags array;
  DdtCamo's raw tags are Ddt / Moabs / Camo, bloonProperties 3), DamageModifierForTagModel.DoesApplyBonus
  @0x18152eb80 special cases ("Grow" with "Lych", "Camo" via Bloon.ReceivesCamoBonusDamage). Next: the raw
  MachineGunProjectile's behaviour list (a modifier the extractor drops?) and the Stun state mod (+4, must_mod). heli_050: the
  ability_auto Marine at 499 stands at (-34.08, 7.90), 10 from the heli at (2.4, -9.7), while the forced and the
  1995 ones stand 10 straight up (CreateTower.Exhausted @0x180caef70: no valid Target, so the projectile's spot
  + the model's +0x38 offset; the recorder sets no preset); the clone reuses the forced cast's spot. sniper_050:
  the game's Supply Drop auto-cast is at 5519 (119 + 5400), the clone's at 5400 (cooldown from rt 0, full start);
  IsReady / IsActive / ActivateAbilitiesOnAbility (other towers only) don't explain it. etienne_l20: Drone Swarm
  (game 2062 / 5062, clone 990 / 3990) is DroneSwarm.IsActive (+0x74, same stub), set by Activate @0x181160c70 and
  cleared only when the drones are back (Process @0x181161350 / StartMovingBack @0x181162390), 1662 frames after
  the forced 400; needs the return flight (P-SWARMACTIVE from the visuals session is on master: check whether
- Bloonscrapper 5-x-x suction centre (2026-12-18, 45 min; the biggest position-only cluster in the types / xpath sets,
  about 20 recordings: scrapper_500_t42/t44/t46, scrapper_502_* / scrapper_520_*, first diff a held bloon's y 1-2 ulps
  at rt 15-73). ScrapperBloonBehavior.Move (58.2 @0x1812ffe90) is the clone's step op for op (centre - position via
  @0x180514a00; Vector3.Normalized @0x181287b00 -> @0x181287a60: magnitude (x*x + y*y) + z*z, sqrtss @0x1812884d0,
  three divss; x suctionSpeed @0x1812886c0; Vector3Boxed + @0x181286af0). The inputs differ: scrapper_500_t46 bloon
  446 grabbed at rt 13, the game's steps rt 14-16 are reproduced exactly (f32) with centre (-135.50346, -27.164967, 10);
  the clone's centre is (-135.50346, -27.16497, 10) through rt 17 and becomes -27.164967 at rt 18 (DBGSUCK trace). So
  the rotation get_SuctionCentre turns the (0, 24.6, 10) offset by lags in the clone by a few frames. Next: trace the
  clone's tw.game_rot over rt 10-20 and read which rotation BloonscrapperDisplayBehavior.get_SuctionCentre
  (@0x181024890) uses and when the game's changes (the attack's RotateToTarget, rate 0.05 s at 5-x-x).
- Bloonscrapper 0-5-0 round-end ScrapToCash short (2026-12-18, 45 min, not fixed): gaps_boss vortex / blasta / dread / phayze _scrapper_050 at the round-40 end, game +774 vs clone +262 (vortex: clone scrap 122). 58.2 adds AddToScrapper.OnBloonDegrade (VERIFIED-DISASM @0x180fa9dc0; Initialise @0x180fa9a30 subscribes it when giveScrapOnDamage (+0x50) is off, OnBloonDamaged when on; no 58.2 model has it on): from Bloon.Degrade (@0x1812f0160) -> BloonManager.BloonDegrade(projectile, bloon, tower, damageResult), with isScrapMode (+0x48) and the projectile its own: tower's Bloonscrapper.AddScrap(scrapPerLayer (+0x4c) x damageResult.nonRegrowDamage (+0x2c)). The clone has no such hook. Tried in the hit macro (scrapPerLayer x the damage tally when n > 0): no match changed over 60 scrapper 0-3..0-5 recordings and blasta overshot (game 757, clone 457 -> 883), so the tally is not nonRegrowDamage here or another projectile carries the model; check which projectiles of 0-5-0 have the AddToScrapperModel and the per-degrade nonRegrowDamage before retrying. (2026-12-18 later: only attacks[0].weapons[0]'s secondary emission has it, isScrapMode, scrapPerLayer 2. 58.2 Collide (@0x180fa9490, disasm 0x180fa9903 / 0x180fa9956) = the clone's: non-MOAB (1 + camo/regrow stripped) x scrapPerLayer, MOAB (+0x92) scrapPerLayer. So the overshoot is in the degrade side: which hits raise Bloon.Degrade with that projectile (the held bloons' shredding may not run through the hit macro) and its nonRegrowDamage.)
  what's left is the flight itself). scrapper_050: game AB 4619 (ScrapCash only), clone 1485 for both abilities.
  The game's 0-5-0 ScrapCash cast times vary with play: mkt_military 906 (no forced cast), r33 1484, types_t42
  1299, t44 1403, t60 3163, t62 3044; ScrapProjectile is never auto-cast in bad/types. The clone lacks
  BloonscrapperAbilityBehavior.ModifyAbilityCooldownScale (VERIFIED-DECOMP 58.2 @0x18114c4d0): while
  Bloonscrapper.scrap (+0x78) > BloonscrapperModel.maxCapacity (+0x30) and overfillPercentage (+0x64) != 0,
  scale += (int)((scrap - maxCapacity) / (MaxCapacityWithOverfill - maxCapacity) / percentThreshold (+0x30) x 100)
  x percentCooldownPerThreshold (+0x34) / 100 (overfill only, so not the BAD case). ScrapToCash.AbilityAvailable
  (@0x18118b9f0) is cashMultiplier != 0 (always). sniper_050 / scrapper_050 bad both look like a full cooldown
  from rt 119 (5519 = 119 + 5400, 4619 = 119 + 4500) though Ability.Activate(true) @0x1811248c0 doesn't set it.
  heli_050 Marine: TowerManager.CreateTower @0x180e1f3d0 doesn't move an overlapping tower; the 499 Marine's spot
  (10 from the heli, the first Marine still at the 10-up spot) has no source in the recording yet.
  (2026-12-15) CreateTower.Exhausted (58.2 @0x180fd4f30): with createTowerModel +0x44 the spot is the projectile's
  Target.Position (Target.get_IsValid is read and ignored), else the projectile's position; +0x40 goes on z only.
  gaps_boss *_heli_050 (ability_auto only, no pick): Marine 2153 at (-92.96, -28.49), 20 from the heli at the tower
  spot, from projectile 2145 (exhausted at elapsed 502); no bloon near it. UsePresetTarget.SetTarget (@0x1811379f0)
  has no direct caller (virtual slot 93): find who sets the Special Poperations attack's target without a pick.
- alch_050 ability_auto recasts (gaps_boss *_alch_050 rt 3194, mkt_magic/alch_050_mk_off, bad/alch_050_bad, more_mk
  mkhalf*, types_t62): the game's Total Transforming Tonic is used again 2401 frames later (AB 792 -> 3193, 1319 ->
  3720 -> 6121), the clone's 2400, and its Transformed Attack throws one frame longer (419 vs 418, the game's #401 at
  1993; ATR back to 45 in the 1993 block). Ruled out: rounds inactive (the clone never pauses; bloons on through
  1099), Ability.UpdatedModel's cooldown x (left / frames) float round trip (exact for 2400 / 1200 / 2094 +-1),
  Ability.Process's abilityUpdated branch (only AbilitiesChanged, then ticks). Next: whether the mutated (transformed)
  tower model's AbilityModel has other cooldownFrames (UpdatedModel scales by the old model, sets by the new), and
  ActivateAttack createdAt vs the clone's temp attack frames.
  Not a general ability-timing rule: ability_auto recasts elsewhere are exactly the cooldown (gaps_boss bloonarius_*:
  ace_050 692 -> 2792, beast_050 496 -> 1996 -> 3496, bomb_050 every 600, boomerang_050 891 -> 3591, desperado_050
  593 -> 2393). The Tonic is the only ability with IncreaseRange (Tower.AddMutatorIncludeSubTowers, 58.2
  @0x18116c000) plus turnOffExisting; keeping its range_up through the last frame changes nothing (tested). Its
  Transformed Attack is on the tower from rt 1 (ATR index 2, lastEmission int.MinValue), where other ActivateAttack
  attacks aren't listed before use. ActivateAttack.Activate (@0x1811293d0) sets createdAt and AddProcess
  (@0x181129860) subscribes the attacks to its own root; Process (@0x18112a930) removes them once
  time - createdAt >= lifespanFrames.
- P-PRELEAKCD (darkdungeons_dand_l10_r40): the 399 barriers (objects 26e37e92b40 / 900 / 6c0 / 000, 26e474b6d80)
  are destroyed at elapsed 652 and not reused before 1149, so CreateProjectileOnAbilityActivate.IsActive (58.2
  @0x181158060: spawnedProjectiles.Count > 0, Process @0x181158210 drops destroyed ones) is false after it.
  Ability.IsReady's other refusal (model +0x8d, round time >= 10800 frames) does not apply. Still open: the forcing
  also activates Transform (a morph), which may give Magic Barrier a fresh object or cooldown.

### GAPS_LOS SET (pending/gaps_los: Tack / Bomb / Boomer / Wizard / Ninja 2-0-0 on every map, 410/410, 2026-12-10)
- FIXED (P-QUATMULVEC, VERIFIED-DUMP) spillway_* (all 5): not a LOS rule but the track points, 1 ulp off from
  Spillway's rotated "Curve" levels (localRotation (0, 0.70710683, 0, 0.70710683), scale (-1, 1, -1) / (1, 1, 1)).
  SimRecorder's `node` lines (b7287d65: every path node's Transform.position bits, recorded with
  los_probe/spillway_nodes) settle it: Unity's native quatMulVec in f32, u + u.x m0 + u.y m1 + u.z m2 with
  m0..m2 the columns of (R - I), per level (p x scale, rotated, + localPosition): 0 of 270 node components
  off (C#'s Quaternion * Vector3 matrix 15, the old double rotation more); with the exact nodes the spline
  gives 0 of 1959 points off. export_map.qrot_f32; RRBTD6_NO_QUATMULVEC. Also fixes area corners against the
  dumps on Ascent (3), Dark Path (22), Mushroom Grotto (33). rounds_maps 8 / map_mechanics 19 re-export the 7
  maps with a rotated level (extract_all.QUATMULVEC_MAPS); local data patched with only the changed values.
  Spillway recordings: 30 / 31 match (map_spillway_silas_l10_r40 differs as before, a Silas lead).
- FIXED (P-THROWCACHEZ, VERIFIED-DECOMP) coveredgarden_boomer / _ninja and los_probe/coveredgarden_boomerang_0..5:
  not the eject rule. The towers stand on WindowLowerLeft (type 3, isDisabled but active, 200 high), so
  Position.z = 200 (Map.GetAreaAtPoint 58.2 @0x181297940 never checks isDisabled). Attack keeps its
  PathSegmentInRange list (FindTarget @0x1810d6030 rebuilds it only while isThrowCacheInitialised is unset;
  Initialise, UpdatedModel, Tower.UpdateThrowCache from Map.BlockersChanged / UpdateActivePaths / ... clear it).
  At rt 1260 the window goes: Map.DestroyArea (@0x181295230) sets the towers' z to 0 but calls BlockersChanged
  only when blockers went, so the 200-high lines of sight stay and the 30-high HedgeBlocking never blocks
  (75 of 210 probe throws on segments behind it). Height term (vtable 0x228) =
  TowerModel.GetPrimaryWeaponThrowMarkerHeight @0x1814ff900: the first attack's first weapon's ejectZ when
  WeaponModel.UseThrowMarker (@0x18151ec00: eject != 0), as the clone had. Tower.los_z; RRBTD6_NO_THROWCACHEZ.
- FIXED P-FIRSTBRACKETSORT (VERIFIED-DECOMP): encrypted_ninja and los_probe/encrypted_ninja_0..4. A placed tower's
  First / Last brackets come from Attack.SetVisiblePathSegments (58.2 @0x1810d8ca0): GetPathSegmentsInRange
  (paths in order, segments ascending) LINQ OrderBy (stable) by distanceUntilLeak (b__48_0 @0x1810ea560), Last
  that list backwards. Encrypted's 3 paths share a length, so equal segments go path 0 first (rt 2883 Black 795
  over path 1's Pink 835; rt 3013 Black 827 over Green 1466); the clone broke ties by path-list rank. An
  on-the-move tower's GetPathSegmentsInRangeFast (@0x1810d6270) uses List.Sort (dotnet_sort). Only with more
  than one path. RRBTD6_NO_FIRSTBRACKETSORT.
- FIXED P-STARTWROT: geared_tack rt 715. The recorder's start tower on Geared's caught-up gear has Tower.Rotation
  -1530.0001 (W lines); the clone took its position from the first W line but kept rotation 0, so the 2-0-0's
  tack ring went out at exact angles (low bits off). The rotation comes from the W line too (test harness only).
  RRBTD6_NO_STARTWROT.
- FIXED HYPOTHESIS P-SEEKROUTESEG: bloonariusprime_wizard rt 1470. For TrackTarget's GetClosestTarget a bloon a
  route took to another path this frame is still on its old path's segment (Path.Process @0x1812af4b0 refiles
  by path and distance; projectiles see the lists from before the move), while a tower attack sees it on the new
  path (P-ROUTESEG, pending_574 map_balance_benjamin rt 3140: Black 953 routed that frame at 0.6 is among the
  Trojan's targets). The bolt, with no target, doesn't turn for Black 421 just routed from path 1's end to
  path 2's start 6 from it. Bloon.routed_from; RRBTD6_NO_SEEKROUTESEG.

### TYPE SETS (pending/types_t<round>, one single-path tier or hero level 10/20 per recording on Tutorial, abilities auto, 2026-12-10)
- Brickell (2026-12-15): 6 of 7 failing type recordings fixed (P-MINEFIRSTOPEN, P-BLASTFREEZETWICE, P-BLASTMEGA (replaced P-BLASTANYTRAVEL in the merge),
  P-PLACESIMTIME, sim-fixes-done.md; also gaps_abil/brickell_l20_a1_rstart, update58/hr_admiralbrickell_l10_team). OPEN types_t60/brickell_l20_t60 rt 1768: the Explosion 1088 of SeaMineSeeking 927
  (at (-22.43, -37.78), radius 35, pierce 20) hits 11 bloons in the game, the 11th Ceramic 1079 (prev (-33.78, -73.09),
  cell_pos (-35.08, -73.09), 37.09 away, inside 35 + 8) last; the clone has 1079 among its grid candidates and hits the
  other ten in the same order, then a hit test refuses 1079 (grid_hit passes it; likely `GameGrid::visits`, not
  checked). Probably a CollisionGrid bucket-walk question
  (GetInRange / MoveNext), not Brickell's; check against the grid recordings (mortar_025, map_erosion_mortar_502) first.
- Sets: types_t17 (regrow), types_t20 (black),
  types_t22 (white). Some t20 scenarios add a DartMonkey-205 helper (alchemist). Scenarios tools/mod/scenarios/types/t<round>/.
- Fixed (2026-12-10): HYPOTHESIS P-WINDGROW (a MoveWithWind-carried bloon whose wind came after it grows before
  the carry steps it: scrapper_100_t17 rt 263, the ejected RedRegrow turns Blue and steps 0.729 x 2.9);
  VERIFIED-DECOMP P-TAGSANY (FilterWithTags @0x180f42900 passes any of its tags; data now "Grow|Purple",
  tools/rec/patch_tags_any.py patches built game.json / mk subsets; Ezili's Heartstopper had never fired);
  HYPOTHESIS P-ACTOWN (ActivateAttack.CanUseAbility asks only the ability's own attacks, a track-fallback
  supplier counting as able: ezili_l10_t17's Heartstopper auto-cast at 3188 = the first Regrow, MOAB Hex never
  without MOABs; obyn_l20_t17's Brambles at 2393 with no bloon on screen, its AT line "-1 1").
  Counts: types_t17 340 -> 347/385, types_t20 344 -> 346, types_t22 339 -> 341, bad 69 -> 70 (corvus_l20_bad);
  newly match also heli_030_t17, heli_040_t22, ninja_010_t17, scrapper_{010,020,100,200,300}_t17, corvus_l10/l20_t20.
  No set dropped (scrapper, _scrapper_582, the 16 cancel-no-target towers' sets, lives, hero_levels, mk_hero, sky).
- Fixed (2026-12-10, types_t42 rainbow 142 -> 215/286): VERIFIED-DECOMP P-EMITABS (Spawner.AddEmissions
  @0x180f71bf0 adds (float)Simulation.time.elapsed to each emission time in f32, Process compares with
  (float)elapsed: round 44's third Zebra group, 16.833334 s x 60 = 1010.00006, comes on round frame 1010 when the
  absolute sum rounds down; every super_* t42 and most spike/sniper/tack/wizard t42); VERIFIED-DECOMP P-HITREGROWN
  (Bloon.Degrade @0x180fb1ad0 calls CreatedChildren once per Damage over the final children with the hit bloon's
  layerNumber / lowestLayerNumber: under a regrown hit bloon every new child of the cascade gets lowest 0;
  boomerang_003_t42 rt 533); HYPOTHESIS P-BIRDGROW (a Gyrfalcon pet hits in its own Process: a regrow bloon sent
  in or before the pet's first frame has had its Grow that frame, so a snatch at the ceiling starts the timer a
  frame later; beast_003_t42 rt 78 -> 258).
- Fixed (2026-12-10, t44/t46 tower pass): VERIFIED-DECOMP P-FREEZEHITTAGS (Freeze.Collide 58.2 @0x180fe4020 reads
  the FreezeModifierForTags tags of the bloon hit only, and AddMutatorForNumLayers cascades that lifespan to the copies
  the hit made: ice_040 Snowstorm on a Zebra, its White copy keeps 360 frames, not White x0.5; RRBTD6_NO_FREEZEHITTAGS);
  VERIFIED-DECOMP P-CHILLMOABONLY (Chilled.Collide @0x180fb9180: slowMutator on a non-MOAB only without affectMoab
  (ChilledModel +0x58), moabSlowMutator on a MOAB only with it: sky_004 / sky_005 slow no non-MOAB, the game's
  ChilledSlow only on MOABs; RRBTD6_NO_CHILLMOABONLY). Newly match ice_040_t42/t44, sky_004_t42/t46,
  sky_005_t42/t46; t42 215 -> 218, t44 222 -> 223, t46 224 -> 226; none newly differ (t17..t60, bad, lives,
  hero_levels).
- Fixed (2026-12-10, t60 MOAB-class pass): VERIFIED-DECOMP P-TAKEDOWNOFFMAP (TargetGrapplable.GetTargets
  @0x180de4610: BloonManager.GetTargets over the range + FilterBloon, no screen bound: bucc_040/050_t60 hook the BFB
  at x -175.9; RRBTD6_NO_TAKEDOWNOFFMAP); HYPOTHESIS P-DISTSETDEEP (DistributeToChildrenBloonModifier's 1-layer
  mutator is copied to the hit's copies, so every layer passes overkill on: super_040/050_t60, Tech Terror's 2000 on
  a BFB destroys the whole tree, HB "Bfb True", +920; RRBTD6_NO_DISTSETDEEP); VERIFIED-DECOMP P-MOABCANCEL
  (TargetMoab as the only supplier, <GetTargets>d__4.MoveNext 58.2 @0x18111eb10 = Attack.GetVisibleTargets of
  MOAB-class bloons: a cancelIfNoTargets ability (MOAB Assassin / Eliminator) waits for a MOAB in sight; bomb_040/050_t60
  first auto-cast at 238, not 199; RRBTD6_NO_MOABCANCEL).
- Open, leads:
  - scrapper_* in t62 / t93 / t33. FIXED part (P-SECLINK): the x-x-3/x-x-4 SuctionProjectile (the
    MultiEmission's secondary) has its own LinkProjectileRadiusToTowerRange, so its radius is the tower's
    range (60), not the model's 30 (game suction hits reach 59.99 past the bloon's edge; game_data 33
    range_radius on the secondary). First difference now scrapper_003_t62 rt 96 (was 8), _t33 rt 2167 (was
    2078). Next lead: the third held pair (Purples 528/536, sucked in at rt 43-44) is shredded at rt 97 in
    the game, rt 96 in the clone (pairs at 61 / 79 match, 54 frames after the suction hit): compare the
    held bloon's move to the suction centre (game WC lines) with ScrapperBloonBehavior's Move / the
    arrival frame (+0x90). The 0-x-x scrapper diffs (030, 040, 050, 300-500) are something else.
  - ice_004 / ice_005 (t44, t46). Mutable.AddMutator (58.2 @0x180f34f20) on an id already there resets it to that
    mutator's own total (+0x28), and a copied mutator's total is what was left at the copy; Bloon.AddMutator
    (@0x180fb0520) cascades to childrenCreatedOut. That explains Black copy 682's 45 but not the White copies' fresh 90.: a hit on a frozen Rainbow (ice_004_t46 rt 287, Ice:Regular:Freeze 45 left): the
    game's White copies get a fresh 90, the Black copy keeps the inherited 45, the hit bloon 90; the clone gives every
    copy the inherited 45 (a freeze-immune copy doesn't take the parent's freeze, then the cascade adds it fresh?
    needs Bloon.CopyMutatorsFromBloon / AddMutator cascade read).
  - mermonkey_050_t46 rt 131: the 6-frame targetless weapon (pierce 240) fires again in the game (PO 293), not in the
    clone (one shot at 125). Mermonkey-specific.
  - The t44/t46 tower diffs have no one shared type cause: first diffs differ per tower (druid_050 weapon 2 at 596,
    alch_050 / village_040 a last-frame throw, desperado, engineer_004, dart_040, scrapper set gap, sky_050).
  - heli_030_t42 rt 434: a ZebraRegrow Downdraft blew back to the entrance (173.6) leaves it a frame early in the
    clone. druid_040_t42 rt 122: FIXED 2026-12-15 (Vine Crush's MultiInstantEmission, P-MULTIINSTANT).
  - t42 rest (71): untriaged; many heroes (adora, brickell, churchill, corvus, dand, etienne, jones, obyn, psi,
    rosalia, sauda, silas, gwen), desperado_*, druid_*, mermonkey_*, scrapper_*, heli_*, ice_*, engineer_*.
  - Alchemist, every tier in t20 (5-6 state frames): the potion's target is popped by the helper Dart in the
    same frame (alchemist_001_t20 rt 553): the game expires the potion and makes its AcidSplash that frame
    (pierce 15 at the bloon's spot), the clone jumps the potion there (ArriveAtTarget.OnBloonDestroyEvent) and
    splashes a frame later. Not a type rule; the exhaust order vs the Dart's collision. FIXED 2026-12-10 by
    P-ARRIVENOW (58-leads.md); the t20 set was not re-run.
  - sky_400_t20 rt 244: Windlash re-blows Yellow 698 (a copy made by a 2-layer hit on Black 653 at 213, WI
    lines for both) 30 frames later; the clone doesn't re-blow the copy (windlash_step / wl state of copies).
  - ezili_l10_t17: Heartstopper's auto-cast shot is one frame early in the clone (3188 vs 3189: the game's
    processOnActivate shot after an ability_auto cast waits a frame) and its pierce is 10000000 vs 9999999
    (a +1 pierce buff, Sacrificial Totem?, on the ability attack in the clone only).
  - scrapper_003/004 (both sets): the hover air unit, the known scrapper set gap (scrapper 14/17).
    2026-12-14, types_t17/scrapper_003_t17 (first position diff 92 -> 2709): FIXED P-HOVERDIST3D (the hover's
    speed boost range test is 3D: a held bloon at z 260 never boosts a stayInTowerRange hover), P-HOVERZONENOW
    (the hover's followAirUnit slow zone meets bloons moved after the towers from the hover's new spot),
    P-ZONESAMEID (a zone slow with an id a hit slow already holds adds nothing), P-CHARGEHELD (HYPOTHESIS: the
    charge's GetTarget finds held bloons near the hover; since backed: GetClosestTarget @0x181309fb0 falls back
    to a grid query over off-track bloons when offTrackCount +0x224 >= 1, ScrapperBloonBehavior.Attatched raises
    it, Path.Process @0x1812af4b0 leaves them out of the segments; the centre-point test is INFERRED and
    wind/trance off-track bloons are not added yet).
    Then FIXED: P-CHARGEREMAKE (Bloonscrapper.UpdatedModel @0x18102d2f0 always calls UpdateProjectile
    @0x18102d200: the charge's model update remakes the ShredHitProjectile), P-CHARGESUCTION (ChargeMutator.Mutate
    @0x18104ec90 x3 suctionSpeed +0x34 while charging), P-SHARECD (AbilityShareCooldownWithAbility.Activate
    @0x1811233f0: the other abilities named in abilityIds start their own cooldown; data field Ability.share_cd
    from build_game_data.py; existing game.json patched with tools/rec/patch_share_cooldown.py, so hosted data
    needs a rebuild), P-SCRAPSTRIP (AddToScrapper.Collide @0x180fa9490 strips Camo/Regrow from a non-MOAB base id).
    Newly match: scrapper_003_t17/t22, 004_t17, 030_t17/t33/t46, 040_t20/t22/t33/t44/t46/t60, 050_bad/t42/t44.
    OPEN: scrapper_040_t17 rt 124 ScrapProjectile 675 hits Red 663 one frame early (pierce 9999998 vs 9999999;
    bloons all match); the charge mutator's expiry remake (UpdatedModel at removal) is not modelled.
    2026-12-15 FIXED P-CHARGELEAK (HoverMovement.OnBloonLeaked @0x18105cd10: cd -= chargeRefreshAfterLeakFrames,
    0-0-4 45 s, 0-0-3 0) and P-CHARGETOWER (the charge's GetClosestTarget is centred on the owner proxy +0x58 =
    the tower, no filter: segments within 27 of the tower, else held / off-track bloons within 25 + radius 8 = 33
    of it; t20 / t22 / t42 0-0-4 charge frames fit to 0.1). P-CHARGEHELD's hover-centred test is now only the
    RRBTD6_NO_CHARGETOWER fallback. Newly match scrapper_003_t20/t60/t93, 004_t20/t22, cmb0209, cmb0354; none newly differ (28 sets).
    Charge times in each recording: ShredHitProjectile destroys (`X destroy 402`) = charges; lives drops = leaks.
    FIXED 2026-12-17 scrapper_500 rotation (P-SCRAPTURN, HYPOTHESIS): the W lines carry the tower rotation every
    frame. types_t62/scrapper_500_t62: the 5-0-0's throw started at rt 11 turns the tower at rt 12 to Purple 446
    where it is held (-144.38, -22.9) = -66.42551 (the old "99 - angle / one slowed step" reading was wrong), AT 393 0
    stays 446 at rt 12-13 and drops at 14, after the bloon's first suction Move at 13; scrapper_500 rt 77-79 and t42
    rt 14-16 the same (capture, then two frames). The clone refused the off-track target at once. Left after it:
    a 1-ulp turn at the throw's end (t42 rt 19: the clone turns -67.616646 -> -67.61665 in attack 1, the
    MoabCloseAttack (useMainAttackRotation), not in the point-Target branch; the game keeps it; cmb3019 rt 46, cmb2072 rt 31, cmb0419 rt 385 are 1e-6 the same way).
    Other first diffs (post-c5d628b8): 003/004_t28 rt 151 hover shot 0.05 off; 003/004_t62 rt 81 and 003/004_t46
    rt 183 bloon positions; 004_t60 rt 358 / 004_t93 rt 326 a Bfb 0.03-0.05 off; 004_t42 rt 62; 004_t44 rt 1372;
    003/004_t33 rt 2655 / 3060; 003_t44 rt 657; 003_t42 rt 118.
  - bananafarm_001/002 (31 position frames in both sets): not type-specific.
  - FIXED 2026-12-15 Etienne (P-UAVRESYNC, RRBTD6_NO_UAVRESYNC; heroes.md P-ETIENNEBUFF): drones keep his
    Range:Etienne until the UAV / UCAV's arrival re-syncs them. Newly match etienne_l10_t17/t20/t22/t28/t42/t44/
    t46/t60/t62/t93, etienne_l20_t17/t20/t22/t33/t42/t60; nothing newly differs. OPEN: etienne_l10_t33 rt 2098 and
    etienne_l20_t28 rt 2269 (a drone's HM y 2e-6 off: heli repulsion float order), etienne_l20_t93 rt 1195 (drone
    463 sets off with vy 0.01226 vs game 0.0075; its 4 neighbours 15 away in a ring, sums match, so the goal or
    the neighbour list differs), etienne_l20_t44 rt 402 (the 10 UCAVMissiles made 400 off by ~0.015: homing),
    etienne_l20_t46 / t62 / bad untriaged.
  - CLAIMED by the hero session (claude/visual-gaps-cae426, 2026-12-10): every hero recording in types_t17..t46
    (169 differ on 2026-12-10's master + f82f630d / b42a5d87: adora, benjamin, brickell, churchill, corvus, dand,
    etienne, ezili, gwen, jones, obyn, pat, psi, rosalia, sauda, silas at l10 / l20). The type researcher takes the
    towers. Set counts then: t17 347/385, t20 345, t22 341, t28 347, t33 352, t42 139/286, t44 220, t46 222.
  - OBYN l10 (2026-12-15): P-WALLCASH (heroes.md); left obyn_l10_t93 (the expiring Totem's zone, heroes.md OPEN), t62 (20 position frames).
  - SAUDA l20 / NINJA 0-4-0 (2026-12-15): P-SAUDALV19 (heroes.md), P-SABOTAGERT (ninja.md). ninja_040_t17 / t42 / t62 FIXED
    2026-12-16 (P-SABOTAGEFRAMES / P-WINDGROWCOPY, ninja.md). (2026-12-15, later) Sauda's lv7 / lv11 bonuses ported (P-SAUDALV7); the Sauda-only failures were Sword
    Charge's ClearHitBloonsWhenNoLongerColliding (HYPOTHESIS P-FORGETGRID, heroes.md): sauda_l20_bad / a1_early match;
    OPEN sauda_l10_t62 rt 1022 (MOAB re-hit the rule doesn't give), sauda_l20_t62 rt 1035, sauda_l20_t93 rt 982.
  - EZILI (2026-12-16): P-IGNMUTATOR (Heartstopper's IgnoreDmgImmunity mutator) / P-HEXJUMP (MOAB Hex jumps
    on pop), heroes.md EZILI. Left: l10_t22 / t46 (Heartstopper pierce, rt 3586), l10_t60 / t93 / l20_t60
    (list order only), l10_t62 / l20_t62 (position only), l20_t93 (bloons exact after P-CLEANSEMORE,
    2026-12-16; list order from rt 776 and one health frame at 812 left: heroes.md).
  - CORVUS l20 (2026-12-16): FIXED VERIFIED-DECOMP P-HAUNTPURPLE (RRBTD6_NO_HAUNTPURPLE): Haunt.Initialise
    (58.2 @0x1813518d0) clears bit 8 (Purple) of the haunted bloon's model bloonProperties (+0x80), which
    Bloon.PreCheckDamageOutcome (@0x1812f3d20) tests (types_t62/corvus_l20_t62 rt 26: the Spirit, immune 73,
    pops haunted Purple 533). Newly match corvus_l10_t22 / l10_t62 / l20_t60. Left: corvus_l20_t62 rt 2463
    only (Spirit pops MOAB 1263 at the track end into Ceramics at 1093.28 - 6.675 k; the 1093.28 one leaks
    at once in both; Ceramic 3046 at 1086.60 (radius 8, past the Ceramic leak point 1076.2-1077.5) is hit
    at rt 2464 by the Spirit and by the Haunt Explosion made at 2463 before it leaks in the game, while
    the clone moves / leaks it first (rt 2464 DBGDMG: Explosion hits only 3055 and Purple 635). Look at
    how a bloon made in a tower's turn takes its first Bloon.Process leak check); l20 t22 rt 1721, t33 1939, t42 526, t46 1086:
    the Spirit's projectile 0.3-0.8 off (the Spirit movement family, heroes.md).
  - T5 WIZARD / ALCH / SPIKE (2026-12-16): P-CREATEDACTS / P-MORPHAGAIN / P-LASTTHROWKEEP / P-RECASTSAME (sim-fixes-done.md), +48. Left:
    spike_050 rt 1024 (the second Spike Storm volley picks different random spots from the passive one; the game lands both identically),
    wizard_050_t60 (clone auto-casts Summon between frames at 1319; game casts in frame 1320 after the Wall of Fire throws),
    heli_050 (the Marine's spawn spot from CreateTower.Exhausted @0x180fd4f30 unexplained).
  - Untriaged (first look only): heroes adora, benjamin, brickell, corvus, dand, etienne, jones, rosalia, silas,
    churchill (t20; claimed above); towers desperado_004/040, druid_040 (all 9 FIXED 2026-12-15: P-CANCELFILTERS / P-MULTIINSTANT / P-VINEOWNWEAPON / P-INSTANTGRIDMARGIN), druid_400, engineer_400_t20,
    mermonkey_003/004, mermonkey_040 (9/11 FIXED 2026-12-15, P-TEMPANIMKEEP / P-PODPREV), mortar_040, ninja_040_t17, sky_020_t17, village_040, ace_040 (FIXED 2026-12-15, P-GZPMSWITCH).
  - FIXED 2026-12-15 mermonkey_040_t17/t20/t22/t28/t44/t60/t62/t93 (t33 already matched): Riptide Champion's
    ActivateAttack weapons keep animationStartedAt between activations (P-TEMPANIMKEEP: the throw the last 3 s
    cut short spawns as the next activation's first throw starts, Weapon.Process 58.2 @0x180f41f80); and
    TargetSelectedPointOrDefault keeps the default bloon's spot from the last throw and aims there once no bloon
    is left (P-PODPREV, <GetTargets>d__26.MoveNext @0x181135590; default bloon only inside the world bounds).
    The reset of that point (Process clears it while the Attack is paused) is cleared at the activation's end in
    the clone: HYPOTHESIS.
  - OPEN mermonkey_040_t42 rt 322: ZebraRegrow 310 (degraded at 142 from Rainbow 245 the ability's freeze hit,
    "M copy 310 from 245") regrows at 322 in the game (142 + 180) with no BM line, i.e. no freeze mutator on the
    Zebras; the clone keeps "Ice: MermonkeyFreeze" (layers 2) on the immune Zebras, so Bloon::frozen() pauses
    Grow (the hold is already off by P-FREEZEIMMUNE). Find where the game drops the copied freeze on an immune
    child (FreezeModel.Mutator.Mutate 58.2 @0x181537f40 has no immunity check; Freeze.Collide @0x180fe4020
    checks IsImmuneByProperty only on the hit) before porting.
  - OPEN mermonkey_040_t46 rt 3033: four Whites ~1 unit behind in the game (untriaged).
  - FIXED 2026-12-14 desperado_040 (P-MTPGETTARGET, RRBTD6_NO_MTPGETTARGET): MarkedToPop.Process asks
    Attack.GetTarget (58.2 @0x1810d7550, a fresh supplier query), not hadValidTarget; an unmarked bloon in
    sight at the activation keeps the marking phase. Plus the throw-slot bookkeeping skips an ability with no
    ActivateAttack weapons (Take Aim; RRBTD6_NO_EMPTYABILSLOT). desperado_040_t17/t22/t60 + desperado_050_t42 match.
  - FIXED 2026-12-15 desperado_040 (HYPOTHESIS P-MTPENDLATE, RRBTD6_NO_MTPENDLATE): when MarkedToPop ends (the
    execution weapon ready with no target or its time up) the tower's other attacks stay paused that frame and act
    from the next (types_t62/desperado_040_t62: last execution shot rt 271, the rifle at 275 in the game, 274 in the
    clone). desperado_040_t20 / t28 / a1_moab match; OPEN desperado_040_t62 rt 2926 (MoabFortified health 200 vs
    240), desperado_040_t93 rt 298 (BfbFortified health 1644 vs 1654).
  - OPEN mortar_040_t17 rt 276: Explosion 1641 (r 20) hits Blue(Regrow) 1607 28.72 away (bloon r 8). Read
    58.2 CollisionState.MoveNext (0x182ac0880, the bloon enumerator in the HS stacks; GetInRange 0x182abfc50 /
    0x182ac0640): override -1.0 (DAT_1843efc70) so the object's Radius (Bloon+0x150 = BloonModel.radius,
    UpdatedModel @0x1812f6220); only the query's own bucket or an in-box bucket skips the distance test.
    Game-only data (tools: scratch scan of H vs B lines): Explosion first-frame hits past 28 are 28.24, 28.52,
    28.72, 29.78, all bloons in cell (4,14) (x -152..-162, path dist ~174-179, just past the entrance) with the
    blast in (7,14)/(7,15); non-hits there at 29.47, 29.96, 30.13+ and elsewhere at 28.35-28.6. So a
    near-entrance radius / position effect (trackScale? Bloon.Process sets display scale from
    DistanceToExtraPointInfoBloon; whether the grid radius uses it is unread). No clone change.

- OPEN silas_l10/l20 in types_t* (23 recordings), 2026-12-14: types_t17/silas_l10_t17 rt 1100, a frozen
  (Ice:Regular:Freeze 66/97 left) twice-rimed Blue hit by the main shot (damage 0 + Rime bonus) loses two
  layers in the game (M deplete 1, two `R d` draws, HB Red destroyed; no Explosion PO, no freeze re-add),
  one in the clone (Red left). The same projectile and mutators at silas_l03_r20 rt 179 (Pink) lose one
  layer and emit the Explosion. Counting every Rime stack (no dedup) breaks rt 177. 58.2 SilasApplyRime.Collide
  @0x1810020b0 has a freezeEnablePercentChangeToFreeze NextDouble branch, but the decoded models have it off.
  Next: find what draws the two randoms on that hit (Bloon.Damage of a frozen bloon? the freeze's
  layer deplete?).

- Rosalia in types_t* (2026-12-14): P-INSTANTLASTPOS fixed rosalia_l20_t17; P-KCFIRSTPREV (HYPOTHESIS, a charge
  cast between frames meets the bloons at `prev` on its first check) fixed rosalia_l20_t20's rt 1188 pierce.
  rosalia_l10_t17 / l10_t20 already matched on the pubsync merge. OPEN rosalia_l20_t20 rt 3593 (last 3 frames):
  the game's ability_auto Scatter Missile goes off after rt 3592 (2701 after the 891 cast; t17's after 3591,
  2700), the clone's after 3591. Its attack (First/Last/Close/Strong, FilterOffscreen without radius, range
  9999999) has one candidate, YellowRegrow 9377 at x -153.34 (3591) / -151.67 (3592) / -150 (3593): both cast
  frames are off the map by WORLD_X 150, so the clone's cancelIfNoTargets check (activate_can_target, no
  offscreen filter) lets it through and the game's refuses one frame longer. Needs the FilterOffscreen bounds
  the supplier's GetTarget uses (not 150 flat?) before changing activate_can_target.
- Rosalia in types_t* (2026-12-16): P-KCCAMO (recording-backed: the charge's touch skips Camo while its
  FilterInvisibleModel is on; rosalia_l10_t33's resting charge takes nothing from RedCamo/YellowCamo for 1700
  frames) newly matches rosalia_l10/l20 t33, t42, t44 and l10_t46. OPEN: rosalia_l10_t62 rt 461 (game -2 as the
  charge flies at MOAB 558: the HP lines drop Purple 938 from charge 912's hit list at 459-460, when it's 10.4 /
  11.9 away, and list it again at 461; clearing every untouched bloon (tried, P-KCREHIT) breaks l20_t20 / l20_t46,
  so it's flight-only or something else), l10_t93 rt 638, l20_t60 rt 1249 (one pierce each), l20_t46 rt 3482,
  l10_t60 rt 1738 (Scatter Missile 0.015 off), l20_t93 rt 1249 (missile).
- DanD in types_t* (2026-12-15): the links do apply (the earlier "577" casts were a misread: SimRecorder
  writes AB lines before their frame's F line, so an AB under "F n" went off after frame n + 1). Fixed:
  P-MORPHLINKPRE, P-LEAKCDRLAST, P-DARKSHIFTFINISH, P-DARKSHIFTHIDE, P-PRELEAKUSED (heroes.md DanD). The
  Mac's game.json was patched with tools/rec/patch_darkshift_finish.py (darkshift finish / hide).
  dand_l10_t17 first diff rt 610 -> 1190. OPEN: Warcry (WarcryModel, 58.2 Warcry.Activate @0x181256e80,
  Process @0x181258240, ProcessAttack @0x181257c90, GetTarget @0x181257120, End @0x181257000; decompiles in
  research/dumps/decomp/Warcry) is not exported or modelled: the clone's Warcry does nothing. The game's
  (cast after rt 1189) hides the tower (pausedAttacks) and sends a WarcryProjectile (pierce 18, damage 30,
  TravelStrait 500 for 0.138 s, radius 10) every attackIntervalFrames 12 for up to maxDurationFrames 720
  (projectileTravelDistance 69, targetRange 9999999); the first one appears at rt 1190 at (-8.23, 32.97),
  the tower at (0, 0). BlockAbilityDuringAbility: LeapingSmash and Warcry block each other while active.
  Same swap took rosalia_l10_t22 state frames 861 -> 86: refresh that folder's game.json and re-baseline.

### UPDATE58 hr_*_team (hero + Super 5-0-0 / Bomb 4-2-0 / Village 3-2-0 on Tutorial, 2026-12-15)

57 of 80 differ. Leads, most shared first:
- OPEN frame-1 supports on a levelled hero (biggest: Silas / DanD / Etienne / Obyn teams first differ at rt 1). The hero is
  placed first, then levelled by `# herolevel` (Hero.UpgradeToLevel @0x180d2eec0 -> TowerManager.UpgradeTower) before
  frame 1; in the game its rt-1 shots already carry the True Sun God's TrueTemple* supports (Silas 18, data 15; DanD
  10000002), while the clone's first-frame rule (supports_at_ex `first`: only towers before it) gives it none. An
  experiment letting a pre-levelled hero take every tower's supports on frame 1 made hr_obyngreenfoot_l10/l15/l20_team
  match and cleared Silas' / DanD's rt-1 state diffs, nothing else in the team list newly differing. Not committed:
  the mechanism isn't read. Zoned<__Canon>.Init (58.1 @0x1829b6fc0) only queues existing towers for the zone's next
  Process, so something in the upgrade (Tower.UpdatedModel -> Simulation.TowerRangeTransformed @0x180bfc370 /
  TowerTransformed @0x180bfc3c0 events; their subscribers not found) must enter the hero into zones at once, or move
  its attacks after the support's Process. Next: find who subscribes to TowerTransformed / the zone's two
  OnDiscordAuthException-typed (Action) delegates in Init.
- OPEN hr_strikerjones_l10/15/20_team rt 283: a Bomb 4-2-0 shot pierce 11.25 vs 9 (x1.25) right after Artillery Command
  (L10 ability). game.json's ability holds only cooldown / fx: the extraction drops its pierce / rate mutator. Needs
  the ability model's behaviours exported (setup session's extractor) before a sim rule.
  2026-12-15 finding: NOT a missing exported field. The ability model is ArtilleryCommandModel (AbilityModel_ArtillerySupport),
  whose only fields are givesBuff, buffFrames and otherTowerEffectModel (Assembly-CSharp.txt:128372); there is no pierce/rate
  mutator in the model. The 1.25 pierce comes from the runtime behaviour Simulation.Towers.Behaviors.Abilities.Behaviors.
  ArtilleryCommand (txt:46760), which is not decompiled in research/dumps and not implemented in the clone (no
  `ArtillerySupport` / cooldown-reset / buff handling in game.rs or build_game_data.py). Needs: decompile ArtilleryCommand.Activate
  (+ the buff it gives Bomb Shooters / Mortars for buffFrames), export givesBuff/buffFrames, then implement the whole ability.
- OPEN hr_rosalia_l5..l20_team: a projectile on y -22.9 pierce 13 vs 10 / 33 vs 30 (+3 TrueTemplePierce on a path
  P-PIERCEDESC doesn't cover yet); hr_psi_l15/l20_team rt 331: pierce 1 vs 9 at the Bomb.
### MORE_COMBO (pending/more_combo0-7, 2-5 towers + hero, checked placement, 2026-12-16)
- ~1340 differ on main 0.865. Failure grows with round (61-79 about half). Fixed: P-PASTENDWIN (rounds past endRound
  end the game: every Medium combo past 60 and Hard Standard / Reverse / ABR past 80 that ends a round froze the frame
  count) and P-STARTWID (Geared start spots), see sim-fixes-done.md.
- First diffs of the 133 two-tower DIFFs: rt 2 cash in Druid combos (cmb1204 / 2874 / 3797: game +240, clone +360 /
  +480 at rt 2), rt 7 Alchemist projectile positions (cmb1613 / 1700 / 1843 / 2779), Reverse rt 1 bloon spots
  (cmb0346 / 1669 / 2098), Village pierce at rt 2092 (cmb0720 / 1985 / 3422), regrow children at rt 715,
  cmb0091_boomerang_ace_gwen rt 373 (one extra clone projectile), cmb0112 (Reverse, BFB health at rt 1001).
  Druid rt 2 fixed (P-AUTOONCE).
- Village x-5-x (Homeland Defense) in CHIMPS combos, rt 2092 (cmb0720 / 1985 / 3422): the clone keeps the other
  fixed by P-CTAEND (sim-fixes-done.md). Ruled out (45 min each, no fix): cmb1669_ace_alch Reverse rt 1 (clone's Red 3
  frames ahead, round 2, tower 0 refused), cmb0091_boomerang_ace_gwen rt 373 (boomerang 1388 expires in the game, not
  the clone), Alchemist rt 7 (ArriveAtTarget alt_speed 250 first-frame fraction, game 0.861 vs clone 0.752).
- Alchemist rt 7 (cmb1613 / 1700 / 1843 / 2779, the alch with a second tower): the first potion's first move is
  shorter in the clone (cmb2779 projectile 133 from (-16.36, -100.36): game 5.76, clone 5.03), equal again at rt 8.
- Clusters at 8f521b9a (first divergence of the 1,253 DIFFs, `~/cmbfirst` on the Mac): 37 Reverse at rt <= 2 (bloon spawn
  spots), ~60 more at rt <= 10 (projectiles, mostly CHIMPS), the rest spread from rt 60 on.
- Reverse rt 1 (2026-12-16): (a) FIXED by P-REVSPLITTER (sim-fixes-done.md, +23 of the 426 Reverse recordings). P-REVSPAWNPOINT (sim-fixes-done.md) fixes the spawn distance on maps with a LeakPoint
  (Midnight Mansion, Dark Dungeons, Dark Castle). (a) was the reversed spawn PATH order (Balance's first Green on
  reversed PathLHEnd, Dark Dungeons PathRight): the reverse splitter is now exported and used (commit 5a0e1ed1).
  Still open: (b) Midnight Mansion reversed speeds (cmb0353 / 1201 / 3887,
  rt 12): from rt 11 the game's Zebra keeps a constant 1.1199 a frame past reversed point 4 (speed 5 -> 1), and
  the clone slows to 0.9375. Not explained by the point speeds; ruled out a shifted speed table.
- Other clusters (2026-12-16, first projectile owner at the first position difference, `~/cmbpid` on the Mac):
  Bloonscrapper ~40 (a held bloon's suction step 0.01-0.5 off, e.g. cmb0809 rt 9 (0-0-3): game step (1.5415, 1.3338),
  clone (1.5267, 1.3264) from (-154.38, -22.9); the known suction-precision lead in towers/bloonscrapper.md; 2026-12-17
  P-HOVERTURN (hover moves in its tower's turn) / P-SCRAPTURN (throw keeps turning to an unmoved held bloon) fixed
  cmb0052 and moved cmb0809 9->62, cmb3369 9->270, scrapper_500_t62 13->210. Left: cmb0809 rt 61 the game shreds Red
  526 one frame before the clone (arrival Move 32, shredRateFrames 30; Bloonscrapper.Process after the collisions;
  Trident-degrade boost ruled out); cmb3374 rt 2 the 0-0-3's shredHit projectile 103 shows the hover's previous-frame
  spot (-112.321434, 82.16258) in the clone; 1-ulp turns (scrapper_500_t42 rt 19, cmb3019 46, cmb2072 31, cmb0419
  385; TAN60 and ucrt sinf/cosf ruled out); cmb0160 rt 43 projectile positions;
  2026-12-17 x-5-0-1 lead: _scrapper_582/scrapper_501 (and scrapper_5xx in gaps_boss, rt 88-93) differ only in
  positions from rt 88: the game turns the tower once more (-66.74579 -> -66.65286) in the frame its
  MoabCloseAttack lets the held MOAB 446 go (AT 393 1 -1), the clone keeps -66.74579, so the suction centre
  (offset turned by the rotation) and the MOAB's pull drift 8e-4. The held-MOAB turns rt 79-87 don't come
  from the P-ROTALWAYS block (a fallback to rot_held there turned to -70.35, reverted); find the clone path
  that turns it while held and let it run on the release frame), Spike
  Factory x-5-0 ~18 at rt 1024 (the second Spike Storm volley: cmb0347, game 4 identical pairs, clone 4 at the game's
  spots + 4 at the spots the game uses at 1026), Geared rt 4 ~8 (P-STARTWROTAFTER fixed cmb0602 / 1954; cmb1205 / 1576 / 3073 / 0365 still 0.0005-0.4
  off at rt 4: the turn after rt 1 is 1.11771 in the clone and 1.11128 in the game (-89.582275 -> -88.47099), so some
  turn state from before rt 1 (smoothing / the gear's share) is missing. Was cmb0602 / 1205 / 1576 / 1954 / 2898 / 3073 /
  0365, mostly position-only: a tower on a gear turns to its target a frame early; cmb0602 game 133.59668 ->
  133.142 -> 133.13318, clone 133.14388 -> 133.1332; cmb1205's Dartling -89.58 -> -84.86 over rt 1-4, the clone's
  -84.41 at rt 4), Sniper x-3-x bounce ~6 (FIXED by P-BOUNCEKEEPOFF; was cmb3115 rt 192: the game's bullet moves 5.28 toward its next target,
  the clone's jumps onto it), and Desperado / Alchemist / Wizard x-5-0 pairs.
  Spike Storm recast (45 min, unresolved; also types_t46/spike_050_t46): ability_auto recasts it after frame 1022
  while the last storm has 1 frame left (P-RECASTSAME replaces it). The game makes one missed-frame double per
  storm weapon in frame 1023 (8 spikes, angles 122.5 / -120.0 / 126.9 / 135.3), then the next double at 1026.
  The clone makes those 8 plus one more single per weapon at 1023 (angles 170.5 / -155.8 / 150.3 / 124.7, near the
  game's 1026 ones), so its 1026 volley is short. Suspects: the between-frames activation pass
  (use_ability_after_event, towers_phase(Some(t))) and frame 1023's pass both fire the recast weapon (last = NEVER
  plus the kept missedRate). Ruled out RRBTD6_NO_RECASTSAME / NO_ONCEREMOVED / NO_ACTIVATEFRAME (no change).
  Desperado 0-0-3 (4: cmb1589 rt 572, 1690 rt 871, 2429 rt 757, 2439 rt 1887; first look only): a three-shot fan made
  away from the tower (cmb2439: P 2876/2884/2892 created at (-34.66, -88.20) etc., speed 8.43). The clone's fan has
  the same shape, moved by one offset ((-4.55, +3.85) in cmb2439), so its creation point (a bloon's position?) is off.

### GAPS_BOSS Blastapopoulos (2026-12-17)

- First diffs of the 60 differing blastapopoulos_* are scattered (rt 61-3417; most a cash / skull-health step), no big cluster.
  P-BLASTSLOWLIFE (sim-fixes-done.md) fixed sky_500. OPEN mortar_005 (3 position frames): the game's Wall of Fire
  shots 482 / 555 (clearHits / refreshPierce 0.1 s) touch Blastapopoulos1 every frame from 178 and are destroyed
  (Purple immune, DestroysProjectilesIfImmune) only at 184, their first hit-list clear after the entrance; the clone
  destroys them at 182, its first frame with the boss valid. Ruled out: IsCollisionValid @0x180fb2dc0 rejects an
  invulnerable bloon before CollideBloon adds it to collidedWith (so the entrance touches can't fill the list), and
  boss damage lands from rt 181 in 13 other recordings. Not yet read: why 182 / 183 are invalid in the game.
  Overheat (PerformHeatActions: 4 s stun, OverheatMutator burnup AgeModel 0.2 s on TravelStrait / FollowPath /
  TravelCurvy shots, ability cooldowns) is still unported; no first diff traced to it yet.
### UPDATE58 (2026-12-18)
- update58 926/1179 after P-SLOWMUTATETAGS. Remaining DIFFs by name: lg_* 64, rt_* 43, hr_*_team ~50 (see "UPDATE58
  hr_*_team" above), bucc 10, druid 8, ice 6, engineer 4, ninja / dartling 3, mode_hard_magiconly_wizard 2, desperado /
  boomerang / alchemist 2 (alchemist_015/025: 4 position frames only), mp_sanctuary_sub (rt 741: one extra clone
  projectile, throw #2 game 747 vs clone 738). lg_42 / rt_0011 / rt_0024 give no result (also before).
- lg / rt grouping (2026-12-18, at 44e01398, 110 DIFFs; owner of the first clone-only projectile at the first position
  difference, from a temporary DBGFIRSTPID print, removed): no projectile (bloon / state / cash first, mostly rt > 100)
  36; MonkeyAce 13; Alchemist 10; Dartling 7; Wizard 7; Ice / Super 4 each; Engineer / Bloonscrapper / Sub 3; the
  rest 1-2. By frame: rt 1-2 9, rt 7 7 (Alchemist x6 + Bloonscrapper rt_0021), rt 17 3 (Alchemist), the rest spread.
  - PARTLY DONE 2026-12-18 (P-AIRATTACH / P-PMONTHEMOVE, sim-fixes-done.md): rt_0026 now first differs at rt 4
    (another tower), rt_0030 at rt 2; lg_29 (Heli-102 at (8, 86) on Sanctuary: plane 8.0 vs game 7.982911), rt_0017
    and rt_0044 still at rt 1: a non-PathMovement air unit (HeliMovement) on a moved area; extend air_follow_unattached
    (map_logic.rs) once its Attatched timing is checked.
  - Ace rt 1 (lg_29, rt_0017, rt_0026, rt_0030, rt_0044; Ace with a 0-0-x weapon placed before the round): its 8
    radial MainProjectiles start from a different spot. rt_0026: tower at (19.97561, -106), plane (19.976686, 106); the
    game's darts start at (19.97561, 88.0356) (tower x), the clone's at (20.0, 88.0356). rt_0044: y 89.28 game vs
    121.88 clone; lg_29: (92.32, 68.18) vs (92, 68.04). Looks like the clone emits from an older / unsnapped spot (the
    placement input?) rather than the tower's final position; not traced (find the 0-0-x radial weapon's origin).
  - Alchemist rt 7 / 17 (lg_17, 22, 57, 64, 75, rt_0000, rt_0018, rt_0035, rt_0053; lg_37 rt 6015): the first
    potion's first move, the MORE_COMBO "Alchemist rt 7" lead above (ruled out once after 45 min).
- "No projectile" 36 regrouped (2026-12-18, at 5adb29a12, update58 926/1179; first state / bloon diff <= first position
  diff, from `compare.sh --one` per recording on the Mac). Groups by the first state line:
  - A. DONE 2026-12-18 (P-FALLTERRAIN, sim-fixes-done.md): not the Age; FallToGround's groundHeight is
    Map.GetTerrainHeight under the start + offset + 2 (58.2 @0x180fe2d00), the clone had 0. Was: Ace Exploding Pineapple bursts early in the game (4): lg_91 rt 265, lg_93 362, rt_0015 399, rt_0016 537 ("pierce
    game 40/52/32/40 clone [1.0]", then a clone-only proj). The game's pierce-1 pineapple (PineappleWeapon, lifespan 2.0,
    on_exhaust Explosion) is replaced by its Explosion while its last P field (falls 250 -> 0 by 2.0667 a frame) is still
    53.67 (lg_91) / 26.80 (rt_0015), i.e. 26 / 12 frames before its 2 s lifespan; no bloon near (rt_0015). XS stack
    (58.1 map, methods-58.1.jsonl): Projectile.Expire @0x180fb50c0 -> Projectile.Exhausted @0x180fb4ea0, called through a
    delegate from RootObject.ProcessRootObject @0x181285f30 <- Simulation.Simulate (rt_0015 also TimeManager.Update
    @0x180d231b0 below it). So a lifespan expiry, not a hit: something shortens the pineapple's lifespan / age (read
    Projectile.Process's lifespan check and who writes Projectile lifespan/age; the 4 have Ace x-2+-x / x-3-x / x-5-x).
  - B. Absolute Zero pulse spends pierce on its first frame (4): rt_0004 rt 118 (MOAB health 183/182), lg_25 139, lg_87 428,
    lg_99 196: Ice x-5-x GlobalProjectile at the tower (y - 4.04) "game 999 clone [300, 996]" (the game's base 300 and pulse
    999 both exist; the clone's pulse hits 1-16 bloons, the game's 0-1). The 58-leads.md 6d family (pulse collision
    varies), not settled by the 58.2 ice set.
    2026-12-18 (45 min, not settled): rt_0004 (Ice 0-5-2 at (-8, 14)). The game's blast (2318, 300) and pulse (2330, 999)
    both appear at rt 117, neither spends pierce at 118, both spend 1 at 119; Moab 1751 (-14.6, 124.7) stays 183, Moabs 913
    (y 77.8) / 1203 (y -109) take no pulse hit. The clone's pulse at 118 passes its filters for exactly those three Moabs
    (DBGPULSE trace: no other bloon passes) and hits all three. The real 0-5-2 GlobalProjectile (decoded objects): radius
    9999999, canCollideWithBloons, filters FilterInvisible (inactive) + FilterOveridingMutatedTarget only (no FilterFrozen /
    damage-type filter at x-x-2), FreezeModel canFreezeMoabs false (collisionPass 1), DamageModel 1, immune Lead|White.
    FilterOveridingMutatedTarget.FilterBloon (58.2 @0x180f31300) is the clone's overriding_mutated exactly. So nothing in
    the model keeps it off Moabs: the next read is CollisionChecker's pass handling (collisionPass 0 / 1: does a projectile
    whose pass-1 behaviour (the freeze) can't apply to a Moab still count the pass-0 collision?) and why the game's pulse
    hits nothing at all at 118.
  - C. "pierce game 1 clone [2.0 x5]", no position diff (2): lg_58 rt 5590, rt_0039 782 (both Skywarden + Sniper).
  - D. one bloon's layer / child differs, cash +-1..7 (about 12): lg_01, lg_14, lg_15, lg_27, lg_35, lg_71, rt_0031,
    lg_02, lg_46, lg_68, lg_70 (Ceramic, cash -95), rt_0040 / rt_0048 / rt_0054 (a bloon only in one side).
  - E. bloon progress / position small offsets first (about 10): lg_06, lg_19, lg_23, lg_39 (rt 36), lg_47, lg_53, lg_87,
    lg_98, rt_0059, lg_26 / lg_41 (pierce 12 vs [1, 16, 6] / 2 vs 3), lg_73 (rt 7419), rt_0017 (Ace rt 1, above).
