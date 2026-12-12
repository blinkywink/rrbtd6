# RustTD6 mod API 1

[Website guide](https://rusttd6.com/docs/) · [Schema](mod.schema.json) · [SDK](../tools/modsdk.py)

Mods are authored in files, not an in-game editor. Author scripts run only on an explicit build
command. The native client loads generated data and optional embedded Rhai event scripts, never Python or injected DLLs.

## Quick start

Copy [the example](../website/public/mods/quickstart.py) to `mods/quickstart/mod.py`, then run:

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

`mods/<folder>/mod.json` is strict JSON. `api_version: 1`, unique lowercase `id` (1-64 ASCII
letters/digits/._-, starting alphanumeric), nonempty `name` (80 UTF-8 bytes), `version` (32
bytes), optional `description` (1024 bytes), `author` (64 bytes), `icon`, `gallery`, `accent`
(see Mod menu artwork), optional `content`, `on_new_sandbox`, `settings`.
Text metadata has no control characters. Limit: 64 KiB per file, 256 operations per mod,
256 installed mod folders. Duplicate IDs are invalid. Enabled IDs live in local settings
under `mods`; missing/invalid enabled IDs are reported rather than silently removed.

## Utility switches

`utility` is an optional object of on/off switches the mod offers, with their defaults, e.g.
`"utility": {"infinite_powers": false}`. The Mods screen shows each as an ON / OFF button; choices
are saved locally (settings' `mod_switches`) and apply while the mod is enabled. Known switches:
`infinite_monkey_money` (Powers, Continues and Knowledge cost nothing), `infinite_powers` (every
Power usable, none used up), `all_knowledge` (single-player games play with every Monkey
Knowledge, learned or not), `unlimited_knowledge` (Knowledge without points), `free_continues`,
`infinite_cash` and `infinite_lives` (single-player games). They never apply in co-op rooms or
official events; game switches take effect from the next new or restarted game. The client ships
the **RustTD6 Utility** mod (`mods/rusttd6-utility`) with all seven, off by default; it is written
into the Mods folder on startup when missing and never overwrites an edited copy.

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

- `tower`: `{op,id,base,patch?}` clones a non-hero tower, tiers, shop entry and shared visual
  references. `patch` changes existing base fields such as cost/range/icon. Use namespaced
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

- `bloon`: `{op,id,base,patch?}` clones a bloon and adds it to the Sandbox list. Camel-case
  native fields include `maxHealth`, `isCamo`; children must exist and cannot form cycles.
- `mode`: `{op,id,base,patch?}` clones a mode. New IDs appear in the mode screen's custom
  selector; IDs are stable names, not indices.
- `all_modes`: `{op,patch}` changes every mode present at this point in the operation list.
- `set`: `{op,path,value}` replaces an existing JSON Pointer. Roots: `towers`, `tower_tiers`,
  `bloons`, `modes`, `start`, `rounds`, `round_sets`, `freeplay`. Weapon/projectile/upgrade and
  native statistics changes use these paths. Duplicate exact `set` paths conflict.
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
- `generate_tiers`: `{op,towers?,max_total?,path_priority?,attack_displays?,merge?,fixes?}` builds the upgrade states a
  game doesn't have (such as `553`) by merging the states it does. See below.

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

[`mods/ultimate-crosspathing`](ultimate-crosspathing/mod.json) is the full example: it lets every
path reach tier 5 at once (up to 5-5-5), with a Max Tiers setting. To install it, copy that folder
into your Mods folder (Mods > Open Mods Folder), press Reload Mods and switch it on.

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
  "label": "Bank", "description": "What you start every Sandbox with.", "section": "Economy" } }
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

