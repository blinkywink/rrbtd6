# RustTD6 mod API 1

[Website guide](https://rusttd6.com/docs/) · [Schema](mod.schema.json) · [SDK](https://github.com/blinkywink/rrbtd6/blob/main/tools/modsdk.py) · [Check a hand-written mod.json](https://github.com/blinkywink/rrbtd6/blob/main/tools/mod_check.py)

Mods are authored in files, not an in-game editor. Author scripts run only on an explicit build
command. The native client loads generated data and optional embedded Rhai event scripts, never Python or injected DLLs.

## Quick start

Copy [the example](quickstart.py) to `mods/quickstart/mod.py`, then run:

```text
python tools/modsdk.py build mods/quickstart/mod.py
```

Enable Advanced > UI > Show Mods Button, open Mods, Reload Mods, then flip the switch beside a mod. Select its row to inspect properties and settings without changing whether it is enabled.
Open Mods Folder opens the installation directory. Selecting a row only previews it.
Changes apply to a new/restarted game without restarting the client. Live match entities keep
the definitions they started with. Hiding the home button does not disable enabled mods.

The included Practice Start example changes Sandbox cash/lives only. That optional hook does
not define the scope of the content API: content mods can change ordinary local games too.
Official events bypass local content mods. Private iroh rooms use the host's room mod set,
not individual local enabled lists.

## Manifest

`mods/<folder>/mod.json` is strict JSON. `api_version: 1` or `2` (2 adds field names and the entity calls of "Mod API 2" below), unique lowercase `id` (1-64 ASCII
letters/digits/._-, starting alphanumeric), nonempty `name` (80 UTF-8 bytes), `version` (32
bytes), optional `description` (1024 bytes), `author` (64 bytes), `icon`, `gallery`, `accent`
(see Mod menu artwork), optional `content`, `on_new_sandbox`, `settings`.
Text metadata has no control characters. Limit: 4 MiB per `mod.json`, 100,000 content edits per mod, and under 10 MiB (10,485,760
bytes) for a mod in all: the manifest plus its `assets/` files (models, sounds, Wasm modules, status
icons) and the icon and gallery pictures it names (sources and build output aren't counted). The
game, `modsdk.py`, the online catalogue and co-op rooms all refuse a mod at or over that:
"A mod is at most 10 MiB in all: manifest plus resources".
256 installed mod folders. Duplicate IDs are invalid. Enabled IDs live in local settings
under `mods`; missing/invalid enabled IDs are reported rather than silently removed.

## Utility switches (removed)

An older manifest's `utility` object (the RustTD6 Utility mod's on/off switches) is still accepted
and ignored: every player has all Monkey Knowledge and everything priced in Monkey Money is free
(docs/DEVIATIONS.md), so there are no switches any more.

## Content operations

Operations run in written order. The local Mod Manager order comes first, with
IDs as the default. Rooms use the same deterministic ID order on each client.

For an add-on that uses content from another mod, set
`"requires": ["shared-framework"]` in its manifest or call
`mod.require_mod("shared-framework")` in the SDK. A requirement must be
enabled in the same local or room mod set and loads before the add-on.
The client reports missing requirements and cycles. Players choose which mods
to install and enable. Requirements use IDs and have no version constraints.

Use `"load_after": ["optional-mod"]` or `mod.load_after("optional-mod")` when a
compatibility patch needs to run second only if the other mod is enabled. It
does not require or enable that mod. Use `"conflicts": ["alternative-mod"]`
or `mod.conflict_with("alternative-mod")` when two mods cannot share a local
or co-op mod set. A declaration in either manifest is enough. The client reports
the pair so players can choose which one to disable.

- `tower`: `{op,id,base,patch?}` clones a tower, tiers, shop entry and shared visual
  references (a hero's copy joins the hero list, not the shop). `patch` changes existing base fields such as cost/range/icon. Use namespaced
  IDs (the SDK prefixes the mod ID). No game assets are copied or distributed.
- `upgrade_patch` with `create: true` adds the next tier (6-9) on an existing
  path (0-2). It needs a name, a cost and the previous tier. The new upgrade
  inherits that tier's existing crosspaths and appearance. Supply `stats`,
  `weapon`, `projectile`, `model` or `icon` to customise it. Install all
  crosspath generation edits before adding tiers.

  ```python
  mod = Mod("extra-darts", "Extra Darts")
  mod.existing_tower("DartMonkey").add_tier(
      0, 6, name="Master Spikes", cost=4000,
      description="Throws tougher spikes.",
      stats={"range": 80}, projectile={"damage": 25},
  )
  ```

  Buy extra tiers with the normal in-match upgrade button. In the Upgrades
  screen, extra tiers appear in the same rows with proportionally smaller cards.
  The Paragon is offered after a path's last reachable tier. Other paths still follow
  the tower's normal crosspath rules or the mod's `upgrade_rules`.
  Custom challenges retain their tier caps. Extra paths and tiers above 9
  are outside this API.

- `shop`: `{op,tower,before?|after?|index?,visible?,category?}` moves a tower's shop entry: give at
  most one of `before` / `after` (a tower ID) or `index` (0-512); `visible: false` takes it out of
  the shop; `category` 1, 2, 4 or 8 (primary, military, magic, support).
  `{"op": "shop", "tower": "SharpDartMonkey", "after": "DartMonkey"}`
- `text`: `{op,entries}` adds display text by key (at most 512 entries; keys 1-128 bytes, values
  1024 bytes, no control characters). The game shows a new tower's ID through this table.
  `{"op": "text", "entries": {"SharpDartMonkey": "Sharp Dart Monkey"}}`
- `round_set`: `{op,id,base}` copies a round set under a new ID (`DefaultRoundSet` is the plain
  `rounds` list). Later `set` edits at `/round_sets/<id>/...` change the copy; a mode selects it
  with its `round_set` field. `{"op": "round_set", "id": "ShortRounds", "base": "DefaultRoundSet"}`
- `insert` / `remove`: `{op,path,index,value}` / `{op,path,index}` add or take out one item of an
  existing array (arrays up to 4096 items), e.g. a round's bloon group:
  `{"op": "remove", "path": "/rounds/0", "index": 0}`
- `map`: `{op,id,definition}` registers a playable map; see the website's Content operations page.
- `tower_model`: `{op,tower,asset,muzzle,release}` gives a tower a custom model from the mod's
  `assets/` (`"mod:<id>/<name>"`), its primary weapon's muzzle `[x, y, z]` and release time
  (0-5 s). See Custom models and timed throws below.
- `script`: `{op,id,source?|module?,digest?,tick_interval?,present?}` runs a Rhai or Wasm script;
  the SDK writes it (see Event scripts and WebAssembly scripts below).
- `bloon`: `{op,id,base,patch?}` clones a bloon and adds it to the Sandbox list. Camel-case
  native fields include `maxHealth`, `isCamo`; children must exist and cannot form cycles.
- `mode`: `{op,id,base,patch?}` clones a mode. New IDs appear in the mode screen's custom
  selector; IDs are stable names, not indices.
- `all_modes`: `{op,patch}` changes every mode present at this point in the operation list.
- `set`: `{op,path,value}` replaces an existing JSON Pointer. Roots: `towers`, `tower_tiers`,
  `bloons`, `modes`, `start`, `rounds`, `round_sets`, `freeplay`, `heroes`, `power_towers`,
  `power_projectiles`. A hero's xp curve: `/tower_tiers/<hero>/hero/xp_scale` (xp gained x it),
  `.../hero/cost_per_xp` (a level's price per xp still needed), `.../hero/levels/<i>/xp`. Weapon/projectile/upgrade and
  native statistics changes use these paths. Duplicate exact `set` paths conflict.
- `upgrade_patch`: `{op,tower,path,tier,name?,icon?,cost?,stats?,weapon?,projectile?,...}` changes
  an upgrade and every state that includes it (later tiers, crosspaths). On a hero: path 0, `tier`
  the level (1: every level), its states `<level>00` (all of them, 10-20 too), `xp` in place of
  `cost` (a level is priced from its xp), `name` changing both the level and its upgrade.
- `ability`: `{op,tower,path?,tier,name,from?,patch?,remove?}` adds, changes or removes ability
  `name` in every state that includes upgrade (`path`, `tier`); tier 0 is every state, on a hero
  `tier` is the level. A change touches only the states that already have it (nested objects
  merged); a new one (or one with `from`, a JSON pointer to an ability to copy) goes into every
  state that lacks it. `custom_tag` makes it a scripted ability (`on_ability`). Fields are the
  game's ability fields; an unknown one is refused, and the result must read as an ability.
- `crosspath`: `{op,tower,paths?,high?,above?,states?}` sets a tower's crosspath rule: at most
  `paths` paths used (1-3), at most `high` of them (0-3) above tier `above` (0-5); each left out
  keeps the current one, at first the game's 2 / 1 / 2. Every combination the rule allows that has
  no state gets one: `states` (`{"550": "500"}`, new key -> the existing state it copies), else a
  copy of its nearest state (its highest path, the next capped at tier 2: 5-5-0 copies 5-2-0). A
  copy keeps only its source's effects and shows its source's model; `upgrade_patch` and `ability`
  edits written after it reach it by its digits (a 5-5-0 includes the middle path's tier 3-5
  upgrades). Not for heroes. Three paths and five tiers stay the limit.
- `copy`: `{op,from,path}` copies an existing native definition to another existing path.
  The SDK uses this for reusable projectile templates, e.g.
  `bomb = mod.projectile("bomb", base_tower="BombShooter", damage=10)` and
  `tower.projectile(bomb, pierce=30)`. No runtime script or registry lookup is needed.
- `menu`: `{op,page,path,text?,visible?}` changes an existing frontend scene node when loaded.
  `page` is the prefab filename without `.json`, e.g. `MainMenuUI`; paths are Node-relative.
  Dynamic UI bindings can replace a load-time edit. No arbitrary UI code executes.
- `upgrade_rules`: `{op,max_paths?,above_tier?,max_above?,max_total?,power_pro?,towers?}` changes
  which upgrade combinations towers may buy. See Upgrade rules and crosspaths below.
- Local games with only tier generation and upgrade rule edits prepare the models once
  and save them under `local_extracted/cache/mod-tiers`. The compressed files stay local.
  Game data (including Monkey Knowledge), resolved edits in load order and compiler
  changes select a new file. A missing or damaged file rebuilds automatically.
  Matches in the same session reuse immutable tier models unless cosmetic swaps need
  the full JSON. Other content edits and room packages use the regular compiler.
- `fusion`: `{op,shots_per_second?,absorb_frames?,fly_tier?,fly?,colors?,recipes?}` lets towers be fused
  ("Tower fusion" below).
- `raise`: `{op,tower,field,has?,to,when?}` lifts a limit in every state of a tower: `field` becomes at least `to`
  in every object that has `has` (left out: `field` itself), however deep, and nothing found changes nothing.
  `to` and `when` may be settings; `when` 0 leaves it all alone, so a 0 to 1 setting is a switch
  (`mod.raise_limit`). Two fields exist only for this: `stack` on an Alchemist's brew (brews add up to that many
  and never run out) and `limit` on a Beast Handler pet's power (merging goes on past `max`, up to it). Example:
  `mods/examples/limits-off/`.
- `generate_tiers`: `{op,towers?,max_total?,path_priority?,attack_displays?,merge?,fixes?}` builds the upgrade states a
  game doesn't have (such as `553`) by merging the states it does. See below.

A mistake is reported with where it is. A manifest field names its JSON path
(`Invalid manifest: content[1].op: unknown variant ...`), and a content edit that fails names
its place in the list and its op (`my-mod: content[3] (set): Content path does not exist: ...`).

Three hand-written examples, each loaded by a test (`renderer/src/mod_json_examples_tests.rs`):
`mods/examples/sharp-darts` (a tower variant), `mods/examples/short-rounds` (a round set and a
mode that plays it) and `mods/examples/night-theme` (an accent and a map/sprite shader, no
content). The SDK-built examples are in `tools/mod_examples`.

Inspect your local `local_extracted/game/game.json` and `ui/prefabs` for supported fields.
Patches reject misspelled/missing fields. Definitions are deserialized before use; an invalid
content transaction leaves the base data unchanged and reports its error in the client log.
The native engine executes existing behavior types: arbitrary new behavior, scripted widgets,
custom profile counters and a custom art importer remain future API work. This is not a
MelonLoader compatibility layer. Do not bundle or redistribute extracted BTD6 content.

## Upgrade rules and crosspaths

By default a tower may use two paths, and only one of them past tier 2 (BTD6's 5-2-0 rule).
`upgrade_rules` replaces that for every non-hero tower while the mod is enabled:

| Field | Meaning | BTD6 | Range |
|---|---|---|---|
| `max_paths` | paths with at least one upgrade | 2 | 1-3 |
| `above_tier` | the tier a path must pass to count as "above" | 2 | 0-5 |
| `max_above` | paths past `above_tier` | 1 | 0-3 |
| `max_total` | upgrades across all paths (none: no limit) | none | 1-15 |

`power_pro` sets the same fields for Powers Pro towers (towers whose paths stop at tier 3), and
`towers` sets them for named towers, e.g. `"towers": {"BeastHandler": {"max_paths": 2}}`. A tower's
own limits win, then `power_pro`, then the top-level fields; a field left out keeps the level
below it. Heroes keep their own levels. Only one enabled mod may set upgrade rules; a second is
reported as a conflict. A rule only allows an upgrade the game has a state for, so a mod that
opens more combinations also needs `generate_tiers` (or its own tiers).

`generate_tiers` fills in every missing three-digit state of each tower in `towers` (default:
every non-hero tower with three paths), at most `max_total` upgrades in all (default 15). Each new
state is merged from the two existing states it sits between, the same way as the Ultimate
Crosspathing mod for BTD6: the path ranked first in `path_priority` keeps its own state, and the
other's numbers are added on top.

- `path_priority`: per tower ID, the order the three paths rank in, e.g. `{"BombShooter": [2,1,0],
  "default": [0,2,1]}` (`default` covers the rest; without it, `[0,2,1]`).
- `attack_displays` optionally groups existing tiers by tower ID and shared attack visuals.
  For example, `{"Example":[{"tiers":["030","031"],"first":0,"count":2}]}` gives each of
  the first two slots a distinct identity shared across those tiers. The first tier supplies
  the model and offset. Set `first` to -1 and `count` to 1 for an ability display.
  If a display moves between tiers, `"source":["030",1]` aliases a single slot to that
  tier and index. Attacks with different display identities stay separate. Their displays
  follow the final attack order after fixes.
- `merge` (all optional; defaults shown):
  - `keep: ["is_power_tower","is_power_pro"]` and `keep_containing: ["anim","offset","eject","rate"]`:
    number fields named, or whose names contain these, keep the left state's value.
  - `scale: ["rate"]` and `scale_containing: ["pierce","range"]`: these are scaled by the right
    state's change instead of added. An exact `scale` name wins over everything; then `keep`
    and `keep_containing`; then `scale_containing`. Names are matched in lower case.
    Scaled weapon rates compound even if both changed to the same value. Tower and
    attack ranges round to single precision before the next merge.
  - `list_keys: ["model_name","name","id","tag"]`: two objects are the same part when the first of
    these fields either has is equal in both. In a list, each of left's parts merges with the
    first same part of right's, and right's parts that match none of left's are added. Two parts
    that aren't the same keep left's, except: an emission with more shots wins (a line beats any
    count), and two projectiles with different `pid`s merge their fields but not their lists'
    parts. Abilities are the same by `name`, attacks also need the same line emission and
    rotation, parts with a `kind` (effects, emissions) need the same kind, and any two
    projectiles in a list are the same.
  - `bitwise_and: ["immune","cant_hit"]`: bloon property sets; the new state pops what either pops.
  - `prefer_true: ["camo","detect_camo","ignore_blockers","shared_range"]`: on if either is on.
    Other flags and strings take right's value only when left still has the ancestor's.
  - `shared_abilities: ["Super Monkey Beacon","Monkey Boost Pro"]`: abilities whose names both
    start with one of these are the same ability.
  - `linked_emission_damage` (default false) keeps a radius-linked projectile's left emission when kinds differ and scales damage by the right shot count divided by the ancestor count, rounded to nearest even.
  - `left_state_fields: ["portrait","tsm_theme","set"]`: copied whole from the left state.
  - `new_attacks_reach_range: true`: with the merged range above the right state's, every attack
    (abilities' too) gets at least the merged range.
  - `attacks_reach_tower_range: true`: the state's own attacks get at least its range.
- Generation includes tier tables under `power_towers`. A bank with `auto` and `collect_on_full` enabled collects on deposits and production as well as at round end.
- `fixes`: changes made to the new states once every state is made (as the BTD6 mod runs its
  post-merge fixes when the made towers load, so states are merged from unfixed parents), as
  `{towers?, when?, below?, if_zero?, actions}`. `when: [0,4,0]` applies it only to states with at least
  those tiers and `below: [6,3,6]` only to those under them (a middle path below 3). An optional numeric
  `if_zero` (including a resolved setting) runs the fix only at zero. A fixed state
  the game can't read stays unfixed. Each action names `do` and paths like
  `/attacks/0/weapons/0/projectile`: `*` is every part of a list, a number one part, `**` the value
  and every object inside it, `[name=Bomb Blitz]` the parts (after `**`, the objects) with that
  value (`a|b` either; a list field matches when any part does), `[retarget]` those with that
  field, `[name~=Third]` those whose field contains the text, `[=Moabs]` list parts equal to it,
  and `&` joins tests (`[prevent=true&tags=Moabs]`). "Another state" below is a tier template such
  as `"{0}00"` (this state's top path tier, the rest 0) or `"000"`, read before any fix:
  - `{"do":"set","path","value"}` sets a value (adding a missing last field, except under `**`).
  - `{"do":"set_from","path","from","from_tier"?,"times"?,"divide"?,"add"?,"mult"?}` sets it to the
    number at `from` (in another state with `from_tier`), times and divided by numbers in other
    states (`{"tier","path"}`), x mult + add; whole-number fields stay whole.
  - `{"do":"copy","from","to","from_tier"?,"unless_same_in"?,"keep"?,"remove"?}` replaces each
    value at `to` with the first at `from` (in another state with `from_tier`; not when the
    `unless_same_in` state has the same value there), minus its `remove` fields, keeping the
    replaced value's `keep` fields.
  - `{"do":"keep_first","path","where","equals"}`: where a list has more than one part whose
    `where` value is `equals`, they are taken out and the first is put back at the end.
  - `{"do":"remove","path"}` takes out what the last part picks (a field, list parts).
  - `{"do":"set_max","path"}` sets every number at the path to the largest of them.
  - `{"do":"scale","path","by"}` multiplies every number at the path. Optional
    `"indices":[4,5]` selects the fifth and sixth matches across the whole path.
    Use array wildcards such as `/attacks/*/weapons/*/rate` for stable ordering.
  - `rebase_attack` replaces a named `source` attack with its `target` variant from
    `base_path` (0-2). It replays vanilla crosspaths through `cross_limit`, then applies
    higher-tier weapon changes for matching names and updates attack filters.
    `copy_changed` optionally propagates a changed weapon field at a selector.
    If the variant first appears later, its firing geometry is used with the source weapon.
  - `{"do":"gather","from":[...],"to"}` sets each value at `to` to a list of the first value at
    each `from` path.

A generated state looks like the existing state its left parents come from (the BTD6 mod's merge
starts from a copy of the left parent, model and all), recorded per tower in
`tower_tiers[...].look_like`. States the game can't read after merging are left out, so the
rules simply don't offer them. Upgrade prices and paragons are unchanged.

[`mods/ultimate-crosspathing`](https://github.com/blinkywink/rrbtd6/blob/main/mods/ultimate-crosspathing/mod.json) is the full example: it lets every
path reach tier 5 at once (up to 5-5-5), with a Max Tiers setting. To install it, copy that folder
into your Mods folder (Mods > Open Mods Folder), press Reload Mods and switch it on.

## Squads, crowds and big worlds

Four operations for large battles. They work together or alone; each does nothing to a game without it.

- `world`: `{op,scale,lanes?,gap?}` makes every map `scale` times larger (1 to 5): tracks, land, water,
  heights and the map's picture. Towers, bloons, ranges and speeds keep their real size and speed, so a map
  at 4 looks like the same map with everything on it a quarter as big. `lanes` (odd, to 9) splits each track
  into that many side by side, `gap` world units apart, and groups take them in turn, so a crowd fills the
  road. The player zooms with the mouse wheel over the map and drags it with the middle button. Moving map
  parts and events (removables, gates) are left out of a larger world.
- `crowd`: `{op,count,gap?,moab_gap?}` turns each bloon a round sends into `count` (to 50). Together they pay
  what the one paid; lives are `count` times as many, so a leaked crowd costs the same share. A group is made
  longer where its bloons would come closer than `gap` seconds (`moab_gap` for MOAB-class). Bosses stay single.
- `squad`: `{op,id,base,set?,radius,share,price?,roster,upgrades,crosspath?}` adds a shop tower that is a whole group
  of the game's towers: bought, aimed, upgraded and sold as one. Every member is a real tower that aims, fires,
  buffs and uses its abilities as if it had been placed; its pops are the squad's. Each `roster` entry is
  `{tower,count,tiers,count_by,tiers_by,reach?}`: six counts and six tier states (`"302"`), taken by the squad's
  own tier on path `count_by` and `tiers_by`. `upgrades` names up to five upgrades a path (`text` gives what the
  player reads; a name with one dash shows the icon of the game's upgrade after it, like `"Camp3-Crossbow"`).
  A squad has at most 200 members.
- `shop_only`: `{op,towers,heroes?,hero_share?,hero_price?}` leaves only these towers (and the hero) in the shop.
  `hero_share` and `hero_price` make the hero and its levels cost as a squad's member does (below).

A squad has no price of its own: it costs what its members cost, base price and every upgrade, added up from
the player's own game data, divided by `share`, times `price` per cent (100 if left out). An upgrade costs what
it changes. With `share` and `count` the same, a squad costs as much against a crowd as one tower does against one
bloon, and does better: every shot has more bloons behind the first. `scale`, `count`, `share` and `price` may each
be a setting of the mod's.

```python
guard = mod.squad("guard", "DartMonkey", title="Guard", description="Twelve darts and a leader.", share=20, radius=22,
    roster=[mod.member("DartMonkey", [0, 1], "205", count_by=2),           # path 3: the leader joins
            mod.member("DartMonkey", [12, 20, 40], ["000", "002", "022"])],  # path 1: how many, path 2: their tiers
    upgrades=([("More", "Twenty of them.", "Sharp Shots"), ("Many more", "Forty.", "Razor Sharp Shots")],
              [("Keen eyes", "They see camo.", "Enhanced Eyesight"), ("Quick", "They throw faster.", "Quick Shots")],
              [("A leader", "A Crossbow Master.", "Crossbow Master")]),
    crosspath=(3, 1, 2))
mod.shop_only([guard])
mod.crowd(20, gap=0.03)
mod.world(4, lanes=5, gap=11)
```

[`tools/mod_examples/army-war`](https://github.com/blinkywink/rrbtd6/blob/main/tools/mod_examples/army-war/mod.py) is the full example: six mixed squads
in place of the shop, crowds of twenty and maps four times larger. Its built `mod.json` is beside it: copy the
folder into your Mods folder (Mods > Open Mods Folder), press Reload Mods and switch it on.

## Python authoring helpers

The SDK runner supplies `Mod` to the author script; leave your instance named `mod`.

```python
mod = Mod("example", "Example")
tower = mod.tower("dart", base="DartMonkey", cost=100)
tower.projectile(damage=3, pierce=4)
tower.weapon(rate=0.5)
mod.bloon("strong-red", base="Red", maxHealth=5)
mod.mode("practice", base="Medium", cash=2000)
# Optional global/edit examples:
mod.all_modes(lives=500)
mod.set("/modes/Medium/cash", 1500)
# Heroes: levels, xp curve, abilities.
dart = mod.tower("dart-plus", base="DartMonkey")
quincy = mod.tower("quincy-plus", base="Quincy")
quincy.hero_level(10, xp=4000, stats={"range": 60}).xp_scale(1.5)
quincy.edit_ability("Rapid Shot", cooldown=30.0).remove_ability("Storm of Arrows", tier=15)
quincy.edit_ability("Volley", tier=12, cooldown=50.0, custom_tag="volley")
# Crosspaths: two paths to tier 5 (5-5-0), the new states copied from their nearest.
dart.crosspath(high=2)
```

Projectile/weapon helpers default to tier `000`, attack 0, weapon 0. Pass `tier`, `attack` or
`weapon` to edit others. Inherited upgrade tiers retain their original values unless edited.
Other languages may emit the same JSON; there is no Python runtime dependency in gameplay.

## Optional Sandbox settings

`on_new_sandbox` may set whole-number `starting_cash` (0..1e12), `starting_lives` (1..1e9).
Omit a value to retain the game's value. `settings` can expose bounded numeric inputs with quick +/- controls:

```json
"on_new_sandbox": { "starting_cash": 100000 },
"settings": { "starting_cash": { "min": 0, "max": 1000000, "step": 10000 } }
```

Click a setting value to type a number. Enter saves, Escape cancels, and Ctrl+A /
paste are supported. Out-of-range values or values that do not match the step are
rejected without changing the saved setting.

Each control may also carry the author's presentation: `label` (48 bytes, replaces "Starting
cash"), `description` (240 bytes, a line shown under it) and `section` (48 bytes, a heading the
control sits under; controls with the same section share one heading):

```json
"settings": { "starting_cash": { "min": 0, "max": 1000000, "step": 10000,
  "label": "Bank", "section": "Economy",
  "description": "What you start every Sandbox with." } }
```

A mod can also offer settings of its own and use them in its content. Give each one a name
(1-32 of `a-z`, `0-9`, `_`, starting with a letter), a `label` and a `default`; content refers to
it with `{"$setting": "name"}` wherever a number goes in `set`/`patch` values and the
`upgrade_rules` and `generate_tiers` numbers:

```json
"settings": { "max_tiers": { "min": 7, "max": 15, "step": 1, "default": 15, "label": "Max Tiers" } },
"content": [ { "op": "upgrade_rules", "max_paths": 3, "max_total": { "$setting": "max_tiers" } } ]
```

A mod may have up to 16 of its own settings. The content is checked at each setting's default,
lowest and highest value when the mod loads, so a range the content can't take (such as
`max_total` up to 20) is reported then. A co-op room's host sends its own values to the room.

Bounds, default and step are whole numbers. Step must be positive; both bounds and default
align to it from `min`. Overrides live in local `mod_settings`, survive disable, and use the
same resolver for preview/gameplay. Reset restores defaults, including after an author removes
all controls. Invalid settings in a disabled mod do not block enabled mods. Sandbox rules
only run in new local Sandboxes; two enabled mods setting the same Sandbox value conflict.

## Private co-op

In Co-op choose Create Match (Mods): the host ticks the set before the room opens (it is fixed
from then on; the lobby has no mods menu), and the other players are asked to download it
(Download / Leave), unless every mod is on the reviewed list (`mods/trusted.json`). The
host sends hash-checked manifests over the existing encrypted P2P connection, including to
clients without those mods installed. Room data is held in the room snapshot, isolated from
local installed mods. Event scripts are sent and run on every player: Rhai source inside the
manifest, a Wasm module as a hash-checked file under the mod's `assets/scripts/`. Art is sent
too: the mod's `assets/` files (models, status icons) and its icon and gallery pictures are
listed by hash and fetched from the host in chunks (up to 128 files / 32 MiB of art per room,
across all its mods; each mod is under 10 MiB in all). Python
build scripts and native code are never sent or run. Initial compiled state is checked by the
normal load barrier. Changes clear readiness; match start locks mods. Limits: 16 data mods /
24 KiB of source manifest text (40 KiB encoded). Identical base client/build/data are required.

## Updater

Release `version.json` includes `assets_revision`; full extraction stamps the corresponding
`local_extracted/assets_version.json`. Compatible code updates install through the launcher.
An asset mismatch offers old-version play or rerunning the setup mod inside BTD6. New assets
are staged before the recoverable release swap; preferences, local profiles and local name seeds
are preserved. A failed extraction never replaces the working assets. Installed game EXEs
route through the launcher; development builds without a release manifest stay direct.

## Custom models and timed throws

Start with a complete original example (no game art is included):

```
python tools/mod_model.py template mods/throwbot
python tools/modsdk.py build mods/throwbot/mod.py
```

Enable Throwbot in Mods, then start a new game. It has a blue animated robot body,
a gold custom projectile and a release socket. All importing/baking happens on the
author's computer; gameplay uses the existing native mesh, animation and weapon paths.

In an author script:

```python
mod = Mod("my-mod", "My mod")
tower = mod.tower("robot", base="DartMonkey")
tower.model("robot")
tower.projectile(display=mod.model("bolt"), damage=3, pierce=4)
```

Put the files in `mods/my-mod/assets/robot/` and `assets/bolt/`. The folder must match
the mod ID. `tower.model` reads the baked `mod_socket`: it applies the primary muzzle
and release lead to every inherited upgrade tier. Secondary weapons keep their original
sockets. Projectile stats can be changed per tier using - `tower.upgrade(path, tier, name=..., description=..., icon=..., cost=..., ...)` now also
  supports custom upgrade names, descriptions (`mod.text`), and `mod:<id>/<asset>.png` icons
  (`mod.asset_png("icons/...")`), alongside `mod.text({...})` and `tower.ability(...)` for
  scripted abilities (`on_ability` triggered via `custom_tag`).

For a simple mesh, export a triangulated OBJ and a PNG atlas from your modeling tool:

```
python tools/mod_model.py import robot.obj --texture atlas.png \
    --out mods/my-mod/assets/robot --muzzle 4 8 6 --release 0.15
```

OBJ space: Y up, +Z forward, feet at the origin. Coordinates are game units (the starter
is about 14 units tall). `--muzzle X HEIGHT FORWARD` is the local hand/barrel release
point. `--release` is seconds into Attack. With no attack sequence, the model aims and
fires correctly but has no animated throwing motion. Add `--attack frame01.obj frame02.obj ...`
with identical topology/face order to bake that motion. Use `--fps` for the sample rate.

For rigged animation, bake the evaluated Blender timeline directly:

```
blender --background robot.blend --python tools/blender_mod_model.py -- \
    --out mods/my-mod/assets/robot --idle 1 60 --attack 61 90 \
    --release 70 --texture atlas.png
```

Blender space: Z up, -Y forward. Add an Empty named `Muzzle`, parent it to the throwing
hand or barrel, and put export meshes in a `RustTD6` collection. The example uses frames
1–60 for Idle and 61–90 for Attack, with release at frame 70. Rigs and modifiers are
baked into vertex poses. Use one PNG atlas; arbitrary Blender material shaders are not
imported. Keep topology stable. Limits: 60,000 split vertices, 600 frames per clip,
128 MiB uncompressed animation. Lower-poly models and fewer samples load faster.

Reload Mods after rebuilding and start a new match; no client restart is required.
Models travel in private co-op: the host's `assets/` files (up to 128 files / 32 MiB per
room) are listed by hash and joiners who choose Download fetch them in chunks, checked
against the hash. To share a mod's art, its folder name must be its ID (art keys are
`mod:<folder>/<asset>`).
Models do not add arbitrary simulation behavior: the cloned tower/weapon supplies
its targeting and projectile rules, which you can edit with the content API.

## Editing individual upgrades

```python
tower.upgrade(0, 1, cost=150,
    stats={"range":40},
    weapon={"rate":0.5},
    projectile={"damage":5, "pierce":5, "display":mod.model("bolt")},
    model="robot-upgraded")
```

Paths are 0-2. Tiers are 1-5, plus tiers 6-9 added by a mod. This edits the purchase price and the selected
upgrade's resulting tier states, including later tiers and crosspaths. Values are
absolute replacements; write lower tiers first, then higher tiers to override them.
`stats` edits native tower-tier fields, `weapon` edits the primary weapon, and
`projectile` edits that weapon's projectile. Unknown fields fail validation rather
than being silently ignored. A model swap uses the exported muzzle and release time.
To replace the entire projectile behavior, pass a template rather than a field patch:

```python
bomb = mod.projectile("grenade", base_tower="BombShooter", damage=10)
tower.upgrade(0, 2, projectile=bomb)
```

That copies the complete native projectile configuration, including its existing
behavior models, before applying your overrides. A plain dict retains behaviors
not mentioned in the patch. New behavior *types* still need engine support.

Secondary weapons/other attacks can still be edited through explicit `set` / `copy`
paths or per-tier `tower.weapon` / `tower.projectile` calls.

## What is not implemented yet

This is a growing authoring API, not unrestricted access to every game system.
Extra upgrade paths (fourth paths and beyond) are not supported: the current engine
and upgrade UI store exactly three paths. Generated crosspath states reuse an existing state's
model; they don't get new art. Existing menu text/visibility can be
patched. Script-created interactive in-match UI is supported; arbitrary new frontend screens remain pending.
There is no map importer or editor; the `map` content operation registers a playable map from a hand-written definition and a baked model (Python SDK: `mod.map(id, name, difficulty, model, data)`; documented on the website's Content operations page; worked example: the Twin Lanes map of `tools/mod_examples/versus-lanes`, whose `map/make_map.py` writes the geometry and the baked ground quad + `preview.png`; host tests play a match on it, nobody has seen it rendered). Additional native simulation behaviors also
need engine hooks; changing data does not invent an unsupported behavior.

The intended direction is a general mod platform: arbitrary upgrade graphs, complete
per-upgrade behavior/art changes, custom maps with paths/areas/visuals and scripted
interactions, custom UI with actions, and co-op dependency/asset sharing (data, scripts
and model art already travel with a room).
These capabilities must work through documented code APIs and reload safely, with
no in-game authoring editor or per-frame Python/DLL injection.


## Event scripts, custom UI and shop placement

This is now more than a tower template format. Existing towers have editable handles:

```python
mod = Mod("example", "Example")
mod.existing_tower("DartMonkey").shop(after="SniperMonkey", category="military")
robot = mod.tower("robot", base="DartMonkey", cost=300)
robot.shop(before="DartMonkey")
mod.existing_tower("BananaFarm").shop(visible=False)
mod.script("mechanics", file="mechanics.rhai", tick_interval=60)
```

Shop positioning accepts **one** of `before`, `after`, or zero-based `index`. It changes
both native shop layouts. Categories are primary/military/magic/support. Existing mode
restrictions still apply. `stats(...)` updates a tower definition; `upgrade(...)` updates
its later/crosspath states. `set`/`copy` replace existing native fields. `insert(path,
index, value)` and `remove(path, index)` change arrays, including attacks, weapons,
abilities and round groups. Values must conform to native data types; adding a new
array entry does not create a new native behavior type.

### Actual running code

Rhai is a small embedded language with functions, loops, conditions, arrays and maps.
Python is just the build tool. Scripts compile once when a match loads. No DLL injection
or restarting the client is needed; after rebuilding a mod, Reload Mods and start a new
match. Active matches keep their compiled definitions and script state.

```javascript
fn on_new_game(ctx) { this.reward = 100; [] }
fn on_round_end(ctx) {
    if ctx.sandbox { return []; }
    this.reward += 10;
    [#{op: "cash", amount: this.reward}]
}
```

The same script in Rust (a Wasm module; see "WebAssembly scripts (Rust)" below). State lives in statics:

```rust
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use rtd6_mod::{ctx, cmd};

static REWARD: AtomicI64 = AtomicI64::new(100);

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() { REWARD.store(100, Relaxed); }
#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::sandbox() != 0.0 { return; }
    let reward = REWARD.fetch_add(10, Relaxed) + 10;
    cmd::cash(reward as f64).send();
}
```

Define only the callbacks you need. Available hooks: `on_new_game`, `on_round_start`,
`on_round_end`, `on_tower_placed`, `on_tower_sold`, `on_tower_upgraded`, `on_set_point`, `on_towers_changed`,
`on_pop`, `on_ability`, `on_map_pick`, `on_query`, and `on_tick`. Pop callbacks aggregate all pops in one simulation step.
`on_tower_upgraded` also comes once for each level a hero gains from xp (path 0, cost 0, the
hero's owner as player), and for the upgrades `upgrade_tower` and `hero_xp` commands make, right
after the callback that sent them (its commands applied first). Tick interval uses
simulation steps (60 per simulated second), not render frames. No callbacks run while
paused, except explicit UI actions. `this` is a per-script, per-match map; it is not a
save file. Helpers must be functions; top-level script statements are not executed. Call a helper
that uses persistent state as `this.helper(ctx)` so its `this` remains bound.

`ctx` contains `cash`, `lives`, `round` (completed rounds), `tick`, `popped`,
`tower_count`, `bloon_count`, `sandbox`, and (api_version 2) `player` (see "Players and versus"). It is read-only snapshot data. Return an
array of commands. Supported commands:

- `#{op:"cash", amount:100}` adds cash (negative subtracts); api_version 2 takes `player` (see "Players and versus").
- `#{op:"lives", value:200}` sets lives; does not revive an ended game.
- `#{op:"spawn", name:"Blue", count:30, spacing:0.2}` queues native spawns in any mode (api_version 2 also takes `path`, `camo`, `regrow`, `fortified`).
- `#{op:"clear_bloons"}` / `#{op:"reset_cooldowns"}`.
- `#{op:"popup", title:"Hello", body:"Your text"}` opens a native modal OK popup (api_version 2: `player`, see "Players and versus").
- `#{op:"place_tower", tower:"DartMonkey", pos:[x, y]}` buys and places a tower as the acting player would (refused quietly if it can't be placed or paid for); api_version 2 takes `player`.
- `#{op:"end_match", winners:[1]}` (api_version 2) ends the match; see "Players and versus".
- `#{op:"ui", widget:#{id:"panel", tree:node, actions:#{"Button":"on_click"}, modal:true, tower_types:["my-mod-tower"]}}`
  creates/replaces a custom native UI tree owned by this script. When `tower_types` is non-empty,
  the widget shows only while a matching tower is selected and button actions deliver `ctx.event.tower`.
  `player: 1` (api_version 2) shows it to that co-op player only.
- `#{op:"remove_ui", id:"panel"}` removes one of this script's widgets.
- `#{op:"prop", id:"gate", asset:"mod:my-mod/portal", pos:[x, y, z], rot:0.0, scale:1.0, anim:"Idle", visible:true}`
  and `#{op:"remove_prop", id:"gate"}` place, move, scale, animate, and remove custom 3D map props (max 256).
- `#{op:"pick_map", tag:"place_portal", prompt:"Click on a track"}` and `#{op:"cancel_pick"}` enter/exit
  interactive map-pick mode, delivering `on_map_pick(ctx)` with `ctx.event = #{tag, x, y, player}` (co-op synced;
  `player` on either, api_version 2: one player's pick).
- `#{op:"spawn_effect", pos:[x, y], fx:"...", scale:1.0}` plays an existing native particle effect on the map.

### Custom UI, not an in-game editor

Widgets use the same `name` / `active` / `rect` / `comps` / `children` data shape as
native exported UI. Images, text, anchoring, masks, layout groups and buttons use the
native UI renderer. Rect coordinates are in a 3840x2160 reference canvas, with Y up;
anchors adapt to the viewport. Bind descendant paths **relative to the widget root**
to your own one-argument script functions. An empty path binds the root itself. Your
callback receives `ctx`, can branch/change `this`, update its UI and issue game commands.
The topmost modal widget owns input. OK popups block the UI and map underneath.
A visible widget can set `hide_lives: true` or `hide_round: true` to replace either native
readout with its own. These flags only affect the local HUD while the widget is visible.
Both default to false.

A widget with `bloon_tray: true` opens from the shop's bloon button in co-op.
It replaces the Powers menu while the widget is available. Anchor the tree inside
the 600-unit-wide tray. Multiple widgets can share the tray, including private
`player` widgets. Opening it is local to that player. The widget must be nonmodal
and cannot require a tower selection. Outside co-op or in sandbox, it uses the
normal HUD canvas. Keep essential match information in separate HUD widgets.

### Current limits and performance contract

This is the foundation for broader mechanics, **not unlimited engine access yet**.
Runtime UI currently targets in-match overlays; load-time `menu(...)` edits still handle
existing frontend pages. There are no arbitrary new renderer/physics behavior types,
unrestricted new per-entity behavior types or extra upgrade paths yet.
Script mods work in co-op: scripts run inside the simulation on every player, there is no
wall clock (`timestamp()` isn't available), and a widget button runs its event for everyone
on behalf of the player who pressed it.

Each callback has a 30,000-operation limit and 16 call levels; persistent state is limited
to 64 KiB. A failed/over-budget script disables itself for the match. Commands validate
as a batch before applying; maximum 512 per callback. Source is limited to 32 KiB within
the manifest. There are at most 64 active widgets, 128 nodes per widget,
12 tree levels and 32 action bindings. No filesystem/network/process APIs are exposed.
No scripts means no engine allocation; native attacks and projectiles stay native.
Some limits are shared by all loaded mods, so one busy mod can use them up for the others: the
100,000 Rhai operations per step (the script running when they run out is disabled), 256 props
and 64 widgets in all (the script whose command passes the limit is disabled), 4096 queued
`set` / `damage` calls and 512 api 1 `damage_bloon` per step (the rest dropped), 64
waiting `inspect` queries, 64 `spawn_projectile`s per step and 512 mod-spawned projectiles alive
(the rest refused). Input: 16 key and 16 button events per player per batch (the rest dropped
and counted), 16 claimed keys per mod. Per mod: script looks and floating texts (an equal share each),
fuel, data, timers and statuses.
UI trees rebuild only when changed. Prefer round/entity hooks over frequent ticks.


## WebAssembly scripts (Rust)

Wasm scripts need `api_version: 2` (`Mod(..., api_version=2)`); API 1 is Rhai only.

A script can be a Wasm module instead of Rhai source. Write it with `tools/modsdk-rs`
(example: `tools/mod_examples/wasm-shield/`), build it, then embed it:

```text
# in the example's folder
cargo build --release --target wasm32-unknown-unknown
python -I tools/modsdk.py build tools/mod_examples/wasm-shield/mod.py \
    --out mods/wasm-shield/mod.json
```

Hooks have the same names as in Rhai, as exported `extern "C" fn()`. State lives in statics.
Commands are built with the typed builders in `cmd` (`cmd::cash(25.0).player(1).send()`; a nested
value such as a widget in a closure, `cmd::ui(|w| w.str("id", "panel"))`), by number, not by name
(`FIELDS.md`, "Commands"), straight into the module's own command buffer, which the host reads after
the hook: no JSON and no host call (`tools/modsdk-rs/src/abi.rs`, "Commands"). At most 512 per
callback; the SDK's buffer holds 64 KiB. `send` returns `false`, queueing nothing, if it is full.
Nothing is copied in unless asked for, and nothing goes by name: `num(id)` reads any field by number
(`fields::id::EVENT_COST`; `FIELDS.md`), `event_text(id, &mut buf)` a text field (`EVENT_TOWER`),
`helpers::...` the read helpers (`closest_point`, `track_info`, `players`, ...), and
`Query::bloons()...rows(&fields, &mut out)` entities with their fields, a row each.
The module is copied to the mod's `assets/scripts/`; the manifest names it with its SHA-256, and
co-op sends it like model art. The host runs it with the `wasmi` interpreter: 1,000,000 fuel per call and, for each script, 20,000,000 per simulation step (plus a 2,000,000
reserve for `on_tick` and `on_timer`, which always guarantees one full-limit call). A call that might not get its full
limit is skipped for that step; passing the per-call limit disables the script, 4 MiB of memory, 1 MiB per module, no imports beyond the
SDK's. Formatting floats is the usual fuel sink: `core::fmt` spends thousands of instructions per
`{}` / `{:.2}` on an `f64`, so 40 commands with float positions can use up a call. Write
whole-number values as integers (`x as i64`) and keep the floats formatted per call few.
A script that fails is off for the rest of the match, and a toast says which and why: "ran out of
fuel", or for a Rust panic its message and place ("panicked: index out of bounds: the len is 3 but
the index is 5 (src/lib.rs:9)"). The SDK keeps the message for the host (feature `panic-message`,
on by default, about 2 KiB in a module that can panic; `default-features = false` leaves it out).
Debug lines: `log(text)` in a Rust module (`present::frame::log` in a presentation module) and `print` / `debug` in
Rhai say a line for the mod's author, printed as `Mod log <mod id>:<script id>: <text>`. Nothing reads a line back, so
it changes nothing in a match, its checksum or a replay. Lines go to the console; with the environment variable
`RRBTD6_MOD_LOG=screen` each is also a toast in the game, and with `RRBTD6_MOD_LOG=<file>` they are added to that file
(a Windows build has no console). A line is cut at 200 characters, a text over 1 KiB is refused, 1 fuel a byte, and at
most 60 lines a second are kept.
A bloon holds at most 32 mod tags, and at most 100,000 spawns wait in the queue.
Rhai and Wasm scripts compose. Rhai scripts run in the Rhai interpreter unless compiled.

The raw imports (module `rtd6`: names, signatures, return values, the `api_version` each needs, field ids) are
listed in `tools/modsdk-rs/src/abi.rs`, a standalone header for writing a guest in another language;
a host test checks it against the host's linker.

Every example under `tools/mod_examples` builds with `sh tools/mod_examples/build_all.sh [example ...]`
(it needs a toolchain with the `wasm32-unknown-unknown` target, `RTD6_WASM_TOOLCHAIN=<dir with rustup/
and cargo/>` if yours is elsewhere), and `sh tools/mod_api_tests.sh` runs the whole mod API test suite
on them (`docs/dev/MOD_API_V2_TESTS.md`).
In a Windows shell use the PowerShell twins: `powershell -ExecutionPolicy Bypass -File
tools\mod_examples\build_all.ps1 [example ...]` and `tools\mod_api_tests.ps1 [-Quick]`.

A mod with a Wasm module must live in a folder named after its ID. Floats are deterministic (every
NaN is the canonical one), so co-op players compute the same bits. Modules that change tables
(`table.set/grow/fill/copy/init`, `elem.drop`) or have mutable reference globals are refused.

## Mod API 2: entities (`api_version: 2`)

Rhai and Wasm have the same calls with the same timing (Wasm: `rtd6_mod::entity`, example
`tools/mod_examples/ricochet/`). Design: `docs/dev/research/mod-api-v2.md`.

A **reference** is an integer: kind in bits 48-50 (1 bloon, 2 tower, 3 projectile), the entity's id
below; 0 is none. Rhai: `bloon_ref(id)`, `tower_ref(id)`, `projectile_ref(id)`, `ref_id(r)`,
`ref_kind(r)` (`"bloon"`, ...). A bloon is gone once its health is 0 (a pass can leave it listed
until it ends); calls never see a dead bloon.

| Rhai | Wasm (`entity::`) | Takes effect |
|---|---|---|
| `get(r, "bloon.hp")` -> number or `()` | `get(r, field) -> Option<f64>` | read now |
| `set(r, "bloon.hp", 5)` / `set(r, f, v, layer)` -> status | `set`, `set_on_layer` | queued |
| `data(r)` -> blob or `()` | `data(r, &mut buf) -> Option<len>` | now |
| `set_data(r, blob)` -> status | `set_data(r, &bytes)` | now |
| `timer(r, "name", ticks)` -> status | `timer(r, name, ticks)` | now |
| `damage(r, amount, "tag", credit)` / `+ layer` -> status | `damage`, `damage_on_layer` | queued |
| `query(#{...})` -> array of references or `()` | `Query::bloons()...run(&mut out)` | now |

Status: 0 done or queued, 1 gone, 2 refused (unknown field, value out of range, too many timers).
Queued calls apply in call order (each checks its entity again) at the next simulation boundary:
right after `on_tick`, or at the start of the next step for calls made during a step. Data and
timers belong to the calling mod; another mod can't see them.

- **Fields** (Wasm: `field("bloon.hp")` once, at load; `fields!` caches them). Bloon: `bloon.id`,
  `layer`, `hp`*, `x`*, `y`*, `distance`*, `path`*, `hold`* (0/1), `camo`* (only 0: removes camo,
  children too), `fortified`, `regrow`, `is_moab`, `ref`, `properties`, and `lead`, `black`,
  `white`, `zebra` (black and white), `purple`, `frozen` (0/1). Tower: `tower.id`, `x`, `y`, `target`*
  (0 First, 1 Last, 2 Close, 3 Strong, 4 Point; -1 another mode), `point.x`*, `point.y`*,
  `tier.top` / `middle` / `bottom`, `pops`. Projectile: `projectile.id`, `owner`, `x`, `y`,
  `velocity.x`*, `velocity.y`*, `damage`*, `pierce`*, `remaining`* (seconds). * settable, with
  the ranges of `entity_patch`. In `before_damage` the hit bloon's fields also read with `num`,
  and `event.ref` is its reference.
- **`bloon.properties`**: the bits native immunity checks, as `query`'s `has` / `lacks` (below):
  the model's BloonProperties (1 lead, 2 black, 4 white, 8 purple; a Zebra is 6, a DDT 3, a
  Golden Bloon its round's variant, e.g. GoldenLeadPurpleZebra 15, a Dreadbloon 1), 16 while
  frozen, less what an attack's RemoveBloonProperty took off; then 32 camo (as it is now), 64
  fortified, 128 regrow, 256 MOAB-class. Read it instead of rebuilding immunities from tags
  (tags don't name Zebra's, DDT's or Golden's properties). Boss-only rules (a Dreadbloon's
  `badImmunity`, phases) are not in it. Wasm: `entity::properties(r)`.
- **Data**: up to 512 bytes per entity per mod; empty removes it.
- **Timers**: up to 8 names (32 bytes) per entity per mod; `ticks` 1-10,000,000 simulation steps
  from now, 0 cancels, setting a name again moves it. When due, the mod's `on_timer(ctx)` runs at
  the start of a step, before `on_tick`, with `ctx.event = #{ref, kind, id, name}` (Wasm:
  `entity::event_ref()`, `event_text(fields::id::EVENT_NAME, ..)`); a fired timer is gone. Order: due step,
  then bloons, towers, projectiles by id, then mod id, then name.
- **Inheritance**: a bloon's children copy its data and timers; a tower keeps them through
  upgrades; projectiles a projectile makes (on contact, on expiry, exhaust and the like) copy them.
- **Query** spec: `kind` (`"bloon"`, `"tower"`, `"projectile"`), `limit` (1-256), at most one shape:
  `circle: [x, y, r]` or (bloons) `path: [path, from, to]` along that path; filters: `has` /
  `lacks` (bloons; bits 1 lead, 2 black, 4 white, 8 purple, 16 frozen, 32 camo, 64 fortified,
  128 regrow, 256 MOAB-class), `name` (bloon or tower definition), `tag` (bloons: native or mod
  tag), `status` (bloons or towers with that status: this mod's id, or `mod:id`), `exclude` (a
  reference). Order: nearest first for a circle, otherwise bloons furthest along the track first
  and towers / projectiles by id; ties by id.
- **What a hook sees**: hooks read the game as it is. In `before_damage` (mid-pass) a query sees
  every bloon with health left, the hit one with its health before the hit; bloons popped earlier
  in the pass are gone.
- **`damage`**: `amount` 0-1e9, through the normal damage path (children, cash, hooks); `credit`
  is a tower reference (or 0) that gets the pops. `before_damage` sees the tag as `event.tag`.
- **Cost**: each entity looked up or query candidate examined costs a Wasm script 10 fuel and a
  Rhai script one operation per 16. At most 4096 queued calls per step, shared by all mods (the
  rest are dropped, the same on every player).
- An api 1 script gets errors from these calls (as before they existed) and never `on_timer`.

### Events (`api_version: 2`)

A script gets an event by defining the function (Wasm: exporting it; `rtd6_mod::events` reads the
numbers). An event nobody listens to costs nothing but a bit test.

| Event | When | `ctx.event` | May return |
|---|---|---|---|
| `on_hit` | every landed hit (not immune ones), after `before_damage`, before the damage; once per hit, also when cancelled or 0 | `ref`, `bloon`, `damage` (what it will take, 0 if cancelled), `status_only` (effects only), `tag`, `source` | nothing |
| `before_leak` | a bloon is about to cost lives | `ref`, `bloon`, `lives`, `path` | `#{lives: n}` (0 or more), `#{cancel: true}` (no lives, no leak damage) |
| `on_bloon_spawn` | a bloon was made this step, children included | `ref`, `id`, `layer`, `bloon`, `x`, `y`, `path` | commands |
| `on_bloon_layer` | the same bloon (id) changed: degraded into its first child, or regrew | `ref`, `id`, `layer`, `from_layer`, `bloon`, `from_bloon`, `path` | commands |
| `on_bloon_gone` | popped, leaked or removed (sandbox clear) | `ref`, `id`, `layer`, `bloon`, `x`, `y`, `reason`, `source` (popped only), `path` | commands |
| `on_projectile_spawn` | a projectile was made this step | `ref`, `id`, `x`, `y`, `source` (if still there) | commands |
| `on_projectile_end` | a projectile left the game | `ref`, `id`, `reason` (`pierce`, `expired`, `removed`) | commands |

- `on_hit` and `before_leak` run where they happen (mid-step, like `before_damage`); `set`
  and `damage` calls from them are queued. The lifecycle events are worked out at the end
  of each step and run then, in order: bloon events as they happened (a spawn before anything else
  about that bloon), spawns of bloons still listed (by id), projectile spawns (by id), projectile
  ends. Each bloon gets one spawn and at most one gone; each projectile one spawn and one end,
  whatever removed it.
- Hit hooks (`before_damage`, `on_hit`, `before_fire`, `before_leak`) return no commands (a
  command list from one disables the script). To spawn bloons or effects (`spawn`,
  `spawn_effect`) or pay cash because of a hit, note it (script state, `set_data` or a 1-tick
  `timer`) and send the commands from `on_tick`, `on_timer` or a lifecycle event: they apply at
  the next tick boundary, never mid-pass. Visual calls (`show`, `float_text`) from a hit hook
  show at once.
- **Source** (`ctx.event.source`; Wasm `events::cause()`, `attacker()`, `tower()`, `projectile()`,
  `tiers()`, `paragon()`): `attacker` (the tower that made the attack, a sub-tower itself),
  `tower` (the tower credited), `definition`, `tiers`, `paragon`, `cause` (`attack`, `ability`,
  `damage_over_time`, `status`, `mod`), `projectile`, `player` (the credited tower's owner, -1
  without a tower; Wasm `events::source_player()`). It is taken when the attack or effect is
  made, so a damage-over-time tick from a sold tower still names it. A mod's `damage` has cause
  `mod` (`tower` its credit); a power's damage `ability` with no tower. `before_damage` gets it too.
  Known gap: projectiles made by a projectile outside a hit (on expiry, exhaust, contact children
  spawned after the pass) take their tower's source with cause `attack`, also for an ability's.
- **Leaks**: a leak goes `before_leak` (change the lives it costs, or cancel it), then the game's
  own Mana Shield (Monkey Knowledge; scripts can't change it), then lives. A leak the Mana Shield
  holds costs no lives but is still leak damage; one `before_leak` cancels is not.
- Fuel: when a step's budget is nearly spent, these events are skipped for the rest of it (the
  same on every player), never queued.
- Example: `tools/mod_examples/leak-insurance/` (pops bank points that a leak spends before lives,
  a leak costs at most 10 lives and pays $25).

### Statuses (`api_version: 2`)

A status is declared in the manifest and tracked by the game: no script runs to count it down or
deal its damage. Python: `mod.status("poison", on="bloon", duration=5.0, ...)`.

```json
"statuses": [{
  "id": "poison", "on": "bloon",
  "duration": 5.0, "max_stacks": 8, "reapply": "add_refresh",
  "tick": 1.0, "tick_damage_per_stack": 1,
  "inherit": true, "immune": ["lead"],
  "modify": { "speed": 0.9 }
}]
```

- `id` 1-32 of `a-z 0-9 _ -`; `on` `bloon` or `tower`; `duration` seconds (above 0, at most 3600)
  when `apply` gives none; `max_stacks` 1-1000 (default 1); `tick` seconds between ticks (0 none,
  else 1/60-3600); `tick_damage_per_stack` (bloons, 0-1,000,000) damage per tick x stacks;
  `inherit` (bloons) children get it; `immune` (bloons) `lead`, `black`, `white`, `purple`,
  `frozen`, `camo`, `fortified`, `regrow`, `moab` never take it. At most 32 per mod.
- **Reapply** (the status is already on): `refresh` (default: stacks the larger, time left the new
  duration), `add_refresh` (stacks added up to `max_stacks`, time left the new duration),
  `longest` (stacks the larger, time left the longer), `ignore` (nothing changes). A reapply
  takes the new source and never moves the next tick.
- **Per stack**: `modify` applies once however many stacks, unless the status has
  `"per_stack": true` (bloons and towers). Then n stacks make each multiplier m^n (compounding:
  `speed` 0.9 at 3 stacks is 0.729) and `damage_taken_add` add x n, each result held to the range
  one declared value may have (below). It follows the stacks at every `apply`.
- **Bloon modifiers** while it is on (several statuses multiply):
  `speed` (x, 0-10, like a slow), `damage_taken_add` then `damage_taken_mult` (every hit that does
  damage: (damage + add) x mult, rounded, at least 0; before `before_damage`, so scripts see it).
- **Tower modifiers** (multipliers, after the tower's native buffs, several statuses
  multiply): `range` (0.01-10: the tower's and its attacks' ranges), `rate` (0.01-100: every
  weapon's cooldown, below 1 is faster; still at least the model's minimum), `damage` and `pierce`
  (0-100: every projectile its attacks fire, abilities' too, with their sub-projectiles, and the
  projectiles its bloon effects emit). Not changed: damage-over-time effect ticks, sub-towers and
  pets (they are towers of their own: give them the status), powers, cash. Without a status the
  native values are exactly as before.

| Rhai | Wasm (`status::`) | Takes effect |
|---|---|---|
| `apply(r, "poison", stacks)` / `apply(r, id, stacks, seconds, source)` -> status | `apply(r, id, stacks, secs, source)` | now |
| `remove(r, "poison")` -> status | `remove(r, id)` | now |
| `status(r, "poison")` -> `#{stacks, time, source}` or `()` | `stacks`, `time_left`, `source` -> `Option` | read now |

- `id` is this mod's status; `"othermod:poison"` reads another mod's (`status`, queries), which
  can't be applied or removed. `stacks` 1-1000 (more than `max_stacks` is capped); `seconds` 0
  (the declared duration) to 3600; `source` a tower reference (or 0): the tower credited with its
  damage. Status 0 done, 1 gone, 2 refused (unknown or another mod's id, wrong kind, values out of
  range), 3 immune, 4 full (16 of this mod's statuses on the entity).
- **Ticks and ends** happen at the start of a step (after timers, before `on_tick`), in the order
  due step, then bloons, towers by id, then mod id, then status id; a tick due when it ends comes
  first. A tick deals its damage through the normal damage path (hooks, children, cash) with
  source cause `status`, `event.tag` `"mod:id"` and the pops credited to its tower, then the mod's
  `on_status_tick(ctx)` runs if it has one. When it ends, `on_status_end(ctx)`: reason `expired`,
  or `removed` (by `remove`; at the next step's start). `ctx.event`: `ref`, `kind`, `id`, `status`
  (without the mod), `stacks`, `source` (tower reference or 0), `damage` (ticks), `reason`
  (ends). Only the status's mod gets them (every script of it). A popped bloon's or sold tower's
  statuses go with it, without events.
- **Inheritance**: a bloon's children (the first one too) keep its statuses with `inherit` that
  they aren't immune to, with the time left and the next tick; the others are gone. A tower keeps
  its statuses through upgrades.
- Statuses are in the co-op checksum. Examples: `tools/mod_examples/stacking-poison/` (every tower
  hit adds a stack, up to 5; 1 damage per stack every 0.5 s, credited to the tower),
  `tools/mod_examples/war-drums/` (a tower aura: towers within 60 of a Monkey Village get range
  x 1.25, cooldown x 0.75, damage and pierce x 2).

### Visuals (`api_version: 2`)

What a mod shows on bloons and towers (and, as a tint, projectiles). Presentation only: it never changes the game, is not in
the co-op checksum and draws no random numbers.

- **A status's `visual`**, drawn while it is on: `tint` (`#rrggbb`, multiplies the bloon's or
  tower's colours), `icon` (above it), `bar` (`"stacks"` of `max_stacks`, or `"time"` left of the
  declared `duration`), `color` (the bar's and effect's), `effect` (`"ring"`, a pulsing circle, or
  `"sparkle"`, orbiting dots).
- **Icons** are your own PNGs, listed in the manifest: `"icons": ["icons/poison.png"]` for
  `assets/icons/poison.png` (at most 32, each at most 256 x 256 and 256 KiB; the mod's folder is
  named after its id). Python: `mod.icon_file("icons/poison.png", source=...)`. A mod with a
  missing or unreadable icon does not load; co-op sends them with the mod's art.

| Rhai | Wasm (`visual::`) |
|---|---|
| `show(r, #{tint, icon, bar, color, effect, seconds})` -> status | `Look::new().tint(0x80ff80).bar(0.5).seconds(2.0).show(r)` |
| `hide(r)` -> status | `hide(r)` |
| `float_text(r, "text", "#ff4040")` -> status | `float_text(r, "text", 0xff4040)` |

Wasm: prefer the presentation module's `frame::show` / `hide` / `float_text` (local, no lockstep
delay); Rhai scripts and a status's `visual` stay as they are. `spawn_effect`, `prop` and `remove_prop`
are sim commands (in lockstep, in the game's state); the presentation module has its own for this machine only:
`frame::spawn_effect(pos, fx, scale)`, `frame::prop(id, asset, pos)` (then `.rot`, `.scale`, `.anim`, `.visible`,
`.send()`) and `frame::remove_prop(id)`, in Rhai `spawn_effect(x, z, fx, scale)`, `prop(id, asset, x, y, z, rot,
scale, anim, visible)` and `remove_prop(id)`. A presentation module's props are its own (no collision with the
sim's, gone when it stops), count with the sim's toward the 256 cap, and the effects never touch `place_fx`.

`show` replaces this mod's look on a bloon, tower or projectile; `bar` is a fill of 0-1,
`seconds` 0 (or none) lasts until `hide` or the entity is gone. `float_text` (at most 48
characters; projectiles too) rises from where the entity is, for a second. Status 0 done, 1 gone,
2 refused. A bloon's first child keeps its parent's look (as its reference does); statuses'
visuals follow the statuses. Several at once: tints are averaged, up to 4 icons and 3 bars. There
is no cap a script can see: 4096 looks and 128 texts at once are shared equally by the loaded
mods (one mod alone has all of them; two, 2048 and 64 each). Past its share, a mod's new looks
are not kept (it can still change or hide those it has) and its new text replaces its oldest;
other mods' are never pushed out.

**Projectiles** take only `tint` (and `seconds`): `icon`, `bar`, `color` or `effect` on one is
refused (status 2). The tint is for that projectile alone and ends with it. What it makes (splits,
emissions, explosions) does not inherit it; tint those in `on_projectile_spawn`. Sprites and
models are tinted. Not tinted: particle effects (trails, glows, and projectiles drawn only by
particles), model parts with the game's own effect shaders, model outlines, lightning bolts, beams
and orbiting glaives (the last two are not projectiles a script can refer to).

### Projectiles (`api_version: 2`)

Scripts can put projectiles on the map: road spikes, glue, mines, an explosion, a custom bolt.
Each comes from a template in the manifest, which starts from a native projectile and may change
its fields:

```json
"projectiles": [
  {"name": "spikes", "from": "RoadSpikes", "projectile": {"pierce": 5}},
  {"name": "bomb",
   "from": "/tower_tiers/BombShooter/tiers/000/attacks/0/weapons/0/projectile/on_contact/0/projectile"}
]
```

- `from`: a Power's projectile (`RoadSpikes`, `GlueTrap`, `MoabMine`, `CamoTrap`, `CashDrop`) or a
  JSON pointer to any projectile under `/tower_tiers/`, `/heroes/` or `/power_projectiles/` (after
  your mod's own content edits). `projectile`: fields merged into it; each must already exist on
  it (a misspelt one is an error), and the result must still be a valid projectile. At most 64
  templates. Python: `mod.spawn_template("spikes", "RoadSpikes", pierce=5)`. A template can't be a
  whole projectile written from scratch: projectiles have over a hundred fields, so one is always
  derived from the game's own.
- **Spawn**: Rhai `spawn_projectile(name, x, y, dir)` or `spawn_projectile(name, x, y, dir,
  tower_ref)`; Wasm `projectile::spawn(name, x, y, dir)` / `spawn_for(.., owner)`. `dir` is in
  radians (as `before_fire`'s direction); the position is any map point (|x|, |y| <= 2000; the
  map is about 300 x 235 around 0, 0). Only your own mod's templates (`name` or `<mod id>:name`).
  Pops are credited to the tower given, or to no one; the source's cause is `mod`, also for what
  the projectile makes (explosions, children).
- **Returns** the projectile's reference, or 0 if refused (unknown template, bad position or
  owner, the caps below, or a hit hook). It is made right after the hook's event has run (before
  anything else happens in the game), so the reference is exact and usable at once: in the same
  hook `set`, `set_data`, `timer`, `show` and `float_text` on it work (they apply as it is made),
  and `get` answers `projectile.id`, `owner`, `x`, `y` (the other fields from the next hook).
  To test that it exists in that hook, read `projectile.id`: `projectile.pierce` and the rest read
  nothing until then.
- **Hiding a template's art**: a projectile that doesn't move (speed 0, not instant) and has no
  display (none or `""`) is drawn as a burst, an expanding disc at its spawn point (the game's
  stand-in for stationary area hits). So clearing a template's sprites alone, e.g. RoadSpikes with
  `pierce_sprites: []`, flashes a disc on every spawn. Also set `"display": "#empty"`, the game's
  empty placeholder: it draws nothing and no burst. Python:
  `mod.spawn_template("spikes", "RoadSpikes", pierce=10, pierce_sprites=[], display="#empty")`.
- **Not from hit hooks** (`before_damage`, `on_hit`, `before_fire`, `before_leak`): they run in
  the middle of the game's pass, where nothing can be made, so they return 0. Note the hit (script
  state or a 1-tick `timer`) and spawn from `on_timer`, `on_tick` or a lifecycle event.
- A mod's spawn does not go through `before_fire` (no script can cancel it or change its count).
  It is a normal projectile afterwards: `on_projectile_spawn` (next end of step), `on_projectile_end`,
  its children and timers.
- **Caps**, all mods together, the same on every player: 64 spawns per step and 512 mod-spawned
  projectiles alive; beyond them the call returns 0. Spawns are part of the game state (co-op
  checksum) like any projectile.
- Example: `tools/mod_examples/trap-bloons/` (a Spike Bloon leaves road spikes where it pops, a
  Bomb Bloon explodes like a bomb; both join rounds 3 to 8).

### Input (`api_version: 2`)

Export `on_key` and / or `on_mouse` to get the players' keyboard and mouse during a match.
Scripts change the game, so the events go through the player action path: every player's copy of
the script gets every player's events, in the same order, at the same step, stamped with the
player (co-op replays carry them).

```json
"input": {"claim_keys": ["B"], "claim_mouse": ["right"], "mouse_move": true}
```

- `ctx.event` (Rhai; Wasm `rtd6_mod::input`, or `num` / `event_text` with the `fields::id` numbers):
  `player` (co-op slot, 0 alone), `action` (`down` / `up` / `repeat` for keys; `down` / `up` /
  `move` / `wheel` for the mouse), `key` and `code` (`on_key`), `button` (`left` / `right` /
  `middle`; empty for move and wheel), `shift` / `ctrl` / `alt` / `meta` and `mods` (bits 1, 2,
  4, 8), `x` / `y` (map position; 0, 0 when not over the map), `over_map` (false over the HUD),
  `screen_x` / `screen_y` (window pixels), `wheel_x` / `wheel_y`, `dropped`. Wasm `num` ids 173-183
  and `KEY_*` / `INPUT_*` / `MOUSE_*` / `MOD_*` constants: `tools/modsdk-rs/src/abi.rs`.
- Keys: a fixed table of physical keys named for a US layout (`renderer/src/mod_input.rs`, `KEYS`):
  `A`-`Z` 1-26, `0`-`9` 30-39, `F1`-`F12` 41-52, `Space` `Enter` `Tab` `Backspace` `Escape`
  `Insert` `Delete` `Home` `End` `PageUp` `PageDown` 60-70, `Up` `Down` `Left` `Right` 71-74,
  `Minus` `Equal` `Comma` `Period` `Slash` `Semicolon` `Apostrophe` `LeftBracket` `RightBracket`
  `Backslash` `Grave` 80-90, `Num0`-`Num9` 100-109, `NumEnter` 110, `LeftShift` `RightShift`
  `LeftCtrl` `RightCtrl` `LeftAlt` `RightAlt` `LeftMeta` `RightMeta` 120-127. Others aren't
  delivered; no extra mouse buttons (the window layer reports none).
- **`key_held(code)`** (Wasm `frame::key_held`, in a presentation module): the keys this machine holds
  now, for cosmetic input only. It reads the 75 non-reserved keys, claimed or not (the 18 reserved
  ones read as not held), and nothing while a menu is open, the window is unfocused or the game is
  over. It takes nothing from the game: an unclaimed key still triggers the game's own hotkey.
- **Batches**: a player's events since their last send (co-op: at most every 0.1 s; single
  player: each rendered frame) reach the hooks at the next step boundary: key and button events in
  order, then one `move` (the last position), then one `wheel` (summed). At most 16 key and 16
  button events per batch; more are dropped and counted in `dropped`. Moves go only to mods with
  `mouse_move: true`. Each event is one hook call (Wasm fuel or Rhai budget, as any hook).
- **Claims**: the hook runs a step later, so it can't stop the game's own handling; claim the key
  or button instead (`claim_keys`, at most 16; `claim_mouse`: `right`, `middle`). The game then
  ignores it during a match (a mouse button only over the map), and its events go only to your
  mod. Never claimable: `Escape`, `Enter`, `NumEnter`, `F1`-`F6`, `F11`, the modifier keys, the
  left button; a player's own pause key still pauses. Two mods claiming one key: the one higher in
  the Mods list has it, and the other's card shows an input conflict.
- Only while the window has focus, in a match, with no menu, popup or text field open. No text
  input stream, no clipboard. Without a listening script nothing is captured.
- Python: `mod.input(claim_keys=["B"], mouse_move=True)`. Example: `tools/mod_examples/spike-drop/`
  (B drops road spikes under the mouse, once a second per player; Rust and Rhai twins).
- Moves also carry `dx` / `dy` (the pointer's movement since the last move, logical pixels; raw
  while the pointer is locked: "Camera" below), and every input event `look_yaw` / `look_pitch`
  (the player's camera look). Wasm `num` 184-187, SDK `input::dx()` / `dy()` / `look_yaw()` /
  `look_pitch()`.

### Camera (`api_version: 2`)

A script can show the world from its own camera (never part of the game state, so each co-op
player can have their own). A Wasm script with a presentation module should set it there
(`frame::camera`, `eye`, `camera_reset`, `pointer_lock`: local to the machine, no lockstep, and
while set it replaces the sim camera for that player; see "Presentation layer"). The commands
below, Rhai `#{op: ...}` or Wasm `command` (SDK `rtd6_mod::camera`), run once per step in lockstep:
use them for a camera shared by every player (`player` left out):

```rhai
[#{op: "camera", eye: [0, 60, -150], yaw: 0, pitch: -30, fov: 70, blend_ticks: 30}]
```

- `camera`: `eye` (required) `[x, height, y]`: the map position (the `x` / `y` of every other mod
  position) and the height above the ground (Unity's x, y up, z). `yaw` degrees: 0 looks toward
  +y (up the screen in the normal view), 90 toward +x; `pitch` degrees, positive looks up. The
  forward vector is (sin yaw cos pitch, sin pitch, cos yaw cos pitch). Absent yaw / pitch keep the
  view's current ones. `fov` 60 (vertical, 20-120), `near` 1, `far` 5000, `player` (a co-op slot;
  absent: everyone), `blend_ticks` 1 (steps from the current view to this one; 0 snaps; one
  command a step with 1 is smooth, a step behind), `mode` `"fixed"` or `"look"`, `sensitivity`
  0.15 degrees a pixel, `pitch_min` / `pitch_max` -89 / 89. The eye is kept within 1000 of the
  map's centre and -100 to 2000 high, other numbers clamped; NaN / infinity or a player past 3
  is an invalid command (the script is disabled).
- `hero_xp {tower, amount}`: gives hero `tower` xp as the game does (its `xp_scale`, Monkey
  Knowledge's bonus and `tower.hero.xp_rate` apply) and levels it up with the level-up's effects
  (abilities, sounds). Not a hero, or gone: nothing. Hero numbers: `tower.tier.top` (level),
  `tower.hero.xp`, `next_xp`, `max_level`, `xp_scale`, `xp_rate` (writable: 0-100, x every gain);
  abilities: `tower.abilities` and the `ability(tower, index)` helper; a level's cost:
  `hero_level_xp(tower, level)`.
- `upgrade_tower {tower, path, player}`: buys a tower's next upgrade on `path` (0 top, 1 middle,
  2 bottom; a hero's next level: 0) as the player would: their cash and discounts, the tower's
  crosspath rule. `player`: from that player's wallet, and only their own tower; without it the
  acting player's, as a bought upgrade. Refused (nothing happens) when it can't be bought; the
  `next_upgrade(tower, path)` helper gives the cost, or nothing. `before_upgrade` isn't asked
  (the mod chose it); `on_tower_upgraded` comes after the command's batch.
- `fuse_towers {base, absorb, player}`: `base` absorbs `absorb` ("Tower fusion" below); `player`: only
  that player's own towers. Refused (nothing happens) when they can't be; `fusion_preview` says so.
- Crosspath fields (writable, a tower's own rule over its definition's): `tower.crosspath.paths`
  (1-3), `tower.crosspath.high` (0-3), `tower.crosspath.above` (0-5). A combination also needs a
  state, so outside a `crosspath` edit's tower they can only make the rule stricter. A hero keeps
  its rule (writes to it are ignored).
- `camera_reset {player}`: the normal camera again (also when the script is disabled or a match
  starts). While a mod camera is active the pause menu has a **Reset camera** button (the normal
  view until the script's next `camera`).
- **Look mode** (`mode: "look"`): the game turns the view by the mouse every frame (right turns
  right, up looks up), at any game speed, paused too; not while a menu, popup or text field is
  open. A `camera` with `yaw` / `pitch` snaps the look; leave them out to move only the eye. The
  look comes back as input (with the player's input batch, like key events: single player each
  frame, co-op at most every 0.1 s; applied before that batch's events): `on_key` / `on_mouse`
  `ctx.event.look_yaw` / `look_pitch` (the event's player's); `on_tick` `ctx.event.looks`
  (`[yaw, pitch]` per co-op slot) and `look_yaw` / `look_pitch` (slot 0's: single player, the
  player), once any player has sent a look (before that `on_tick`'s event is empty). SDK
  `input::look_yaw()`, `look_pitch()`, `look(player)`.
- `pointer_lock {on, player}`: grabs and hides the mouse in the match; moves carry raw `dx` / `dy`
  and clicks land at the map view's centre. Let go whenever a menu, popup, text field or modal
  UI opens or the window loses focus (taken again after); **Escape always lets it go**, until the
  script sends `on: true` again. macOS hides the cursor and detaches it from the mouse; Windows
  clips it to the window and reads raw input; X11 grabs the pointer (XInput2 raw motion);
  Wayland locks it with the compositor's pointer-constraints and relative-pointer protocols (a
  compositor without them gives no raw movement while locked).
- While a camera is active the world is drawn from it in perspective; bloon and pop sprites face
  it, projectile sprites turn about their direction toward it, MOABs and props stand on their
  real spot; clicks, tower placement, range circles and the input events' map positions follow
  it (a click on the sky is not on the map). The HUD is unchanged.
- Example: `tools/mod_examples/orbit-camera/` (C: an orbit, then a mouse look with the pointer
  locked, then the normal view, per co-op player; Rust and Rhai twins).

### Roaming matches (`api_version: 2`)

For modes where the towers walk about and the bloons come after them. `tools/mod_examples/` has one.

- **`swarm {towers, on, touch, speed, spacing, push, wrap, slowest, fastest}`**: from now on bloons leave the track and
  walk to the nearest of `towers` (ids, the leader first; at most 64), keeping apart (`spacing` times
  their radii). One that touches a tower (`touch` more units than the two radii) leaks there and then:
  `before_leak` decides what it costs. A MOAB-class one rams instead: it costs what `before_leak` says,
  bounces `push` units back and stays, at most every 45 steps. Slows, stuns, freezes, wind and
  knockback work as on a track (back means away from the towers). A bloon further than `wrap` units
  from the leader comes in again on the other side (0: never). `speed` multiplies how fast they are, and
  `slowest` and `fastest` (units a second, before slows; 0: no limit) keep it within reach of who walks. Send it again whenever the team changes.
  `on: false` ends it: bloons go on along the track from where they are.
- **The world is as big as you like.** The game plays on one screen, 300 x 232 units, and with a swarm
  on that screen goes along with the leader, in steps of 10 units: collisions, "on the map" and plane
  routes count from its middle, and the stock camera looks at the leader. Map positions stay what they
  are, so props and towers keep their place. A map's ground can reach further than one screen
  (`mod.map(..., model=...)`); past it, draw with props (at most 256 at a time: move them along).
- **The map's track has to wind over the whole screen**, because towers find bloons by the track near
  them: rows 12 units apart from (-150, -114) to (150, 114), entered from about 300 units outside
  so that a push back has room. The track goes along with the screen too. Nobody sees it.
- **`spawn_at {name, pos, camo, regrow, fortified}`**: one bloon at a map point, now. A variant the
  bloon doesn't have is left out, as in the sandbox. The round ends without it, so rounds go on
  while bloons roam: give a mode a round set whose rounds are one bloon after 40 seconds, say, and
  send **`start_round {}`** (the play button; nothing while a round is on). Farms, end of round
  effects and the last round's Victory then work as ever.
- **`summon {tower, pos, player}`**: a tower for nothing, wherever that is. `on_tower_placed` follows.
- **`move_tower {tower, pos, face}`**: at once, so a little every step makes it walk. `face`: it turns
  the way it goes, unless it attacked in the last half second. A hop is two looks: `show(r, #{lift: 6.0,
  squash: 1.15, seconds: 0.1})` lifts a tower off its shadow and stretches it (`squash` under 1: flat).
- **`use_abilities {tower}`**: every ability of the tower that's ready and needs no target picked.
- With a swarm on, bananas and crates go to the leader as it walks past, as they do to the mouse.
- With a swarm on, the match isn't saved as rounds end: a save doesn't hold what a script knows.
- **`freeze {on}`**: nothing in the match moves, for a choice the player should take their time over.
  Scripts still get buttons (`actions`), keys, the mouse and map picks, but no `on_tick`, so end it
  from one of those.
- **`stick_keys`** in the manifest's `input`: four of `claim_keys`, up, left, down and right, that a
  controller's left stick holds during a match. While one of the mod's `modal` widgets is up, the
  stick and the D-pad go from button to button in it.
- **The game's own names and pictures** in a widget: in a text, `{name:DartMonkey}`,
  `{about:DartMonkey}`, `{name:DartMonkey:0:3}` (its upgrade on path 0-2, tier 1-5), `{about:...}` of
  the same, `{name:DartMonkey:paragon}`; as an Image's whole `sprite`, `{icon:DartMonkey}` (as in the
  shop), `{icon:DartMonkey:0:3}`, `{icon:DartMonkey:3-2-0}` (its portrait at those tiers),
  `{icon:DartMonkey:paragon}`. The HUD fills them in; what doesn't exist is left out.

### Shaders (`api_version: 2`)

A mod can change how the game world is drawn with a small GLSL function. The game keeps its own
shader programs and calls your function where they produce a colour; you return the colour to draw.

```json
"shaders": {
  "about": "Tints the game's sprites warm and darkens them towards the edges of the map.",
  "targets": { "sprites": { "fragment": "shaders/tint.glsl" } }
}
```

`assets/shaders/tint.glsl`:

```glsl
vec4 rtd6_fragment(vec4 stock) {
    vec3 warm = stock.rgb * vec3(1.10, 0.96, 0.82);
    float edge = length(rtd6_world.xz / vec2(150.0, 115.0));
    return vec4(warm * (1.0 - 0.4 * smoothstep(0.45, 1.1, edge)), stock.a);
}
```

- **Targets** (a target is a role: every draw path of it gets the hook):

  | Target | Draws | Inputs besides `stock`, `Texture` |
  |---|---|---|
  | `sprites` | bloons, projectiles, effect sprites, beams, the map's transparent parts | `rtd6_uv`, `rtd6_color`, `rtd6_world`; `RTD6_ADDITIVE` 0/1 |
  | `particles` | particle effects and their mesh parts | `rtd6_uv`, `rtd6_color`, `rtd6_tint`, `rtd6_world`; `RTD6_BLEND` 0 alpha / 1 add / 2 premultiplied, `RTD6_PARTICLE_ADD`, `RTD6_PARTICLE_MESH` |
  | `map` | the map's solid parts (streamed and cached) | `rtd6_uv`, `rtd6_color`, `rtd6_world` |
  | `models` | towers, heroes, MOAB-class bloons (both draw paths) | `rtd6_uv`, `rtd6_color`, `rtd6_normal` |
  | `post` | the finished world view, before the HUD (drawn offscreen while on, without MSAA) | `rtd6_uv`, `rtd6_texel` (1 / its size) |

  `stock` is what the game would draw; `rtd6_color` is the vertex tint (already in `stock`);
  `rtd6_world` the pixel's map position (x, height, z; the map is about 300 x 235 around 0, 0).
  Mods supply fragment hooks only (a manifest `"vertex"` entry is refused). `RTD6_API` is 1;
  `discard` is allowed. Outlines, the game's effect-material shaders, text, the HUD and every menu
  are never changed by a mod.
- **GLSL ES 1.00** function bodies (the game adds `#version` and precision). The game checks every
  file when a match loads and refuses: `#version`, `#extension`, `#include`, `#pragma`, `#line`;
  `uniform` / `attribute` / `varying` declarations; `while` and `do` loops; `texture2DLod`,
  `texture2DProj*`, `dFdx`, `dFdy`, `fwidth`; `gl_` names other than `gl_FragCoord`,
  `gl_FrontFacing`, `gl_PointCoord`; names starting with `_`; `rtd6_` names you declare (other than
  `rtd6_fragment`) or that the target doesn't have; `for` loops other than
  `for (int i = A; i < B; i++)` with constant bounds (at most 64 iterations, 256 for a nest, index
  not changed inside); more than 64 texture lookups (a loop body counts once per iteration).
  `#define` and `#if` work; macros are expanded before the check. `#define` / `#undef` inside an
  `#if` block and `#` anywhere but the start of a line (`##` pasting) are refused: the check has to
  read the same code the driver compiles.
- **Files:** `<folder>/<file>.glsl` under `assets/`, UTF-8; at most 16 KiB per hook, 64 KiB for
  all of a mod's shaders. They count in the mod's 10 MiB and travel
  to co-op players with the rest of `assets/`. The mod's folder is named after its id. A bad manifest
  entry, a missing file or a file over its size stops the mod loading (like a bad icon).
- **On with the mod; the player can turn them off:** a mod's shaders draw while the mod is on.
  Its list entry carries a "Shaders" tag ("Shaders off" when they are off), and its page in the
  Mods screen has a "Use its shaders" switch (the player's own choice, kept by mod id, also across
  new versions of the mod). That switch is the only control. In co-op each player decides for
  themselves; a player who turned them off draws the game's own shaders.
- **When a hook fails** (the check above, or the graphics driver's compiler): that target draws
  the game's own shader and the match carries on. The reason goes to the log, a message at the top
  of the screen when the match starts ("Glow: sprites shader not used. See Mods for details."), a red
  line on the mod's list entry and its page in the Mods screen ("SHADER PROBLEM": `sprites shader
  not used: shaders/tint.glsl:12: while loops are not allowed`, or `graphics driver: ...` with the
  line in your file). The source rules are checked on the Mods screen too, before any match.
- **Too slow:** if 15 frames in a row take over 200 ms, mostly waiting for the GPU, while a mod
  shader draws, that mod's "Use its shaders" switch is turned off at once (the match goes on with
  the others, no restart) and a dialog names it, offering **Disable all mod shaders** (every mod's
  switch off) or **Keep playing**. If the game stops responding altogether, the next launch turns
  every mod's shaders off and says which mod was drawing; the player turns them back on one mod at
  a time on its page.
- **One mod per target:** if two enabled mods change the same target, the first in load order
  keeps it; the other gets a message.
- **Presentation only:** shaders never change the game, its checksum, saves or replays. Other
  co-op players may see something different (their GPU, or their mods' shaders failing).
- Python: `mod.shader_hook("sprites", "shaders/tint.glsl", about="...")`. Example:
  `tools/mod_examples/sprite-tint/` (sprites) and `tools/mod_examples/world-look/` (map, models,
  particles, post), `tools/mod_examples/status-glow/` (data texture, uniform,
  slots, clock; its Rhai script gives the bloons their slots but can't fill the texture, which only
  a presentation module writes, so it needs porting). Spec: `docs/dev/research/mod-shaders.md`.

#### Script data in shaders: data textures, uniforms, slots, the clock

```json
"shaders": {
  "targets": { "sprites": { "fragment": "shaders/glow.glsl" } },
  "data": [{ "name": "glow", "size": [256, 1] }, { "name": "heat", "size": [32, 32], "filter": "linear" }],
  "uniforms": ["Glow"]
}
```

- **Data textures** (at most 4, RGBA8, each side 1-1024, 4096 texels = 16 KiB in all per mod;
  `filter` `nearest` or `linear`). In every hook of the mod: `glow_at(vec2 ij)` (texel; outside:
  0), `glow_slot(float i)` (texel i, row-major), `glow_uv(vec2 uv)` (sampled). **Uniforms** (at
  most 8 vec4s, zero at start): read by name (`Glow.rgb`). Unpack helpers `rtd6_byte`,
  `rtd6_u16(vec2)`, `rtd6_unorm16(vec2)`, `rtd6_s8`, `rtd6_hsv(vec3)`.
- **Writing them: only the script's presentation module does** (`rtd6_present`; see "Presentation
  layer" below; Wasm or Rhai source). Neither the sim module nor a Rhai sim script has shader calls: a
  texture written from a sim hook arrives a lockstep batch late in co-op, which showed as lag.
  Presentation only, never in the checksum or saves; zeroed on every match load. A Rhai
  presentation module has `shader_texel(name, i, r, g, b, a)`, `shader_texels(name, first, blob)`
  and `shader_uniform(name, x, y, z, w)`, which return 0 or 2. Rust, in the presentation module:
  `shader::Data::<N>` (`texel`, `bytes_mut`, `flush("glow")`) and `shader::uniform("Glow", [..])`;
  the only raw import is `shader_id` (`Data::flush` calls it once); texel and uniform writes go
  through the `rtd6_present` block in the module's memory (`tools/modsdk-rs/src/abi.rs`), and the
  host uploads the dirty texel range once per rendered frame. In Rust, `Data::flush` and `shader::uniform` return 0 (done) or 2 (refused: not a data
  texture or uniform of this mod); `Data::texel` and `bytes_mut` return nothing, and an unknown
  name, out-of-range or non-finite entry, or more than 64 KiB written in one frame is skipped
  silently. A texture is one module's: the mod's own presentation module writes it, so
  there is no second writer to conflict with. The sim tells the module what to draw with
  `to_present` / `publish` (its messages arrive after the step that made them).
- **Slots** (`sprites`): `show(r, #{slot: i, seconds: 0.2})` / `Look::new().slot(i)` puts the
  bloon's texel index on its vertices: the hook reads `rtd6_slot` (-1 none) and `rtd6_kind` (1
  bloon, 0 anything else), e.g. `glow_slot(rtd6_slot)`. Only the shader-owning mod's slots count. Prefer the presentation module's `frame::show` for
  it: a sim `show` lands in a lockstep batch after the texels the presentation module writes.
- **The clock** in every hook: `rtd6_clock` (x: tick mod 1800, y: tick div 1800, z: the fraction
  of the next tick, w: game speed, 0 while paused), `rtd6_tick()`, `rtd6_phase(period_ticks)` (0-1,
  without losing precision), `rtd6_real` (seconds since the match loaded, mod 1800, runs while
  paused), `rtd6_screen` (width, height, 1 / width, 1 / height in pixels). It only goes to the GPU:
  nothing reads it back.

### Presentation layer (`api_version: 2`, Rust + Wasm)

A script may have a second, separate Wasm module that runs on **each player's machine every
rendered frame**, outside the lockstep: its *presentation module*. It is for what must not wait
for co-op's batches (a first-person camera, shader data, screen text) and for nothing that
changes the game. It is never in the checksum, a rejoin snapshot or a save, and a trap or an
exhausted frame budget stops only that module.

```python
mod.wasm_script("walk", file="sim.wasm", present="present.wasm")   # api_version=2
```

The module exports one hook, `on_frame(dt: f64)`. It has no `init`: set up on the first frame
(or in a Wasm start function). Build it with `rtd6_mod` like the sim module; it may import **only**
the `rtd6_present` calls below, and the sim module may import none of them (the other module's
imports are refused when it loads, naming the import). Limits: 1 MiB file, 8 MiB memory, 200,000
fuel a frame.

**Rhai instead of Wasm.** The presentation module may also be Rhai source: a `.rhai` file defining
`on_frame(dt)` (`present="present.rhai"`; the sim module is still Wasm). It runs in its own engine with
only the presentation calls (no `set`, `damage`, `apply`...), `this` keeps its state between frames,
and the budget is 5,000 operations a frame (32 KiB of source). About 8 to 10 times slower than Wasm:
a 33-call frame is about 9 microseconds, 0.05% of a 60 fps frame. The calls: `frame(field)`,
`key_held(code)`, `published()` / `recv()` (a blob, or `()`), `send(blob)`, `get`, `status`, `query`,
the helpers (`players()`, `query_bloons_near`...), `show`, `hide`, `float_text`, `overlay_text(x, y,
text, rgb, size)`, `camera(x, y, z, yaw, pitch, fov, look)` (`()` keeps the current yaw or pitch),
`camera_reset()`, `pointer_lock(on)`, `eye(x, y, z)`, and the shader data by declared name:
`shader_texel(name, index, r, g, b, a)`, `shader_texels(name, first, blob)`,
`shader_uniform(name, x, y, z, w)`.

**What it can use: anything that does not change the game.** (The test: is it in the co-op
checksum, a rejoin snapshot, or something the sim reads back? Then it is the sim module's.)

The module talks to the game through a **block in its own memory** (`rtd6_present()`, exported by the
SDK): before `on_frame` the host writes the frame, the keys, the published buffer and the sim's messages
there; after it the host takes what the module wrote there. So nearly everything below is a few loads
and stores in the module, with **no host call** (a call costs 40 to 260 instructions' worth of time; a
frame of 33 per-item calls measured 1,230 ns; the same frame through the block about 780 ns with the
host's side of it counted, 100 ns of that the floor of running an idle module). Only reading the game is
still a call.

| Calls | What | Cost in the module |
|---|---|---|
| `frame::dt / time / look / slot / steps_per_second / screen / published_tick`, `key_held(code)` | this frame, this machine's clock, live keys and look | a load each |
| `frame::published_bytes()` / `published(&mut buf)` | the sim's last `publish`, copied in only when it changes | a load (in place) |
| `frame::messages()` / `recv(&mut buf)` | the sim's `to_present` messages since the last frame, in place | a load each |
| `frame::send(bytes)` / `send_with(n, \|buf\| ...)` | messages for the sim (below) | reserve, write in place, commit: about a dozen instructions |
| `frame::overlay_text(x, y, text, rgb, size)` | screen text this frame (64 a frame) | a record in the command array |
| `frame::show`, `hide`, `float_text` | looks and floating text on entities (see "Visuals"); fire and forget | a record |
| `frame::camera`, `eye` | this machine's camera, latest call wins; while set it replaces the sim module's for this player (see "Camera") | its stores |
| `frame::camera_reset`, `pointer_lock` | end the camera, grab the pointer | a record |
| `shader::Data::texel / flush`, `shader::uniform` | the mod's shader data: **written only here**, in place; the host copies the dirty texel range after the frame (see "Shaders") | a store a texel, the range in about ten stores |
| `frame::field`, `entity_get`, `status_stacks`, `status_time_left`, `query`, `query_rows`, `helper` | read the game as this machine has it between steps (the sim's calls of those names, read only) | **a host call** (10 to 30 ns; prefer one `query_rows` to many `entity_get`s, and the sim module's `publish` to either) |

The module's buffers are fixed: the published buffer 16 KiB, the inbox 8 KiB, 16 messages of 256 bytes,
16 KiB of commands a frame (`FULL` past that). The host checks every pointer, length and count in the
block each frame; a block that lies about itself (a length past its buffer, an unknown command) stops
the module like a trap. `shader_id` is the one other import, for setup (`Data::flush(name)` calls it once).

What it reads is not what the sim agrees on (another player's machine may be a step ahead), so
nothing it reads may decide anything: anything the game should do goes to the sim module as a
message. Entity writes, commands, timers, statuses, damage and spawns stay the sim module's.

**Messages between the two modules.** There is no direct call: both directions wait for a step,
and in co-op for the players' input to reconcile.
- *Presentation to sim:* `frame::send(bytes)` (at most 256 bytes, 16 per batch; `FULL` past that,
  counted as dropped; `frame::dropped()` says how many of the last frame's the batch had no room for). The bytes go out with this player's next input batch, and every player's sim
  module gets them in order, at the same step, in `on_message` (`present::message(&mut buf)`, the
  sender `input::player()`). They are untrusted: check everything. Sent messages are in
  `Action::ModInput` (co-op protocol 31).
- *Sim to presentation:* `present::publish(bytes)` (the latest buffer, at most 16 KiB; read with
  `frame::published`) and `present::to_present(bytes)` (a queue: at most 1 KiB each, 16 per hook
  call, the last 256 kept). The module reads the queue with `frame::recv(&mut buf)` on a frame after
  the step that made it, never inside it.

**Shader data has one writer.** Data textures and uniforms are written by the presentation module
only; the sim module and Rhai have no `shader_*` calls (a write from a sim hook arrives a batch late
in co-op). Shader hooks (`shaders.targets`), `shader_data` / `shader_uniform` declarations and the
`slot` of a look work as before; a Rhai mod can still declare and read a texture in its GLSL, but
cannot fill it.

Examples: `tools/mod_examples/first-person/` (Minecraft style: the sim owns the blocks, the
presentation module the eye, the players' bodies (props: the other players', and yours only in the game's own camera), hotbar text, the glass shader's view, a frame on the block in sight (`prop`) and place / break effects (`spawn_effect`), both this machine only; `first-person-rhai` has a Rhai
presentation module), `tools/mod_examples/status-glow/` (shader data from a presentation module),
`tools/mod_examples/leak-insurance/` (screen text), and `tools/mod_examples/predict-walk/` (a sim module, a presentation module and a shared crate
for the movement both must agree on). `status-glow-rhai`, `leak-insurance-rhai` and `predict-walk-rhai` are the same three written entirely in Rhai (sim script and presentation module, no Rust build). Design notes: `docs/dev/research/mod-presentation-layer.md`.

Example: `tools/mod_examples/first-person/` (a Minecraft-style first person: a sim module, a presentation
module and a shared crate for the grid, the physics and the wire formats; its twin `first-person-rhai`
has a Rhai presentation module). The sim module owns the game state: the blocks (props), road spikes
under ground blocks, cash, and each player's camera settings. The presentation module (every frame on its
machine) predicts the player's own walk with the sim's `step` and sets the eye (`frame::eye`), sends the walk
as `move` messages (a few ticks of the same keys and look) and a hotbar pick or an E / F mode change, locks the
pointer and gives it back on the sim's `to_present` hints, draws the hotbar, crosshair and what the crosshair is
on (`overlay_text`), and sets the glass shader's `Look` uniform to this machine's own view. If the sim ends
elsewhere than it predicted (a block changed under the player) it rebuilds the eye from the published world. The
clicks and the wheel stay the sim's input events: a presentation module sees keys, not mouse buttons.

### Tower fusion (`api_version: 2`)

A `fusion` content edit lets a script fuse towers: one absorbs another and stays **one tower with
one attack**. Every upgrade of the absorbed tower is compared with the tier before it, and what it
changed is worked into the base's own attack: faster, more pierce, range, more shots, freezing,
seeking, a burst on hit, an ability, an aura, income. Nothing is written per tower, so changed and
custom towers fuse too. What doesn't fit the base as it is gets the closest thing (a ring of tacks
on a tower that blasts comes out of the blast), and an upgrade nothing is found for gives a small
bonus. The base can still be upgraded, can absorb again, and can be absorbed with all it has.

```json
{"op": "fusion", "shots_per_second": 120, "absorb_frames": 96,
 "recipes": [{"absorb": "MonkeyAce", "path": 3, "tier": 4, "name": "Spectre Rider", "add": {"shots": 2}}]}
```

- `shots_per_second` (120): past it a fused tower makes fewer, stronger shots with the same damage in
  all. It is for the frame rate; nothing limits how strong a tower gets.
- `absorb_frames` (96): steps the absorb takes. Neither tower fires during it; selling either stops it.
- `fly_tier` (3), `fly`: an absorbed plane or helicopter carries the base from this tier on any path;
  `fly` lists upgrades that do it earlier, `["MonkeyAce", 3, 2]`.
- `colors`: `{"IceMonkey": [0.6, 0.9, 1]}`, the glow and shot colour a tower gives.
- `upgrades`: what each upgrade of an absorbed tower gives at the least: `{"IceMonkey": [[...], [...], [...]]}`, a list
  for each path, tier 1 first. Only what the general merge did not find in the game's data is added, so the real
  numbers win and nothing counts twice.
- `recipes`: hand-made results for one upgrade of an absorbed tower (`absorb`, `path` 1-3, `tier`;
  path 0 and tier 0: the tower itself), for one `base` or every one. `add` is on top of the general
  merge, or replaces it with `instead: true`. `name` is what the tower is called; without one, a tier 3 or
  higher names it ("Juggernaut Tack Shooter").
- Both take the same fields. Numbers on the base's shots: `rate`, `damage`, `pierce`, `range`, `size`, `speed`, `life`,
  `power`, `global`, `camo`, `walls`, `shots` (`around`). Building blocks, which fit any base:
  `homing`, `chain` (bloons it jumps to), `burn` `[damage a second, seconds]`, `freeze`, `stun` (seconds; `holds_moabs`),
  `slow` `[speed left, seconds]`, `brittle` `[damage, seconds]`, `knock`, `strip` `["camo", "regrow", "fortified", "lead"]`,
  `extra` `{"Moabs": 10}`, `crit` `[every, times]`, `percent`, `pops_all`, `cash` (a round), and what comes out of a hit:
  `blast`, `wave`, `field` (`{damage, radius, pierce, every, seconds}`), `shards`, `leave`, `hunters`, `bolt`
  (`{count, damage, pierce, every, seconds}`). `every` is in seconds, 0 for every shot. For the rest: `shot` (any projectile
  fields, such as `effects`) and `carry` (`{tower, tiers, every, count}`: that tower's main shot).
- Several mods' edits add up: upgrades, recipes, colours and flights of all, numbers of the last.
- `fuse_towers {base, absorb, player}` starts one. Rhai reads `fusion_preview(base, absorb)`
  (`#{ok, why, base, absorb, name, gains, merges}`: tower ids in, `gains` a few plain words each) and
  `fusion_of(tower)` (`#{tower, name, merging, parts, gains, shots}`, or nothing; `shots`: the share
  of its shots the limit leaves, 1 when all).
- Saved with the match and in the co-op checksum. Example: `tools/mod_examples/fusion/`.
- `RRBTD6_FUSION_REPORT=fusion.md cargo test -p btd6-game fusion_report` writes how each upgrade
  of the game's data is handled.

### Players and versus (`api_version: 2`)

For mods where co-op players play against each other (a Battles-style versus over a private co-op
room). Design notes: `docs/dev/research/mod-versus.md`. Everything here runs in the co-op lockstep
simulation, so every player's copy of the script sees the same values; a script never learns
which player is the local one. A player is a co-op slot (0-3); in single player it is always 0.

**Who did it.** `ctx.player` (every hook; Wasm `ctx::player()`) is the player whose action is
running: placing, upgrading, selling, targeting, an ability, a widget button, a map pick, starting
a round, input. Work the step does on its own (`on_tick`, timers, round end, pops, leaks, auto
start, lifecycle events) has `ctx.player == -1` in co-op. `ctx.event.player` (Wasm
`events::player()`) is on these events:

| Event | `ctx.event.player` |
|---|---|
| `on_round_start`, `on_round_end`, `on_pop`, `on_towers_changed`, widget buttons, `on_new_game` | the same as `ctx.player` (the presser of a button, the starter of a round) |
| `before_place`, `before_upgrade`, `on_tower_upgraded`, `on_set_point`, `on_ability`, `on_map_pick`, tower widgets (`ctx.event.tower`) | the acting player (else the tower's owner) |
| `on_tower_placed`, `on_tower_sold`, `before_sell`, `on_query` towers, `query_tower(s)` | the tower snapshot's `player`: its owner (while it is being placed, the placer) |
| `before_fire` | the firing tower's owner |
| `on_status_tick`, `on_status_end` | the owner of the status's `source` tower |
| `on_key`, `on_mouse` | the player whose input it is |

A tower's owner is also `get(r, "tower.player")` (Wasm `entity::get(r, field("tower.player"))`);
a sub-tower is its creator's. A hit's `source.player` is its credited tower's owner. Bloon events
carry the bloon's track as `path` (`before_leak`, `on_bloon_spawn`, `on_bloon_layer`,
`on_bloon_gone`; Wasm `events::path()`, also `bloon.path` for `on_hit` / `before_damage`).

**Players and slots.** `players()` is the filled slots (`[0]` in single player), `player_count()`
their number, `cash_of(slot)` a player's cash (the acting player's as it is mid-action; `()` for a
slot not in the match). Wasm: `players::mask()`, `players::count()`, `players::cash_of(slot)` (the
read helpers `helpers::players()` / `helpers::cash_of(slot)`).

| Event | When | `ctx.event` | May return |
|---|---|---|---|
| `on_match_start` | once, before the match's first step (in co-op, after the players are known; `on_new_game` runs earlier, before co-op is set up) | `player`, `players` | commands |
| `before_player_left` | a player is leaving (quit, dropped after a timeout or a desync), before the game deals out their towers and cash | `player`, `players` (those left) | `#{cancel: true}`: no redistribution |
| `on_player_left` | after it | `player`, `players` | commands (end the match, pay the one left) |

By default a leaver's towers are dealt out to the others (most valuable first) and their cash split
among them, as the game does. Cancelling `before_player_left` keeps that from happening: the
leaver's towers stay theirs (they keep attacking; nobody can sell or upgrade them), their cash goes
with them, their placement area stays closed. Either way the leaver is no longer in `players()`.
`ctx.player` is -1 in `on_player_left` (the leaver is gone).

**Cash per player.** `#{op: "cash", amount: 100, player: 1}` pays (or, negative, takes from) that
player's wallet, clamped at 0 (no cash multiplier, no debt repayment); a player not in the match
gets nothing. Without `player` the cash goes to the acting player (`ctx.player`), and in co-op work
outside an action (`on_tick`, `on_round_end`, timers, lifecycle events) splits it evenly among the
players. `ctx.cash` stays the acting player's cash, or everyone's together outside an action; read
one player's with `cash_of(slot)`.

**Spawning on a track.** `#{op: "spawn", name: "Red", count: 10, spacing: 0.5, path: 1}` puts the
bloons on track 1 (`track_count()` tracks; a track the map doesn't have disables the script); without
`path` they take the map's spawn tracks in turn, as before. `camo`, `regrow` and `fortified`
(booleans) pick the variant. A map's native rounds still alternate their emissions over its spawn
tracks; for the same waves on every lane, give the mod an empty round set and `spawn` each wave
onto each lane's track. Bloons can change track at junctions, so treat a lane as a set of tracks.

**Lanes: `before_fire`.** Its event (api_version 2) also has `player` (the firing tower's owner),
`target` (the aimed bloon's reference, `()` for an emission at no bloon) and `path` (that bloon's
track, -1 without one); Wasm `events::player()`, `entity::event_ref()`, `events::path()`.
Returning `#{skip: true}` passes over that bloon: the emission isn't made, the weapon gets its
cooldown back at the end of the step, and the tower's targeting leaves that bloon out from then
on (while it lives), so it takes its next candidate in its own order on the next step. A tower
remembers up to 32 skipped bloons; skipping one it already passed over (a targeter that doesn't
look at the list: sub-projectiles, some heroes' and abilities' own targeting) or past 32 costs the
cooldown, as `cancel` does. `skip` without a `target` is `cancel`. `#{target: r}` aims this emission
at bloon `r` instead (its direction, unless `direction` is returned too, and the shots' target).
`cancel` keeps its meaning (no emission, cooldown spent). Splash, auras and other area effects
still hit every lane.

**Placing for a player.** `#{op: "place_tower", tower: "DartMonkey", pos: [x, y], player: 1}` buys the
tower as that player would (their cash, free towers and discounts, their co-op area; refused quietly if
they can't pay or build there) and it is theirs, from any hook (another player's button, `on_tick`).
Refund it with `cash` to make it free. Single player: only player 0. A mod's own placement doesn't go
through `before_place` / `on_tower_placed` (as before). Without `player`: as before, the acting player's.

**Each player's own panel, popup and pick.** `player: 1` on a widget (`ui`), a `popup` or a `pick_map`
shows it to that player only. The widget list is the same on every player's copy (it is part of the
shared script state); only what each one draws differs. Only that player can press its buttons (another
player's press is refused in co-op, so `ctx.player` in the handler is always them) and only they can
answer the pick; a modal widget blocks only them. Without `player`: everyone, as before. A popup for one
player and one for everyone can be up at once (theirs is shown first); dismissing is local. A new
`pick_map` replaces the one for the same audience; `#{op: "cancel_pick", player: 1}` cancels only that
player's.

**Ending the match.** `#{op: "end_match", winners: [1]}` (or `winner: 1`, or `losers: [0]`: everyone else
wins; none of them: everyone loses) ends it: each player sees their own Victory or Defeat screen. Single
player: `winners: [0]` is a win, `[]` a loss. Only the first one counts; players not in the match are left
out. The game stops (no more steps, no round start, Continue, Restart or Freeplay), and a match a mod
ended records no result on the profile and pays no Monkey Money. Wasm: `players::end_match(mask)` (the
winners as bits). Hit hooks can't send commands: note a loss in `before_leak` and end the match from
`on_tick` or `on_bloon_gone`. A player leaving is the place to end it too (`on_player_left`): a host
quitting on purpose comes there as well, since another player takes the match over and frames the old
host's leave (within about ten seconds).

**Example.** `tools/mod_examples/versus-lanes` (Rust `src/lib.rs`, Rhai twin `lanes.rhai`; play it on its
own map, Twin Lanes, in a private co-op room): native rounds held with `before_round_start` and the mod's own waves
sent down both lanes every 20 s, income every 6 s, a send panel per player (`player`), 100 lives each
(`before_leak` cancelled), towers only on your side (`before_place` with `closest_point`) and shooting only
at your lane (`before_fire` skip), `end_match` at 0 lives or when a player leaves. Wasm helpers it uses:
`track::count()`, `track::closest(x, y)`.

```javascript
// Player 0 defends track 0, player 1 track 1.
fn before_fire(ctx) {
    if ctx.event.target != () && ctx.event.path != ctx.event.player { return #{skip: true}; }
    #{}
}
```

**Holding back abilities and rounds.** Two more interceptors (cancel only; api_version 2):

| Interceptor | When | `ctx.event` |
|---|---|---|
| `before_ability` | a player uses a ready ability (the ability bar, a tower's button; not abilities that go off on their own or are set off by another) | `player`, `tower` (snapshot), `ability` (name), `index`, `x` / `y` (a point ability), `target` (a tower ability's tower reference) |
| `before_round_start` | a round is about to start: by hand or by auto start | `player` (-1 for auto start in co-op), `round` |

`#{cancel: true}` refuses it (a co-op action is refused for its player). A cancelled round start
also stops auto start until someone starts a round by hand, which asks again.

## Entity queries and interception

These interfaces are local-only, like the rest of the script runtime. The native path
is unchanged when no matching hook exists: no entity snapshots or script calls are made.

### Inspect live entities

Return an inspection request from any ordinary callback:

```javascript
fn on_new_game(ctx) {
    [#{op:"inspect", query:#{kind:"towers", offset:0, limit:8, tag:"my-list"}}]
}
fn on_query(ctx) {
    for tower in ctx.event.items {
        // tower.id is a stable entity ID, not an array index.
    }
    []
}
```

Kinds are `towers`, `bloons`, `projectiles`. Responses arrive through the requesting
script's `on_query` at a simulation boundary. `ctx.event` contains `kind`, `tag`,
`offset`, `total`, and `items`. Pages contain 1–128 items; at most eight queries are
serviced per simulation step, with at most 64 pending. Paging uses current storage
order; entities can appear/disappear/reorder between pages. Use IDs to deduplicate,
not page offsets as persistent references.

Snapshots expose:

- Towers: `id`, `tower` (definition ID), `position`, `range`, `tiers`, `pops`, `damage`, `target`, `point`.
- Bloons: `id`, `layer`, `bloon` (definition ID), `is_moab`, `tags`, `hp`, `position`, `distance`, `path`, `off_track`, `radius`, `speed`, `mod_tags`.
- Projectiles: `id`, `owner` (tower ID, or 0), `position`, `velocity`, `damage`, `pierce`, `remaining`.

Synchronous read helpers inside callbacks also expose bounded track and entity queries:
`track_count()`, `track_info(path)`, `point_at(path, distance)` (`#{x, y, heading}`),
`closest_point(x, y)` (`#{path, distance, x, y, heading, dist_to_track}`),
`query_bloons_near(x, y, radius, limit)`, `query_bloons(offset, limit)`,
`query_towers(offset, limit)`, `query_tower(id)`, `has_mod_tag(bloon_id, tag)`,
`ability(tower_id, index)` (`#{cooldown_left, cooldown, ready, uses}`: seconds, this round's uses),
`hero_level_xp(tower_id, level)`, `next_upgrade(tower_id, path)` (its cost, or nothing), and
`fusion_preview(base, absorb)` and `fusion_of(tower_id)` ("Tower fusion"). (Rhai. Wasm has the track, ability and hero ones as
`helpers::...` by number, and entities through `Query` / `rows`.)

Positions use native world coordinates. Projectile velocity is world units per step;
`remaining` is seconds. Position/remaining snapshots may be null for native infinities.
`on_tower_placed` now includes that tower snapshot in `ctx.event`; `on_tower_sold`
includes its pre-removal snapshot.

### Edit by ID

```javascript
#{op:"entity_patch", patch:#{kind:"bloons", id:b.id, layer:b.layer,
    fields:#{hp:50, path:0, distance:120.0}}}
#{op:"entity_patch", patch:#{kind:"bloons", id:b.id, fields:#{
    hold:true, position:[x, y], slow:#{id:"vortex", mult:0.5, secs:1.0},
    tag_add:#{name:"portal_immune", secs:4.0, children:false}}}}
#{op:"entity_patch", patch:#{kind:"projectiles", id:p.id,
    fields:#{damage:10, pierce:20, remaining:2.0, velocity:[1.0,0.0]}}}
#{op:"entity_patch", patch:#{kind:"towers", id:t.id, fields:#{target:"Strong"}}}
#{op:"damage_bloon", id:b.id, layer:b.layer, amount:5, tower:t.id}
#{op:"transform_bloon", id:b.id, layer:b.layer, bloon:"Red"}
```

HP edits set positive current HP directly. `hold: true` pauses track progression (`off_track()`) so scripts
can drive `position:[x,y]` smoothly while other towers keep targeting and damaging the bloon; `hold: false`
snaps it back to the track. `tag_add` attaches timed script tags (`children: true` propagates across pops).
Use `damage_bloon` (with optional `tower` attribution) for actual damage, native child spawning, cash/pops and
damage hooks. `transform_bloon` changes a bloon's definition ID with proportional HP. Damage commands run at the
next simulation boundary. They do not perform a projectile immunity check. `layer` is optional but recommended: the first
child can reuse a bloon's object ID with a new layer ID. Missing entities and mismatched
layers are ignored. State is per match; do not reuse IDs in a later game.

Tower targets support First/Last/Close/Strong/Point when that tower's native model
allows them. `point:[x,y]` updates a tower with point targeting. Unsupported modes are
ignored. Projectile movement controllers can overwrite velocity changes. These are
specific supported fields, not arbitrary writes to engine internals.

### Change or cancel native behavior

Interceptors return a **map**, unlike event callbacks which return command arrays:

```javascript
fn before_damage(ctx) {
    if ctx.event.bloon.bloon=="Red" { return #{cancel:true}; }
    #{damage:ctx.event.damage*2}
}
fn before_fire(ctx) { #{damage:ctx.event.damage*2, count:3} }
fn before_place(ctx) { #{cancel:ctx.event.tower=="BananaFarm"} }
fn before_sell(ctx) { #{cancel:ctx.event.tower=="DartMonkey"} }
fn before_upgrade(ctx) { #{cancel:ctx.event.paragon} }
```

An empty map `#{}` preserves native behavior. `cancel:true` stops processing subsequent
scripts for that action. Otherwise scripts compose in stable manifest/script order;
later scripts see earlier overrides. Interceptors can read `ctx`, update `this`, and
return a decision. They cannot return game commands or mutate the active collision list.
Use ordinary callbacks/queued commands for follow-up actions.

- `before_damage`: event contains `bloon` snapshot and `damage`. Return `damage` (rounded
  to native integer damage) or `cancel`. Runs once for a top-level health-damage call,
  not again for recursive child-layer overflow. Cancelling prevents health loss, not
  other collision effects, pierce consumption or cooldowns. Whole-bloon destruction
  abilities that bypass health damage do not enter this hook.
- `before_fire`: event contains `owner`, `position`, `direction` (radians), `count`,
  `damage`, `speed`, `pierce`, `tiers`, and (api_version 2) `player`, `target`, `path`. Return any of `damage`, `count`, `speed`,
  `pierce`, `direction`, or `cancel` (api_version 2 also `skip`, `target`: "Players and versus"). Runs for native emissions, including emitted
  sub-projectiles. Cancellation does not refund the weapon's cooldown. Native model
  data is copied only when a returned field requires changing it.
- `before_place`: attempted definition ID (`tower`), `position`, `cost`; cancellation only.
- `before_sell`: tower snapshot; cancellation only. Forced dependency cleanup when a
  carrier/deck parent is sold bypasses child sell vetoes so cleanup cannot loop forever.
- `before_upgrade`: `tower` snapshot, `paragon` flag, plus ordinary `path`/`cost` or
  paragon `extra`; cancellation only. Paths remain zero-based.
- `before_ability`, `before_round_start` (api_version 2): see "Players and versus".

Bad decisions disable the offending script and preserve the native action or earlier
valid overrides. Disabled subscriptions are removed from the hot path, along with that script's UI widgets
so a failed modal cannot trap input. Callbacks also
share a 100,000-operation budget per simulation tick across all scripts; the existing
30,000-operation per-call limit still applies. This avoids multiplying the execution
budget by thousands of damage events. Callback output is capped at 256 KiB.

### Turn callbacks off without losing state

All declared one-argument callbacks start subscribed for compatibility. Return a
`listen` command from an ordinary callback to pause or resume one of your own callbacks:

```rhai
fn on_toggle(ctx) {
    this.enabled = !this.enabled;
    [#{op:"listen", event:"before_fire", enabled:this.enabled}]
}
```

In Rust:

```rust
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use rtd6_mod::cmd;

static ENABLED: AtomicBool = AtomicBool::new(true);

#[unsafe(no_mangle)]
pub extern "C" fn on_toggle() {
    let enabled = !ENABLED.fetch_xor(true, Relaxed);
    cmd::listen("before_fire", enabled).send();
}
```

The callback must exist in the same script. Changes apply after the current callback;
muting a callback preserves script state and widgets. UI action callbacks can re-enable
it later. An invalid callback name rejects the entire command batch and disables the
script, like other invalid commands.

An interceptor can return `#{cancel:true, unsubscribe:true}` to apply its final decision
and then mute only its current hook. This does not mute other scripts or issue game
commands during a collision. Use it for a shield's last charge or a one-shot effect.
When the last owner unsubscribes, the native hook mask is cleared, avoiding callback
execution and entity snapshots. Re-enabling restores the hook without recompiling.

### Mod menu artwork

Put an optional `icon.png` beside your mod's `mod.json`, or name another PNG in the mod's
folder with `"icon": "art/icon.png"`. Use a transparent or opaque PNG, at most 512 x 512
pixels and 1 MiB. The Mods list and details use the same icon, keeping its aspect ratio.
Missing/invalid images fall back to the standard mod icon.

`"gallery": ["shots/one.png", "shots/two.png"]` lists up to 8 screenshots shown at the top of
the mod's page; players click through them with the arrows. Each is a PNG in the mod's
folder, at most 2048 x 2048 pixels and 4 MiB. `"accent"` colours the page's title and
section headings: one of `blue`, `green`, `red`, `orange`, `yellow`, `purple`, `pink`,
`teal`. Paths are relative, inside the mod's folder (letters, digits, `.`, `_`, `-` and
`/`); images outside it, or over the limits, are left out. `author` is shown under the
name. Press Reload Mods after changing artwork. Co-op rooms send the icon and gallery with the
mod's `assets/` files, so players who download the mod see the same page.

### The online catalogue

The Mods screen's Online tab lists the mods in the RustTD6 catalogue
(https://github.com/blinkywink/rusttd6-mods, its `index.json`): each one's icon, author,
version and whether it's installed, out of date or not installed, with its gallery and
description on its page. Install / Update downloads the mod's zip, refuses it unless its
size and SHA-256 match the catalogue, unpacks only files under the mod's folder (no `..`,
no absolute paths, under 10 MiB unpacked in all, `mod.json` included), checks its `mod.json` is the listed id and version and
valid, then swaps it in for the installed copy in one step; your settings for it are
kept. Installed mods start disabled until you turn them on. Catalogue images are checked
the same way and cached. If the catalogue can't be reached, the installed mods work as
always. To list a mod there, see that repository's README.

### Finding installed mods

The Mods screen searches names, IDs and descriptions as you type. All, Enabled and
Disabled filter buttons combine with the search. The gold outline identifies the mod
whose details you are viewing; its switch controls whether it is enabled. Filtering
never changes activation. Use the search clear button to return to the current filter.
