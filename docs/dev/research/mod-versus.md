# Mod versus (Battles-style 1v1 over private co-op): audit and spec

Status: stage 1 built (2026-12-10, branch `wasm-mods`; sec. 9). Stage 2 (per-player widgets, popup and
pick, `end_match`, the example mod) not yet.
The owner's decisions (settled): a shared map with two lanes, each player defending one track,
bloons "sent" onto the other player's track; lives faked by the mod (`before_leak` returns
`#{cancel:true}`, the mod keeps its own counters); the engine only ends the match with per-player
win/lose; cancelling uses the existing `#{cancel:true}`; every hook carries player information
(the acting player for player actions, the owning player for tower events, the track for bloon
events; single player = 0); mods can read the players and filled slots and get leave/rejoin
events; new cancellable `before_ability` (and maybe `before_round_start`); spawning onto a chosen
path; per-player cash for scripts; a tower's owner on tower refs; per-player widgets; lane
targeting as a per-tower path mask set by script (no per-candidate `before_target`).

## 1. What already exists (corrections to the brief)

- **`before_place`, `before_upgrade`, `before_sell` already exist and can cancel**
  (mods/README.md:974-1010; game.rs:11832-11835, 19410-19413 Paragon, 19537-19540, 20032-20035).
  They only lack the player. `before_ability` and `before_round_start` are the missing hooks.
- **The acting player is already known to the simulation.** `Replica::action` wraps every
  co-op action in `g.coop_actor(slot)` ... `g.coop_end_actor()` (coop_game.rs:178), which sets
  `Wallets::actor = Some(slot)` (coop_cash.rs:23-25). Every hook that runs inside an action
  (place, upgrade, sell, target, point, ability, widget button, map pick, StartRound, mod input)
  can read it. It is `None` for work the step itself does: `on_tick`, round end, leaks, auto-start
  (coop_game.rs:381), queued Power towers (coop_game.rs:383).
- **A tower's owner is in `Game`**: `Game::cash_owner(id)` (coop_cash.rs:30-38) reads
  `coop_wallets.owners` and walks sub-tower parents. `Replica::owners` (coop_game.rs:17) holds the
  same for the client UI; the simulation does not need it.
- **The filled slots are in `Game`**: `coop_wallets.players` (coop/src/economy.rs:13), kept current
  by `Wallets::remove` on a Leave (economy.rs:36-45). None in single player.
- **A bloon's track is readable and even writable**: the bloon snapshot has `path`
  (mod_entities.rs:41), Wasm field 16 `bloon.path` (mod_refs.rs:153, 177) and `set(r,
  "bloon.path", n)` is allowed (mod_refs.rs:216).
- **Per-player command precedent**: `camera_reset` and `pointer_lock` take `player: Option<u8>`
  (mod_runtime.rs:587-588, 618).
- **Native per-player placement areas**: co-op divisions (`game/coop_areas.rs:1-12`,
  main.rs:1938-1947) restrict each player to their own area. The divisions are the same on every
  map (coop_areas.rs:3-4), so the 2-player split need not line up with a map's two lanes; the
  lane-aware option is `before_place` with `closest_point` (sketch, sec. 5).

## 2. Existing co-op bugs found

- **`cash` command outside an action is lost in co-op (likely; confirm with a Replica test when
  implementing).** `Command::Cash` writes `g.cash` (mod_runtime.rs:903). Outside an action
  `coop_restore_cash` makes `g.cash` the wallets' total (coop_cash.rs:15-20) and nothing writes it
  back; `Replica::step` calls `coop_restore_cash` before each step (coop_game.rs:380). So a cash
  command from `on_tick` / `on_round_end` / `on_timer` / lifecycle events is overwritten, and
  `ctx.cash` there is the sum of all wallets. Inside an action it goes to the actor's wallet.
