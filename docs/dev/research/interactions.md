# Interaction catalogue: what one tower / hero / power does to OTHER towers or to prices

Owner request 2026-12-08: targeted recordings for "weird abilities in different scenarios, discount villages,
Rosalia giving discount, Striker Jones letting nearby towers pop lead / black, all the edge-case stuff that
needs intentional setup". Generic one-per-tower extras (`x_buff_*`, `x_stack_*`, `x_hero_*`) are in
`tools/rec/gen_extra_scenarios.py`; these are targeted.

**Source of truth is `tools/rec/gen_interaction_scenarios.py`** (`--md` prints the table below, `--write`
writes `tools/mod/scenarios/x_int_*.json` and `tools/update/interaction_scenarios.txt`). Derived mechanically
from `local_extracted/game/game.json` (58.1): per tower tier `supports[]` (kind, mult, add, global, radius, stacks,
bases, sets, tier_cap), `discount_zones[]`, `abilities[].supports / boosts / overclock / biohack / range_up`,
`attacks[].brew`, `temple`, `free_tower`, `mopolis`; hero levels are tier keys level x 100; powers
`power_towers`. Hero effects that are not in the game.json subset (Gwendolin Heat It Up, Ezili Sacrificial
Totem, Corvus spells, Sub 5-x-x Energizer, Quincy / Psi / Sauda / Churchill self buffs) are listed with their
buff icon only: the rule is in `game_model/sim_model.bytes`, not extracted here (scenario still records the
behaviour; the rule is NOT confirmed by this catalogue).

Conventions: Tutorial (water: Logs pond), Hard, Standard (CHIMPS/Clicks forbids income / selling), 10M cash,
seed from the name, receivers "in" / "edge_in" (R-7..R-3) / "edge_out" (R+4..R+9) / "out" (>= R+16) of the
source's range from game.json, source sold partway where the buff removal matters (`sell_frame`), discount
cases buy and upgrade towers after the source is placed (`place_frame` + `upgrades`) and again after it is sold.
Each tier's own check (cash log, damage lines) is what a recording must show; see the last column.

Not covered / needs recorder features: see the end of this file.

## Entries