Create a match in Co-op, then use the lobby's Mods button: the host picks the set (none to
start; it can change until the match starts), and the other players are asked to download it
(Download / Leave), unless every mod is on the reviewed list (`mods/trusted.json`). The
host sends hash-checked manifests over the existing encrypted P2P connection, including to
clients without those mods installed. Room data is held in the room snapshot, isolated from
local installed mods; author scripts/native code are never sent or executed. Initial compiled
state is checked by the normal load barrier. Changes clear readiness; match start locks mods.
Limits: 16 data mods / 24 KiB of source manifest text (40 KiB encoded). Art packs and large
chunked transfers are not supported yet. Identical base client/build/data are required.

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
python tools/mod_model.py import robot.obj --texture atlas.png --out mods/my-mod/assets/robot --muzzle 4 8 6 --release 0.15
```

OBJ space: Y up, +Z forward, feet at the origin. Coordinates are game units (the starter
is about 14 units tall). `--muzzle X HEIGHT FORWARD` is the local hand/barrel release
point. `--release` is seconds into Attack. With no attack sequence, the model aims and
fires correctly but has no animated throwing motion. Add `--attack frame01.obj frame02.obj ...`
with identical topology/face order to bake that motion. Use `--fps` for the sample rate.

For rigged animation, bake the evaluated Blender timeline directly:

```
blender --background robot.blend --python tools/blender_mod_model.py -- --out mods/my-mod/assets/robot --idle 1 60 --attack 61 90 --release 70 --texture atlas.png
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
Custom-map registration/import is not implemented. Additional native simulation behaviors also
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

Define only the callbacks you need. Available hooks: `on_new_game`, `on_round_start`,
`on_round_end`, `on_tower_placed`, `on_tower_sold`, `on_tower_upgraded`, `on_set_point`, `on_towers_changed`,
`on_pop`, `on_ability`, `on_map_pick`, `on_query`, and `on_tick`. Pop callbacks aggregate all pops in one simulation step. Tick interval uses
simulation steps (60 per simulated second), not render frames. No callbacks run while
paused, except explicit UI actions. `this` is a per-script, per-match map; it is not a
save file. Helpers must be functions; top-level script statements are not executed. Call a helper
that uses persistent state as `this.helper(ctx)` so its `this` remains bound.

`ctx` contains `cash`, `lives`, `round` (completed rounds), `tick`, `popped`,
`tower_count`, `bloon_count`, and `sandbox`. It is read-only snapshot data. Return an
array of commands. Supported commands:

- `#{op:"cash", amount:100}` adds cash (negative subtracts).
- `#{op:"lives", value:200}` sets lives; does not revive an ended game.
- `#{op:"spawn", name:"Blue", count:30, spacing:0.2}` queues native spawns in any mode.
- `#{op:"clear_bloons"}` / `#{op:"reset_cooldowns"}`.
- `#{op:"popup", title:"Hello", body:"Your text"}` opens a native modal OK popup.
- `#{op:"ui", widget:#{id:"panel", tree:node, actions:#{"Button":"on_click"}, modal:true, tower_types:["my-mod-tower"]}}`
  creates/replaces a custom native UI tree owned by this script. When `tower_types` is non-empty,
  the widget shows only while a matching tower is selected and button actions deliver `ctx.event.tower`.
- `#{op:"remove_ui", id:"panel"}` removes one of this script's widgets.
- `#{op:"prop", id:"gate", asset:"mod:my-mod/portal", pos:[x, y, z], rot:0.0, scale:1.0, anim:"Idle", visible:true}`
  and `#{op:"remove_prop", id:"gate"}` place, move, scale, animate, and remove custom 3D map props (max 256).
- `#{op:"pick_map", tag:"place_portal", prompt:"Click on a track"}` and `#{op:"cancel_pick"}` enter/exit
  interactive map-pick mode, delivering `on_map_pick(ctx)` with `ctx.event = #{tag, x, y}` (co-op synced).
- `#{op:"spawn_effect", pos:[x, y], fx:"...", scale:1.0}` plays an existing native particle effect on the map.

### Custom UI, not an in-game editor

Widgets use the same `name` / `active` / `rect` / `comps` / `children` data shape as
native exported UI. Images, text, anchoring, masks, layout groups and buttons use the
native UI renderer. Rect coordinates are in a 3840x2160 reference canvas, with Y up;
anchors adapt to the viewport. Bind descendant paths **relative to the widget root**
to your own one-argument script functions. An empty path binds the root itself. Your
callback receives `ctx`, can branch/change `this`, update its UI and issue game commands.
The topmost modal widget owns input. OK popups block the UI and map underneath.

A complete working example is `tools/mod_examples/workshop/`. It adds a launcher,
custom panel, wave button, native popup, mutable round bonus, and shop rearrangement:

```powershell
python -I tools/modsdk.py build tools/mod_examples/workshop/mod.py --out mods/workshop/mod.json
```