- **`place_tower` command outside an action gives an unowned tower in co-op (likely; confirm)**:
  nothing claims it (`claim` runs only for actions, coop_game.rs:170-175, 215; the step copies
  only wallet owners, 383, and the wallet owner is written only for Powers, powers.rs:18, and
  Geraldo's items, geraldo.rs:498), so no player can upgrade or sell it (`Replica::tower`, 81-84).
- **`on_tower_placed` fires before the tower is owned**: it runs inside `g.place`
  (game.rs:11838-11841), `Replica::claim` runs after `g.place` returns (coop_game.rs:214-215).

## 3. Audit table

| Item | State | Where | Notes |
|---|---|---|---|
| `before_place` cancellable | partial | game.rs:11832-11835 | payload `tower` (definition id), `position`, `cost`; no player |
| `before_upgrade` cancellable | partial | game.rs:19537-19540, 19410-19413 | `tower` snapshot, `path`/`cost` or `extra`, `paragon`; no player |
| `before_sell` cancellable | partial | game.rs:20032-20035 | tower snapshot; no player |
| `before_ability` | missing | entry points game.rs:17553, 17659, 17832, 17842; coop_state.rs:27 | `use_ability` (game.rs:18038) also has automatic callers (17769 pre-leak, 17814 lives lost, 17908 auto): hook only the player entry points |
| `before_round_start` | missing | game.rs:9130 `start_round`; coop_game.rs:301, 381 | auto-start retries every step |
| `on_ability` | partial | game.rs:18045 | only abilities with a mod `custom_tag`; no player |
| Player on hooks | missing (input only) | see 3.1 | only `on_key`/`on_mouse` have `player` (README:711, mod_input.rs:219) |
| Tower owner on refs/snapshots | missing | mod_entities.rs:28-33, mod_refs.rs:189-198 | `cash_owner` exists (coop_cash.rs:30) |
| Track on bloon events | partial | mod_entities.rs:41; mod_event_api.rs:140-156 | snapshots (`before_leak`, `on_hit`, queries) have `path`; lifecycle events (`on_bloon_spawn/layer/gone`) don't; the `Note` struct has no path |
| Players / slots query | missing | economy.rs:13 | data exists, no script access |
| Leave event | missing | coop_game.rs:239, 110-146 | `Action::Leave` is in the frames; no mod event |
| Away / rejoin event | missing, not in lockstep | coop/src/match_flow.rs:245, 302-309; transport.rs:393-397 | `away[]` is host transport state, never framed |
| Spawn on a chosen path | missing | game.rs:9259-9274, 35110-35117 | queue holds `(step, kind)`; path is `spawn_tracks[steps % len]` |
| Per-player cash read | missing | coop_cash.rs; mod_runtime.rs:278 | `ctx.cash` = actor's wallet in an action, else the total |
| Per-player cash write | missing (+ bug, sec. 2) | mod_runtime.rs:903 | |
| Per-player widgets | missing | mod_runtime.rs:523-529; mod_ui.rs:19-55; main.rs:2454 | widgets are global; modal blocks everyone (mod_ui.rs:37) |
| Per-player popup / map pick | missing | README:342, 349; coop_game.rs:265-268 | global; any player can answer a pick |
| End match with winner | missing | main.rs:5764, 5797-5806; game.rs:36441 | screens from shared `won` / `game_over` |
| Lane targeting mask | missing | game.rs:12672-12819 (+ bespoke targeters) | ~35 call sites of the generic helpers |

### 3.1 Player information per existing hook

"actor" = `coop_wallets.actor` (0 in single player). "owner" = `cash_owner(tower)`.

| Hook | Today | Should carry |
|---|---|---|
| `on_new_game` | nothing (game.rs:8811, 36633) | `players` (filled slots) |
| `on_round_start` | nothing (game.rs:9223) | `player` = actor, -1 for auto-start / step |
| `on_round_end`, `on_pop`, `on_towers_changed` | nothing (game.rs:35001-35003) | shared; `player` -1 (co-op), 0 (single) |
| `on_tick`, `on_timer` | looks / ref | shared; `looks` is already per player |
| `on_tower_placed` | tower snapshot | `player` = actor; snapshot `player` (owner, actor until claimed) |
| `on_tower_sold` | tower snapshot (game.rs:20036-20039) | `player` = actor |
| `on_tower_upgraded` | `tower`, `path`, `cost` (game.rs:19680) | `player` = actor |
| `on_set_point` | `tower`, `x`, `y` (game.rs:12170-12173) | `player` = actor |
| `on_ability` | `tower`, `ability`, `tag` | `player` = actor (owner for automatic ones) |
| widget button (`Action::ModEvent`) | null payload (coop_game.rs:256-259) | `player` = presser |
| tower widget (`ModTowerEvent`) | `tower` (coop_game.rs:260-264) | `player` = presser |
| `on_map_pick` | `tag`, `x`, `y` (mod_runtime.rs:1024) | `player` = actor |
| `on_key` / `on_mouse` | `player` (has it) | done |
| `on_query` | snapshot | towers in it get `player` |
| `before_place` / `before_sell` / `before_upgrade` | see table above | `player` = actor |
| `before_fire` | `owner` (tower id) | `player` = owner of `owner` |
| `before_damage` / `on_hit` | bloon snapshot (has `path`), `source` | `source.player` = owner of `source.tower` |
| `before_leak` | bloon snapshot (has `path`) | `path` at the top level too (no owner: bloons have none) |
| `on_bloon_spawn` / `on_bloon_layer` / `on_bloon_gone` | no path | `path` |
| `on_projectile_spawn` / `_end` | `source` / none | `source.player` on spawn |
| `on_status_*` | `source` | `source.player` |

## 4. Spec (api_version 2, additive)

All of it runs inside the lockstep simulation. Payload fields come only from replicated state
(wallets, `coop_wallets.owners`, towers, bloons). Scripts never learn the local player's slot;
only presentation (widget drawing) uses it.

### 4.1 Player fields

- **`ctx.player`** (top level, every hook): the actor when an action is running, else -1 in co-op,
  always 0 in single player. Wasm: `num` id 190 `player`.
- **`ctx.event.player`** per section 3.1. Wasm: the existing id 173 `event.player` already reads
  `v["player"]` from any JSON payload (mod_runtime.rs:209, mod_input.rs:219), so JSON-payload
  hooks need no new id. `before_fire` (a non-JSON `Payload::Fire`) gets an arm for 173.
- **Tower `player`**: added to `mod_entities::tower` (mod_entities.rs:28-33): `cash_owner(id)`,
  else the actor, else 0. Wasm `entity_get(r, 191)` `tower.player` (read-only).
- **`source.player`**: Wasm id 188.
- **`event.path`** on lifecycle bloon events and `before_leak`: Wasm id 189. The `Note` struct
  (mod_event_api.rs) gains `path: u8`.
- Wasm ids continue after the highest used (187, `event.dy`, mod_refs.rs:148): 188
  `source.player`, 189 `event.path`, 190 `player`, 191 `tower.player`, 192 `tower.lanes` (4.8).
  Implementation: `num` sends every id >= 100 to the event branch first and 173-187 to
  `mod_input` (mod_runtime.rs:203-210), so 188-190 need their own arms there; `tower_field`
  (mod_refs.rs:189) needs 191 and 192, `settable` (mod_refs.rs:208) 192. (The free gaps, 8 in the
  base block and 130-131 in the tower block, would read more naturally; owner's call.)
- Ordering fix: claim the tower before `on_tower_placed` runs, or fall back to the actor (above).

### 4.2 Players and slots

- Helpers through `helper()` (mod_runtime.rs:433; Rhai function, Wasm `host_call`, no new import):
  `players()` -> array of filled slots (`coop_wallets.players`, `[0]` in single player);
  `player_count()`; `cash_of(slot)` -> that wallet's balance (`g.cash` in single player); -1 / `()`
  for a slot not in the match.
- `on_new_game` gets `ctx.event.players`.
- **`on_player_left`** `{player, players}`: from `Action::Leave` after `Replica::leave`
  (coop_game.rs:239). Wire-free. Note `leave()` deals the leaver's towers and cash to the others
  (coop_game.rs:110-146, economy.rs:36-45): in a 1v1 the winner inherits them before the event
  runs. The mod ends the match in the event; whether to skip redistribution is an owner question.
  A Leave also happens on a desync (transport.rs:211-217), after a disconnect timeout
  (transport.rs:393-397) and for a host replaced by a takeover (the new host drops the old one,
  match_flow.rs:404-410).
- **`on_player_away` / `on_player_back`** `{player}`: not possible without a wire change. Away is
  host bookkeeping (`set_away` match_flow.rs:245; cleared on catch-up 302-309; everyone away after
  `resume` 263). Needs a host-ordered `Action::Presence{slot, away}` framed when `away` changes,
  ignored by the simulation except for the mod event. VERSION bump. A slot that left can't rejoin
  (match_flow.rs:295), so "rejoin" only means back from away.

### 4.3 Cash

- `#{op:"cash", amount, player}`: `player` given -> that wallet (`balances[slot] += amount`,
  clamped at 0, through `coop_save_actor` / `coop_restore_cash`; no `cash_mult`, no debt
  repayment, like today's op). Single player: only 0 is valid. A slot not in the match: refused.
- Without `player` (fixes sec. 2): the actor's wallet inside an action (today's behaviour),
  otherwise split like `Wallets::shared` (economy.rs:27-30). Owner question: split, or refuse.
- `ctx.cash` unchanged; per-player reads use `cash_of`.
- `#{op:"place_tower", ..., player}`: the tower is claimed for that player (needs the claim to
  reach `Replica::owners`: the step already copies wallet owners in, coop_game.rs:383).

### 4.4 Spawning on a path

- `#{op:"spawn", name, count, spacing, path}`: `path` an integer track index `< g.tracks.len()`
  (helper `track_count`, mod_runtime.rs:443); absent = today's rotation (game.rs:35115).
  `sandbox_queue` becomes `(step, kind, Option<u8>)` (game.rs:5379); it is in the digest already
  (coop_state.rs:47-52). Optional `camo`, `regrow`, `fortified` booleans map to
  `sandbox_spawn`'s parameters (game.rs:9259).
- Lanes are sets of tracks: bloons can change track at junctions, and `spawn_tracks` leaves out
  tracks with an `entry` and Boss tracks (game.rs:8229). The mod maps slot -> track set.
- Native rounds alternate tracks per emission (`spawn_tracks[idx % len]`, game.rs:35088-35091,
  the game's `Splitter.SpawnRout`), so each lane gets half of each round, not a copy. See open
  questions; the cheapest version needs no engine work: an empty mod round set (challenge editor,
  HANDOFF "HGV step 3") and the mod sends every wave itself with `path`.

### 4.5 New cancellable hooks

- **`before_ability`** `{player, tower (snapshot), ability (name), index, x?, y?, target?}`;
  cancel only. At the player entry points: `coop_ability` (coop_state.rs:27) and the
  single-player `activate_ability` / `_at` / `_on` (game.rs:17832, 17553, 17659). Not in
  `use_ability` (automatic callers above). New `intercepts` bit next to PLACE/SELL/UPGRADE
  (mod_runtime.rs:811). Optional later: `before_power` `{player, power, x, y}` at
  `Action::Power` (coop_game.rs:274).
- **`before_round_start`** `{player (actor, -1 auto), round}`; cancel only. In `start_round`
  after its own early return (game.rs:9131). A cancel sets `block_auto = true` so co-op
  auto-start (coop_game.rs:381, retried every step) doesn't call it 60 times a second; the next
  explicit start clears it (game.rs:9134). The game already sets it after a Continue
  (continue_game.rs:35); the two uses don't conflict (both mean "wait for a manual start").

### 4.6 Per-player widgets, popup, pick

- `Widget` gains `players: Vec<u8>` (empty = everyone) (mod_runtime.rs:523-529); `popup` and
  `pick_map` gain `player: Option<u8>`.
- Drawing: `ModUi::sync` / `draw_mod_ui` take the local slot (main.rs:2454 has it as `mod_slot`)
  and skip widgets not for it. A modal widget blocks only the players it shows to (mod_ui.rs:37-38).
- Validation in lockstep: `Action::ModEvent` / `ModTowerEvent` refuse a widget whose `players`
  doesn't include the presser (coop_game.rs:257, 261); `ModPick` refuses a pick not asked of
  that player (coop_game.rs:265-268).
- The widget list is shared state; only which one is drawn differs. Widgets are not hashed today
  (mod_runtime.rs:722-758 hashes script state, which produces them), so nothing new to hash.

### 4.7 Ending the match

- `#{op:"end_match", winners:[1]}`: every other slot in the match loses; `[]` = everyone loses;
  single player: `[0]` victory, `[]` defeat. Valid once; later ones ignored.
- `Game` gains `match_result: Option<u8>` (winner bitmask), fed into `coop_digest`
  (coop_state.rs:47). It stops the game as `won` / `game_over` do (`start_round` early return
  game.rs:9131; the step). Continue, Restart and Freeplay refuse while it is set
  (coop_game.rs:244-252, 306-310).
- Screens: main.rs:5764 `ended` includes it; 5797-5806 pick per player: winner -> CoopVictory
  (Victory alone), loser -> CoopDefeat (Defeat). The co-op end view (coop_game.rs:150-164) is fine
  as is. Profile record / Monkey Money (main.rs:5774-5792): owner question (suggest: record
  nothing for a mod-ended match).

### 4.8 Lane targeting mask

- Tower field `lanes` (bit per track, 0 = all tracks; tracks 32 and up can't be masked):
  `set(r, "tower.lanes", mask)` (Wasm id 192, settable, queued like `tower.target`,
  mod_refs.rs:218) and `entity_patch` field `lanes`. Read back the same way.
- Applied where a tower chooses targets: the generic helpers `first_target_from`,
  `first_targets_from`, `typed_target_from(_ex)`, `strong_target_from` (game.rs:12672-12819, about
  35 call sites) via a "current attacker mask" set when a tower's attack runs, plus the bespoke
  targeters (`pursuit_target` 12877, `spirit_target` 13191, `rosalia_target` 13473, `bird_target`
  14542, `brew_target` 22619, `leap_target` 23779, the target index 29206): each must be checked.
  Mask 0 is a single branch, so stock games keep their order.
- Not covered: splash, auras, area effects and projectile collisions hit any lane. Fallback for a
  mod that needs it: `before_damage` cancelling when `source.player`'s lane doesn't contain the
  bloon's `path` (per hit, costlier). Best mitigation is a map whose lanes are far apart.
- Sub-towers inherit the parent's mask at creation (like owners, coop_game.rs:85-91). The field
  goes into the tower digest feed (coop_state.rs:55-60).

### 4.9 Co-op wire and VERSION

- Wire-free: everything except presence events (new payload fields, commands, hooks and Game
  fields all come from frames already sent).
- VERSION (coop/src/lib.rs:20, now 27) has been bumped only for wire changes: 09373c68 (new
  `Action::ModInput`) and 34598e2e (looks in `ModInput`). Simulation-only mod additions did not
  bump it (b16fc4d9, which added `before_leak`, leaves coop/src/lib.rs alone). So without presence
  events no bump is required by precedent. Recommendation only (owner question): bump once anyway,
  since a mixed build runs the new commands differently (an old build refuses unknown command
  fields, `deny_unknown_fields` mod_runtime.rs:566, and disables the script), which desyncs.
  Presence events need the bump regardless.

### 4.10 Edge cases

- Single player: `ctx.player` and every `player` are 0; `players()` = `[0]`; `end_match` works.
- 3-4 players: nothing assumes two; lanes and teams are the mod's business. No spectators exist
  (`Replica::new` takes 2-4 playing slots, coop_game.rs:52-53).
- Host takeover: the simulation doesn't change; the old host is away, then dropped with a Leave.
- A player leaving a 1v1: the flow frames a Leave when one of two players is dropped
  (match_flow.rs:368-377 test, two-player fixture at 423), and the host plays on alone
  (`drop_player` refuses only when no one else is left, 222), so the remaining player gets
  `on_player_left` and the mod's `end_match`. Gaps to confirm when implementing: the host leaving
  on purpose "ends the room instead" (match_flow.rs:378; no Leave is framed, so the guest gets no
  event and no result screen); transport.rs:213 says a two-player match "ends" after a desync drop.
  The spec needs the guest's frontend to show a win (or "opponent left") in those cases, outside
  the simulation.
- Leaver's redistributed towers keep their `lanes` mask (another reason the mod should end the
  match in `on_player_left`).
- A cancelled `before_place` still costs nothing; a cancelled `before_upgrade` / `before_ability`
  refuses the action (the co-op action result is false).
- Fuel: player hooks fire at human rates; `before_ability` and `before_round_start` are cheap.

## 5. Sketch: the mod (Rhai)

```javascript
fn on_new_game(ctx) {
    this.players = players();             // e.g. [0, 1]
    this.lane = #{"0": 0, "1": 1};        // slot -> track
    this.lives = #{"0": 150, "1": 150};
    this.eco = #{"0": 250, "1": 250};
    let out = [];
    for p in this.players {
        out.push(#{op:"ui", widget:#{id:"send" + p, players:[p], tree:send_panel(),
            actions:#{"Red":"send_red", "Blue":"send_blue"}}});
    }
    out
}
fn other(p) { if p == 0 { 1 } else { 0 } }
fn send_red(ctx) {                        // a widget button: ctx.event.player pressed it
    let p = ctx.event.player;
    if cash_of(p) < 25 { return []; }
    this.eco[p.to_string()] += 1;
    [#{op:"cash", amount:-25, player:p},
     #{op:"spawn", name:"Red", count:8, spacing:0.15, path:this.lane[other(p).to_string()]}]
}
fn on_tick(ctx) {                         // tick_interval 360: income every 6 s
    let out = [];
    for p in this.players { out.push(#{op:"cash", amount:this.eco[p.to_string()], player:p}); }
    out
}
fn on_tower_placed(ctx) {                 // shoot only at your own lane
    [#{op:"entity_patch", patch:#{kind:"towers", id:ctx.event.id,
        fields:#{lanes: 1 << this.lane[ctx.event.player.to_string()]}}}]
}
fn before_place(ctx) {                    // or rely on the 2-player co-op division
    #{cancel: closest_point(ctx.event.position[0], ctx.event.position[1]).path
        != this.lane[ctx.event.player.to_string()]}
}
fn before_leak(ctx) {                     // faked lives: the lane's defender loses them
    let p = if ctx.event.path == this.lane["0"] { "0" } else { "1" };
    this.lives[p] -= ctx.event.lives;
    if this.lives[p] <= 0 { this.over = p; }
    #{cancel: true}
}
fn on_bloon_gone(ctx) {                   // hit hooks can't send commands: finish here
    if this.over != () && !this.ended { this.ended = true;
        return [#{op:"end_match", winners:[other(parse_int(this.over))]}]; }
    []
}
fn on_player_left(ctx) { [#{op:"end_match", winners:ctx.event.players}] }
```

## 6. Effort and build order

S = up to half a day, M = 1-2 days, L = 3+ days (each with tests; regression only for L).

1. Player fields (4.1) incl. tower `player`, `source.player`, `event.path`, claim ordering: M.
2. `players()` / `player_count()` / `cash_of()` / `on_new_game.players` (4.2): S.
3. Cash command per player + the outside-action fix, `place_tower` player (4.3): S.
4. Spawn with `path` (4.4): S.
5. `on_player_left` (4.2): S.
6. `end_match` and per-player end screens (4.7): M.
7. Per-player widgets, popup, pick (4.6): M.
8. `before_ability`, `before_round_start` (4.5): S each.
9. Lane mask (4.8): L (many targeters; must not change stock sims; full regression).
10. Presence events + VERSION bump (4.2): M.
11. SDK and docs: `tools/modsdk-rs` (abi.rs ids 188-192; helpers), README tables,
    an example `tools/mod_examples/versus/` (Rhai + Rust twins): M.

Order: 1, 2, 3, 4, 5, 6 (a playable faked-lives versus with send buttons, everyone seeing every
widget), then 7, 8, 9, then 10, with 11 alongside each step and the VERSION bump with the first
co-op-visible change.

## 7. Open questions for the owner

1. Native rounds on two lanes: halves per lane (the game's rule), or should the engine mirror
   each round onto every lane (new behaviour, a DEVIATIONS entry), or does the mod send all waves
   (empty round set; no engine work)?
2. On a Leave in versus: keep the game's redistribution (the winner gets the leaver's towers and
   cash) or let a mod turn it off?
3. Away / back events: worth a VERSION bump and a new Action now, or later?
4. Profile result and Monkey Money for a mod-ended match: record nothing?
5. `cash` without `player` outside an action in co-op: split among players, or refuse?
6. Placement: co-op divisions (native, the same split on every map, so not lane-aware) or the
   mod's `before_place` with `closest_point`?
7. A host quitting on purpose ends the room without a framed Leave: show the guest a win from the
   frontend?
8. VERSION: bump with this work although it is wire-free (sec. 4.9)? Wasm ids after 187, or the
   free gaps (sec. 4.1)?
9. Splash/auras crossing lanes: accept (pick maps with distant lanes), or add the costlier
   `before_damage` lane filter to the example?

## 8. Owner decisions (2026-12-10)

1. Rounds: the unmodded default stays (native rounds, halves per lane). A mod changes it by
   modding the rounds (e.g. an empty round set and `spawn` of every wave onto both tracks); no
   engine mirroring.
2. Leave: the unmodded default stays (the game's redistribution); the mod can cancel it
   (a cancellable `before_player_left` or a `#{cancel:true}` return from `on_player_left`, to be
   settled at build time), and `on_player_left` lets it end the match.
3. Away / back events: later.
4. A mod-ended match records no profile result and pays no Monkey Money.
5. `cash` without `player` outside an action in co-op: split evenly among the players (also fixes
   sec. 2's lost-cash bug); `player` targets one.
7. A host quitting on purpose: the guest's frontend shows a win (treated like a Leave).
9. Splash / auras crossing lanes: accepted for now; versus maps keep their lanes apart.

Not asked, main-session defaults (owner: "everything else looks fine"): 6. placement via the mod's
`before_place` (with the player), not co-op divisions; 8. bump VERSION with this work, new Wasm
ids from 188.
10. Lane targeting (supersedes sec. 4.8's per-tower mask): no mask. Use the existing cancellable
    `before_fire` (README "before_fire": owner, position, direction, count, damage, speed, pierce,
    tiers; returns those or `cancel`). Additions to make it enough for lanes: the event carries
    `player` (the tower's owner) and `target` (the aimed bloon's ref and `path`, absent for
    untargeted emissions); returning `skip: true` makes the tower take its next candidate in its own
    target order (no cooldown spent; bounded tries per attack), `target: <bloon ref>` aims at that
    bloon instead, and `cancel` keeps today's meaning (cooldown spent). Splash and auras still cross
    lanes (item 9).

## 9. Stage 1 as built (2026-12-10)

Tests: `renderer/src/game/mod_versus_tests.rs` (co-op pairs check digests agree). Docs: README
"Players and versus", website `/docs/versus/`. Co-op VERSION 29 (28 is the presentation-layer
spike branch's); no wire change. `mod_free_*` digests unchanged.

- **Players.** `ctx.player` (Wasm 190) = `Game::mod_player` (actor, -1 outside an action in co-op,
  0 single). `event.player` per sec. 3.1; payload-less hooks (`Game::mod_event`) now carry
  `{player}`. Tower snapshots and `tower.player` (191) = `mod_tower_player` (owner, else the actor,
  so `on_tower_placed` knows the placer without moving `claim`; else -1). `source.player` (188),
  `event.path` (189: `before_leak`, lifecycle bloon events via `Note::path`, `before_fire`'s target).
- **Deviation:** `on_new_game` runs in `Game::new`, before co-op is set up, so it has no
  `players`. New `on_match_start {player, players}` fires before the first step (`sim_elapsed == 0`).
- **Leave:** `before_player_left` (intercept; `#{cancel:true}`) skips the redistribution: towers stay
  the leaver's (`Replica::owners`), their cash goes with them (`Wallets::drop_player`), areas stay
  closed, Geraldo stock stays. `on_player_left {player, players}` after; `ctx.player` -1 there.
- **Cash:** `Game::mod_cash`: `player` -> that wallet (save actor / restore around it), no player ->
  the actor's, outside an action split evenly (the sec. 2 bug, Replica test
  `mod_versus_cash_outside_an_action_is_split`). Clamped at 0, no `cash_mult`, no debt repayment.
  `cash_of(slot)` reads `g.cash` for the actor (its wallet lags mid-action).
- **Spawn:** `sandbox_queue` holds `(step, kind, track)`, `ROTATE` = today's rotation; the digest
  feeds the old pairs and the tracks only when one is set.
- **`before_fire`:** `Payload::Fire.target` = `emit_target` if alive; `skip` records the bloon in
  `Game::mod_skips[tower]` (the generic candidate loop in `towers_phase` passes over it while it
  lives; cap 32) and `mod_refunds` gives the weapon `rate_frames` back at the step's end, so the
  next candidate is taken a step later (deviation from "same attack": the cooldown and throw state
  are committed at throw start, long before the emission). A repeat skip of the same bloon or a full
  list = cancel (bound). Only tower weapon emissions (`mod_fire_from`, set at the three emission
  sites of the attack loop); sub-projectiles and bespoke targeters: skip = cancel. `target: ref`
  re-aims (`dir` from `attack_pos`, `emit_rot` for turning towers, and `mod_retarget` replaces the
  attack's `target_id` for the shots' aim / seek).
- **`before_ability`:** `Game::mod_before_ability`: co-op `coop_ability` (tower known) and new
  `player_ability*` (the HUD's single-player calls; `activate_ability*` stay hook-free for linked
  abilities). Fires for the first tower with the ability ready (`ability_cd`, `ability_ready`); the
  game can still refuse afterwards (a point out of reach).
- **`before_round_start`:** in `start_round` after its early return; a cancel sets `block_auto`.
- **Open:** `place_tower` with `player` (sec. 4.3; needs nested actor scoping: `place` pays from
  `g.cash`); `skip` within the same attack; `target` for bespoke targeters' projectiles.

## 10. Stage 2 as built (2026-12-10)

Tests: `renderer/src/game/mod_versus_tests.rs` (stage 2 sections; co-op pairs check digests and
action results agree). Docs: README "Players and versus", website `/docs/versus/` (#own, #end,
example). Co-op VERSION 30.

- **Co-op bug found:** `Action::ModEvent` / `ModTowerEvent` / `ModPick` refused an owner with a
  colon, but every script ID is `<mod id>:<script>` (mod_content.rs), so no mod button or map pick
  ever reached a co-op match. Now `script_id` (alphanumerics and `._-:`, up to 160) in
  `match_flow.rs`; that is a wire-level acceptance change, hence VERSION 30.
- **Per player (sec. 4.6, built as `player: Option<u8>` rather than `players`):** `Widget::player`,
  `popup` / `pick_map` / `cancel_pick` `player`. `Runtime::popups` (by audience; `popup_for`,
  `dismiss_popup`, local), `Runtime::picks` (one per audience; `pick_for`; a local cancel only
  marks it `dismissed`, so the picker's own copy still validates the pick when it arrives:
  `pick_allowed`). `ModUi::sync` keeps every widget (it zips with the runtime's list) and forces
  another player's inactive. Local slot: `Game::mod_view_slot` (`coop_view`, presentation only).
- **`end_match`:** `winner` / `winners` / `losers` (one; none = everyone loses). `Game::match_result`
  (winner bits), fed to `coop_digest` only when set; `step` and `start_round` return early,
  `continue_enabled` false, `start_freeplay` a no-op (co-op Continue / Restart / Freeplay are refused
  anyway: not `game_over` / `won`). Frontend: `Game::mod_won(local slot)` picks Victory /
  CoopVictory or Defeat / CoopDefeat; no profile record, no Monkey Money (`trophy_reward` 0), the
  Freeplay buttons hidden, the Defeat screen's "continued" close and the level-up check skip it.
- **Host quitting on purpose (sec. 8 item 7):** no frontend handling needed. `Wire::Bye` makes the
  guest take over (`transport.rs` `take_over`), which `drop_player`s the old host: a framed Leave
  (`match_flow` test `another_player_takes_over_hosting_from_the_frames_it_has`), so
  `on_player_left` runs and the mod ends the match, after the takeover's hold (up to about 10 s).
- **`place_tower` `player`:** `Game::mod_place_tower`: that player's actor scope (the current actor
  set aside and restored; outside an action the step's free towers / discounts kept), charged and
  checked as their own placement, the tower written to `Wallets::owners` (the replica's step takes it
  up; `Replica::claim` no longer overwrites an owner already there). Decision: charged, not free (a
  mod refunds with `cash`). Mod placements still skip `before_place` / `on_tower_placed` (the runtime
  is out of the game during dispatch).
- **Example `tools/mod_examples/versus-lanes`** (Rhai `lanes.rhai`, Rust `src/lib.rs`; tests
  `mod_versus_lanes_example_rhai` / `_wasm`, the Wasm one skipped when not built). Own map: Twin Lanes
  (`map/make_map.py`; two mirrored tracks 52-76 units off the centre line, an unplaceable strip |y| <= 7;
  tests `twin_lanes_*` play a match on it; not seen rendered). Also Infernal (top
  track 0 / bottom track 1, 13.8 apart at the closest; the only two-lane map with halves). Rounds:
  held with `before_round_start` (the mod's waves come from `on_tick`); towers fire with no round
  running. SDK: `players::end_match`, `track::count`, `track::closest`.
- **Open:** the shared HUD lives still show the mode's lives (the mod's are on each panel); with
  rounds held, round-based income (farms, round bonus) doesn't happen, and between waves (no bloons
  out) the game counts as between rounds (`rounds_active`: abilities without
  `canActivateBetweenRounds` wait, as between native rounds); splash still crosses lanes. A single
  player game keeps no resumable save, so a mod-ended one can't be resumed.