| id | category | source | effect | data field | recording must show | scenarios |
|---|---|---|---|---|---|---|
| v_range | village | Village 0-0-0 | range x1.10 (range_life) to towers in range | `supports Range:Support mult 0.1` | Dart at 33.5-35 from the path shoots only when buffed (in) vs never (out/edge_out); sold source: stops | x_int_v_range |
| v_radius | village | Village 1-0-0..5-0-0 (Bigger Radius) | aura radius 40 -> 48 (tier 2) -> ... from tower range | `tiers[1xx].range` | edge_in / edge_out darts differ exactly by the tier's radius; compare with v_range | x_int_v_radius, x_int_v_radius5 |
| v_camo | village | Village 0-2-0 (Radar Scanner) | towers in range detect camo | `supports Village:Visibility kind camo` | Dart-000 in range pops camo on r24-27, out of range lets them pass | x_int_v_camo |
| v_mib | village | Village 0-3-0 (MIB) | damage-type immunity / DDT modifier for towers in range | `supports Village:DamageType (immune), Village:DdtDamageModifier (unfilter)` | Dart and Bomb in range vs out on r28 (lead) and a camo lead round later; per-bloon damage lines | x_int_v_mib |
| v_drums | village | Village 2-0-0 (Jungle Drums) | attack rate x0.85 (faster) in range | `supports Village:Rate` | shot spacing of in-range darts 15% shorter; edge_in/edge_out boundary; sell: back to base | x_int_v_drums |
| v_primary | village | Village 3-0-0 (Primary Training) | +1 pierce, +25% projectile speed, +10% range, Primary set only | `supports Village:PrimaryTraining:* sets [1]` | Dart + Boomerang (primary) buffed, Bomb + Ninja (not primary) in the same range stay base | x_int_v_primary |
| v_mentor | village | Village 4-0-0 (Primary Mentoring) | tier-1 upgrades of Primary towers free (discount mult 1.0 cap 1), ability cooldown x1.15, +5 range | `supports Village:PrimaryMentoring (discount), PrimaryMentoringAbilityCooldown` | cash drop on the first upgrade of an in-range primary tower is 0; Dart-040 in range has a longer ability cooldown | x_int_v_mentor, x_int_v_mentor_cd |
| v_expert | village | Village 5-0-0 (Primary Expertise) | tier-1 and 2 upgrades of Primary towers free (cap 2) | `supports Village:PrimaryExpertise (discount) cap 2` | first two upgrades of in-range primary towers cost 0, the third full price | x_int_v_expert |
| v_cta | village | Village 0-4-0 (Call to Arms) | ability: global x1.5 attack rate 15 s | `abilities[].supports HomelandDefense cta global` | every tower (also out of range) speeds up for 15 s; cooldown 45 s | x_int_v_cta |
| v_homeland | village | Village 0-5-0 (Homeland Defense) | ability: global x2 attack rate 20 s | `abilities[].supports HomelandDefense (mult 2)` | all towers speed up x2 for 20 s | x_int_v_homeland |
| v_disc001 | village | Village 0-0-1 (Monkey Business) | 10% discount (DiscountZoneMajor, stack 1, tier cap 3) | `discount_zones / supports kind cash, income; free_tower` | cash drop of towers and upgrades bought in vs out of range (edge pair), then source sold: full price again | x_int_v_disc001 |
| v_disc002 | village | Village 0-0-2 (Monkey Commerce) | adds DiscountZoneMinor 5% (stack 3) | `discount_zones / supports kind cash, income; free_tower` | cash drop of towers and upgrades bought in vs out of range (edge pair), then source sold: full price again | x_int_v_disc002 |
| v_disc003 | village | Village 0-0-3 (Monkey Town) | same discount zones + cash support (mult 0.5) | `discount_zones / supports kind cash, income; free_tower` | cash drop of towers and upgrades bought in vs out of range (edge pair), then source sold: full price again | x_int_v_disc003 |
| v_disc004 | village | Village 0-0-4 (Monkey City) | same discount zones + income x1.2 (farms) + a free Dart Monkey per round | `discount_zones / supports kind cash, income; free_tower` | cash drop of towers and upgrades bought in vs out of range (edge pair), then source sold: full price again | x_int_v_disc004 |
| v_city | village | Village 0-0-4 (Monkey City) | farm income x1.2 in range; free Dart (free_tower rounds 1) | `supports MonkeyCityIncomeSupportModel; free_tower {tower DartMonkey, rounds 1}` | farms in range earn 1.2x per round; the free Dart appears after the round change | x_int_v_city |
| v_metro | village | Village 0-0-5 (Monkey Metropolis) | farms in range: crates (mopolis: base 1000, value 2000, 10 crates of 200) | `tiers[005].mopolis` | farm cash with / without source; crate pickups | x_int_v_metro |
| v_stack | village | 2-3 Villages | stacks: same support ids do not stack (range / rate), different ids do; discounts: Major 1 + Minor up to 3 | `supports stacks 1; discount_zones stack_limit 1 / 3` | dart under 1 / 2 / 3 villages 2-0-0 shoots at the same rate as under 1; purchases under Major + 3 Minor | x_int_v_stack_drums, x_int_v_stack_disc |
| a_200 | alchemist | Alchemist 2-0-0 (Acidic Mixture Dip) | acid: +1 dmg vs Ceramic/Moab, Lead/Fortified (30 shots, max 10 towers) | `attacks[].brew` | darts in range hit harder / faster, out of range unchanged; buff expires after shots / seconds (non-perma); excluded towers (farm, village ...) not buffed | x_int_a_200 |
| a_220 | alchemist | Alchemist 2-2-0 (Acidic Mixture Dip (wider)) | same, max 12 towers | `attacks[].brew` | darts in range hit harder / faster, out of range unchanged; buff expires after shots / seconds (non-perma); excluded towers (farm, village ...) not buffed | x_int_a_220 |
| a_300 | alchemist | Alchemist 3-0-0 (Berserker Brew) | +1 dmg, +2 pierce, rate/range 10%, 5 s, 25 shots | `attacks[].brew` | darts in range hit harder / faster, out of range unchanged; buff expires after shots / seconds (non-perma); excluded towers (farm, village ...) not buffed | x_int_a_300 |
| a_400 | alchemist | Alchemist 4-0-0 (Stronger Stimulant) | replaces Berserker: pierce +3, 15%, 12 s, 40 shots | `attacks[].brew` | darts in range hit harder / faster, out of range unchanged; buff expires after shots / seconds (non-perma); excluded towers (farm, village ...) not buffed | x_int_a_400 |
| a_500 | alchemist | Alchemist 5-0-0 (Permanent Brew) | perma acid + perma berserker for towers in range | `attacks[].brew` | darts in range hit harder / faster, out of range unchanged; buff expires after shots / seconds (non-perma); excluded towers (farm, village ...) not buffed | x_int_a_500 |
| a_stack | alchemist | 2 Alchemists (3-0-0 + 4-0-0) | BerserkerBrewBetter replaces BeserkerBrew (replaces[]); acid and berserk stack with each other | `brew.replaces` | dart between a 3-0-0 and 4-0-0 alchemist: berserk values of the better one only | x_int_a_stack |
| a_tonic | alchemist | Alchemist 0-4-0 / 0-5-0 (Transforming Tonic) | ability: +27 range for 1200 frames (self) | `abilities[].range_up` | range of the alchemist itself only; nothing on neighbours (control) | x_int_a_tonic |
| s_shinobi | tower | Ninja 0-3-0 (Shinobi Tactics) | other ninjas: rate x0.92 and pierce per Shinobi (stacks cap 20, bases NinjaMonkey) | `supports ShinobiTactics (kind rate, pierce_pct) stacks 20` | ninja-000 in range with 1 / 3 shinobis; out of range unchanged | x_int_s_shinobi, x_int_s_shinobi3 |
| s_elite | tower | Sniper 0-0-5 (Elite Defender) | all snipers (global): attack rate x0.75 | `supports EliteDefenderRate global bases SniperMonkey` | a Sniper-000 anywhere on the map speeds up once the source exists | x_int_s_elite |
| s_absolute | tower | Ice 0-0-5 (Absolute Zero) | ability: all Ice Monkeys (global) rate x0.667 for 10 s | `abilities[].supports AbsoluteZeroRateBuff` | Ice-000 out of range speeds up while the ability runs | x_int_s_absolute |
| s_sabotage | tower | Ninja 0-0-5 (Grand Saboteur) | ability: all ninjas range +10, +2 vs Moab-class for 30 s | `abilities[].supports RangeSupport, DamageSupport` | ninjas anywhere gain range and MOAB damage while it lasts (round 40: MOAB) | x_int_s_sabotage |
| s_overclock | tower | Engineer 0-4-0 / 0-5-0 (Overclock / Ultraboost) | ability: towers in range rate x0.6 for 3600 frames, tier-scaled (tier 4 x0.75, tier 5 x0.5) | `abilities[].overclock` | dart-000, dart-400, dart-500 in range; one out | x_int_s_overclock, x_int_s_ultraboost |
| s_skywarden | tower | Skywarden 1-0-0 (Range Support) | +3 range to Skywardens in range (stacks 3) | `supports SkyWarden:RangeSupport add 3 stacks 3` | Skywarden-000 range with 1 / 3 sources | x_int_s_skywarden |
| s_mermonkey | tower | Mermonkey 0-0-2 (Natures Clarity range) | global range x1.075 per Mermonkey (stacks 10) | `supports BuffMermonkeyRange global stacks 10 min_tiers [0,0,2]` | mermonkey range with 1 / 3 / 6 sources (pond of Logs) | x_int_s_mermonkey |
| s_subcmd | tower | Sub 0-0-5 (Sub Commander) | nearby subs: pierce +4, damage x2 (bases MonkeySub) | `supports SubCommanderSupportModel` | Sub-000 in the pond with and without the commander | x_int_s_subcmd |
| s_farm_central | economy | Farm 5-0-0 (Banana Central) | all farms income x1.25 (global) | `supports BananaCentralBuff global bases BananaFarm` | farms anywhere earn more per round once the source exists | x_int_s_central |
| s_farm_market | economy | Farm 0-0-4 (Central Market) | Buccaneer income x1.1 per market (stacks 10) | `supports CentralMarketBuff bases MonkeyBuccaneer` | Buccaneer 0-0-3 merchant income with 0 / 1 / 3 markets | x_int_s_market |
| s_druid_bounty | economy | Druid 0-4-0 / 0-5-0 (Jungle's Bounty) | cash per banana farm / druid-paragon tree in range (base 120, per_tier ..) | `abilities[].bounty` | cash events from farms in range vs out | x_int_s_bounty, x_int_s_bounty5 |
| s_temple | tower | Super Monkey 4-x-x (Sun Temple) | upgrade sacrifices towers in range (sets 1/2/4/8 by cost groups 10001..50001) | `tiers[400].temple` | towers in range disappear after temple.delay 4 s; the temple's extra attacks match the sacrificed set / cost; towers out of range stay | x_int_s_temple_primary, x_int_s_temple_mixed |
| h_jones_lead | hero | Striker Jones L5 / L6+ (global at 6, 10, 20) | SupportRemoveFilterOutTag: nearby (L5 radius 9999999, L6+ global) towers pop what they filter out (lead; black for explosive towers) | `supports SupportRemoveFilterOutTagModel` | Dart-000 pops lead (r28) only with Jones L5+; control L4; Bomb pops black (r20) only with L5+ | x_int_h_jones4_lead, x_int_h_jones5_lead, x_int_h_jones6_lead, x_int_h_jones20_lead, x_int_h_jones4_black, x_int_h_jones5_black |
| h_rosalia | hero | Rosalia L4 pierce, L6+ discount | TinkerTarget: +1 pierce (Tack, Sub, Ace); 10% discount for Tack, Sub, Ace, Heli, Spike, Bloonscrapper | `supports TinkerTargetPierce, discount_zones TinkerTargetDiscount` | cash drop for listed towers bought in vs out of range; Dart control full price | x_int_h_rosalia6, x_int_h_rosalia5, x_int_h_rosalia_pierce |
| h_silas | hero | Silas L8 range, L13 discount | Ice Monkeys range +5 (global), Skywardens x1.1; L13 15% discount on Ice Monkeys (global) | `supports IceHero:IceMonkeyRange, SilasColdchainRangeBuff; discount SilasDiscountZone` | ice monkey range far from Silas; cash drop of ice monkeys anywhere | x_int_h_silas8, x_int_h_silas13, x_int_h_silas12 |
| h_obyn | hero | Obyn L2 / L5 / L8 / L11 | Druids+Skywardens: pierce +1 (L2), income x1.5 (L5), camo (L8); L11: pierce +2, range +5 for Magic | `supports Obyn:NaturesWrath:*, MonkeyCityIncomeSupportModel, ObynUAV` | Druid-000 in range vs out per level; Wizard control for L11 | x_int_h_obyn2, x_int_h_obyn8, x_int_h_obyn11, x_int_h_obyn5 |
| h_brickell | hero | Admiral Brickell L4 pierce, L3+ Naval Tactics | L4 pierce +1; ability Naval Tactics rate x0.66 (L3), pierce/damage/camo (L5/L14), range 2000 at L19 | `supports AdmiralBrickellPierce; abilities[].supports NavalTactics*` | land and water towers in range during the ability | x_int_h_brickell4, x_int_h_brickell14, x_int_h_brickell19 |
| h_etienne | hero | Etienne L2 / L16 | range +10% (Range:Etienne), +10% again (Range:Etienne2) for towers in range | `supports Range:Etienne, Range:Etienne2` | dart at edge of range gains / loses reach | x_int_h_etienne2, x_int_h_etienne16 |
| h_pat | hero | Pat Fusty L3 / L14 (Rallying Roar) | ability: damage +1 / +2 / +3 for 8-10 s to towers in range | `abilities[].supports PatFusty:RallyingRoar` | bomb / dart in range deal more per hit while it runs; cooldown 45 s | x_int_h_pat3, x_int_h_pat14 |
| h_dan | hero | DanD Monke L10 (Battlecry) | ability: rate x1.2 and tag damage 10 s for towers in range | `abilities[].supports battlecry:damage, battlecry:rate` | darts in range speed up during it | x_int_h_dan10 |
| h_benjamin | hero | Benjamin L3+ (Biohack) | ability: towers in range (except farms, villages, totems ...) get a damage/bloon-eating buff (count 4-6, 6-9 s) | `abilities[].biohack` | dart in range during the ability; village / farm in range unaffected (filter list) | x_int_h_benjamin3 |
| h_adora | hero | Adora L7 (Blood Sacrifice) / L3 (Long Arm of Light) | sacrifices towers in range to power Adora; Long Arm boosts herself | `abilities[].boosts, buff Blood Sacrifice` | fodder darts in range removed when the ability fires, ones out of range stay | x_int_h_adora7 |
| h_ezili | hero | Ezili L7 (Sacrificial Totem) | creates a totem: buff for nearby towers (BuffIconSacrificialTotem) | `buff_order SacrificialTotem (rules not in game.json)` | darts near the totem vs far | x_int_h_ezili7 |
| h_gwen | hero | Gwendolin (Heat It Up) | BuffIconGwendolinHeatItUpBuff: rate buff for towers in range while fire-vulnerable bloons burn (rules not in game.json) | `buff_order only` | fire-based towers / darts in range | x_int_h_gwen10 |
| h_geraldo | hero | Geraldo items (potion / stone / fertilizer ...) | shop items buff towers in a radius (potion: camo, stone: sharpening, fertilizer: farms) | `geraldo[].kind potion/stone/fertilizer` | (existing geraldo_item_* cover one tower per item) in vs out of the item's radius | x_int_h_geraldo_potion, x_int_h_geraldo_stone, x_int_h_geraldo_fert |
| p_power | power | Powers: Monkey Boost, Dart Time, Energising Totem, Thrive, Super Monkey Storm | tower buffs in a radius for a time; Energising Totem resets ability cooldowns in range | `power_towers / power_projectiles` | dart, ice-050 in and out of the power's radius at the power frame | x_int_p_boost, x_int_p_darttime, x_int_p_thrive, x_int_p_energise |
| k_mk_village | knowledge | Monkey Knowledge (DiscountZone, village / alchemist / farm nodes) | knowledge nodes that change what a source gives (26 DiscountZone nodes etc.) | `game_mk.json (decoded_mk); see modes-and-knowledge.md` | village discount scenario with the owner's knowledge on; per-node subsets via tools/rec/mk_subset.py (not generated here) | x_int_k_village |

## Existing recordings that already cover part of this
`geraldo_item_*` (15 items, one tower), `power_*` (14 powers, one tower), `hr_*_team` (hero with three towers),
`ace_paragon_totem*` (paragon power totem), `x_buff_*` (village 3-2-0 + alchemist 4-2-0 beside one top tower).

## Not expressible with the recorder's current fields
(2026-12-08: the recorder on branch claude/recorder-features-592163 adds per-tower ability frames, round-timed
purchases, spec-index sells and mk_nodes; see recording-rules.md "Recorder fields". The first, second, third and
fifth items below are expressible once that build is installed.)
- Per-tower ability frames (only global `ability`, `ability_only` by name, `ability_auto`): scenarios use
  `ability_auto`, so abilities fire as soon as ready, not at a chosen frame relative to a purchase.
- A tower bought at a chosen *round* (only frames); discounts are frame-timed.
- Monkey Knowledge per node: needs `mk_masks` from `tools/rec/mk_subset.py`; only one `mk: true` case here.
- Targeting a specific bloon type to spawn: rounds are the game's own, chosen by start round (lead r28,
  black r20, camo r24, purple r25, white r22, Moab r40, fortified r45+ need frames > 3600 or a later start).
- Selling a tower by index counts non-sub towers in creation order: sources are placed first, so only one sell
  per scenario is used.
- Several Mermonkeys / Subs in the Logs pond: the pond is ~34x35, 3 water towers at spacing 12 do not all fit;
  stacking tests there have two receivers.
- Sun Temple sacrifice: upgrade is by frame, the sacrificed total cost (10001 .. 50001 groups) depends on tier
  prices; cost not checked here.
- Energizer, Heat It Up, Sacrificial Totem, Corvus spell effects on other towers: rules not in game.json.
- Whether an aura applies at edge distance +/- 3 depends on the footprint radius in the sim: edge receivers
  record it, but the expected side is not asserted.