Then Mods > Reload Mods > enable Mechanics Workshop > start a new local match.
This example is not enabled automatically.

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
as a batch before applying; maximum 32 per callback. Source is limited to 32 KiB within
the existing 64 KiB manifest. There are at most 64 active widgets, 128 nodes per widget,
12 tree levels and 32 action bindings. No filesystem/network/process APIs are exposed.
No scripts means no engine allocation; native attacks and projectiles stay native.
UI trees rebuild only when changed. Prefer round/entity hooks over frequent ticks.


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
`query_towers(offset, limit)`, `query_tower(id)`, and `has_mod_tag(bloon_id, tag)`.

Positions use native world coordinates. Projectile velocity is world units per step;
`remaining` is seconds. Position/remaining snapshots may be null for native infinities.
`on_tower_placed` now includes that tower snapshot in `ctx.event`; `on_tower_sold`
includes its pre-removal snapshot.

### Edit by ID

```javascript
#{op:"entity_patch", patch:#{kind:"bloons", id:b.id, layer:b.layer, fields:#{hp:50, path:0, distance:120.0}}}
#{op:"entity_patch", patch:#{kind:"bloons", id:b.id, fields:#{hold:true, position:[x, y], slow:#{id:"vortex", mult:0.5, secs:1.0}, tag_add:#{name:"portal_immune", secs:4.0, children:false}}}}
#{op:"entity_patch", patch:#{kind:"projectiles", id:p.id, fields:#{damage:10, pierce:20, remaining:2.0, velocity:[1.0,0.0]}}}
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
  `damage`, `speed`, `pierce`, `tiers`. Return any of `damage`, `count`, `speed`,
  `pierce`, `direction`, or `cancel`. Runs for native emissions, including emitted
  sub-projectiles. Cancellation does not refund the weapon's cooldown. Native model
  data is copied only when a returned field requires changing it.
- `before_place`: attempted definition ID (`tower`), `position`, `cost`; cancellation only.
- `before_sell`: tower snapshot; cancellation only. Forced dependency cleanup when a
  carrier/deck parent is sold bypasses child sell vetoes so cleanup cannot loop forever.
- `before_upgrade`: `tower` snapshot, `paragon` flag, plus ordinary `path`/`cost` or
  paragon `extra`; cancellation only. Paths remain zero-based.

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

The callback must exist in the same script. Changes apply after the current callback;
muting a callback preserves script state and widgets. UI action callbacks can re-enable
it later. An invalid callback name rejects the entire command batch and disables the
script, like other invalid commands.

An interceptor can return `#{cancel:true, unsubscribe:true}` to apply its final decision
and then mute only its current hook. This does not mute other scripts or issue game
commands during a collision. Use it for a shield's last charge or a one-shot effect.
When the last owner unsubscribes, the native hook mask is cleared, avoiding callback
execution and entity snapshots. Re-enabling restores the hook without recompiling.
Entity Lab leaves damage, emission and purchase hooks off until their toggles are on,
and stops its periodic UI refresh when its panel closes.

### Working example

```powershell
python -I tools/modsdk.py build tools/mod_examples/entity-lab/mod.py --out mods/entity-lab/mod.json
```

Enable **Entity Lab** and start a new local match. Its panel inspects live towers,
adds HP to a specific bloon, toggles double projectile damage, absorbs five health
hits, and blocks Farm purchases. It demonstrates these hooks without altering any
base data. The example uses ordinary native UI; authors can replace its layout.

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
name. Press Reload Mods after changing artwork. Artwork is local presentation and isn't
sent to co-op rooms (only `assets/` model files are).

### The online catalogue

The Mods screen's Online tab lists the mods in the RustTD6 catalogue
(https://github.com/blinkywink/rusttd6-mods, its `index.json`): each one's icon, author,
version and whether it's installed, out of date or not installed, with its gallery and
description on its page. Install / Update downloads the mod's zip, refuses it unless its
size and SHA-256 match the catalogue, unpacks only files under the mod's folder (no `..`,
no absolute paths, size-capped), checks its `mod.json` is the listed id and version and
valid, then swaps it in for the installed copy in one step; your settings for it are
kept. Installed mods start disabled until you turn them on. Catalogue images are checked
the same way and cached. If the catalogue can't be reached, the installed mods work as
always. To list a mod there, see that repository's README.

### Finding installed mods

The Mods screen searches names, IDs and descriptions as you type. All, Enabled and
Disabled filter buttons combine with the search. The gold outline identifies the mod
whose details you are viewing; its switch controls whether it is enabled. Filtering
never changes activation. Use the search clear button to return to the current filter.
