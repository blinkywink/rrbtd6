# Co-op protocol map (crate `rrbtd6-coop`)

A short map of `coop/src` for whoever changes co-op next. Code is the source of truth; this says where to look.

## Files

| File | What it holds |
|---|---|
| `lib.rs` | `Wire` (every message), `VERSION`, limits, `Room`/`Settings`/`Player`, `State` (pure room rules: join, leave, settings, ready), invites, refusal wording |
| `transport.rs` | iroh endpoint, framing (`read`/`write`), host loop (`serve`), guest loop (`guest_session`), rejoin and host takeover, mod file downloads (`Fetch`) |
| `match_flow.rs` | `Flow`: host-side input ordering into frames; `Action`, `Frame`, `MatchStart` |
| `pictures.rs` | Custom avatar / banner transfer (`Fetch`, `Step`) |
| `mods.rs` | Room mod packages, their asset lists and limits |
| `identity.rs` | `Build` (versions) and the game-data identity hash both sides must share |
| `codes.rs` | Short room codes (an outside lookup service maps them to invites) |
| `economy.rs` | Co-op cash split rules |
| `transport/hardening.rs` | Network-free tests (wire, ordering, join/leave, transfers, timeouts) |

## Connection and framing

- iroh QUIC with ALPN `rrbtd6/private-coop/1`; one bidirectional stream per player.
- Each message: 4-byte little-endian length, then JSON of `Wire`. Length 0 or over `MAX_FRAME` (64 KiB) is an error, on
  both send and receive. A sender encodes first, so an oversized message sends nothing.
- A body that stops partway is an error after `BODY_TIMEOUT` (10 s); a write stuck that long (peer not reading) after 8 s.
- Unknown JSON fields are ignored, so fields added with `#[serde(default)]` stay compatible; a new variant or a changed
  meaning needs a `VERSION` bump.

## Messages (`Wire`)

| Message | Direction | Use |
|---|---|---|
| `Hello{version,token,identity,name,build}` | guest → host | Join request |
| `Welcome{version,slot,room,key}` | host → guest | Accepted: seat and rejoin key |
| `Reject(reason)` | host → guest | Refused (version, code, full, under way) or a fatal host error |
| `CheckRejoin{…}` / `RejoinAvailable(bool)` | guest ↔ host | Is my seat still open? |
| `Rejoin{…,next_frame,acks,ahead,host}` / `Resume{sequence}` | guest ↔ host | Back into a running match |
| `Bye` | either | Leaving on purpose (seat not held) |
| `Room(room)` | host → all | Lobby state, by revision |
| `Settings`, `Ready`, `Profile`, `PublicProfile` | guest → host (host relays) | Lobby changes |
| `Ping(n)` / `Pong(n)` | both | Liveness, every second |
| `Away(slots)` | host → all | Players whose connection dropped |
| `Prepare(MatchStart)` / `Loaded(digest)` / `Running` | host ↔ guests | Match start; every player's initial state digest must match |
| `Input{sequence,action}` | guest → host | A player's action |
| `Frame(frame)` / `Frames(batch)` | host → guests | Ordered inputs for a frame; a batch for catch-up |
| `Ack{frame,digest}` | guest → host | Simulation digest after a frame (desync check) |
| `AssetRequest{digest,offset}` / `AssetChunk{digest,offset,data}` | either | Mod files and pictures, in base64 chunks |

## Protocol version

- `VERSION` in `lib.rs` (31). History is in the comments above it. This PR keeps 31: every fix is wire-compatible.
- The host checks `Hello.version` first. On a mismatch the guest gets a `Reject` saying whose game is older and how to
  update (`protocol_mismatch`), and the host's lobby shows `version_notice` ("A player on an older/newer RustTD6 tried to
  join…"). A guest that gets a `Welcome` with another version refuses it too (`check_welcome`).

## Join, leave, reconnect

- **Join**: `Hello` → `Welcome` + `Room`. Refused when the version, invite token or game-data identity differs, the room
  is full, or the match is running (`IN_PROGRESS`; a running match takes only rejoins).
- **Leave in lobby**: `Bye` or a silent connection (`LOBBY_SILENT`, 15 s, both sides ping every second) frees the seat.
- **Host closes the lobby**: `Bye` to everyone; guests see "The host closed the room."
- **Drop in a match**: the player is marked away (seat and rejoin key kept). They come back with `Rejoin`; the host
  answers `Welcome`, `Resume` (last input it has from them) and the missed frames in `Frames` batches of `REJOIN_BATCH`.
  The host can `Remove` an away player; the seat is then closed for that key.
- **Host leaves or crashes mid-match**: guests notice after `HOST_SILENT` (5 s) or a `Bye`. After `TAKEOVER_AFTER`
  (3 s) the lowest remaining slot hosts from the frames it has; others rejoin it with their keys. A host that lost every
  player probes the others' addresses to rejoin whoever took over.
- **Fatal host errors** (initial states differ, 30 s load/ack timeout) send `Reject(reason)` to every guest before closing.

## Input ordering (lockstep)

- Every input carries a per-player sequence starting at 1. The host (`Flow::input`) is the only orderer: it puts at most
  `INPUTS_PER_PLAYER` (32) per player per frame, in sequence order. Duplicates are ignored; early or overflowing inputs
  are held (up to `HELD_INPUTS`, 128) and released in order into later frames.
- A frame is `STEPS_PER_FRAME` (6) simulation steps; at most `IN_FLIGHT` (8) frames run ahead of acks.
- Guests check every frame: per-player sequences must be contiguous. A repeat of a played frame is ignored (an error if
  its contents differ); frames that arrive early are buffered (up to `2*REJOIN_BATCH`) and played in order.
- Dropping a player appends its `Leave` with the next sequence after its last framed input, so no gap appears.
- Nothing here reads the clock or randomness: timeouts only decide connection state, never what goes in a frame.

## Mod files and pictures

- **Mod files**: the room lists each mod's asset files (digest, size). A guest missing one asks with `AssetRequest` at
  offset 0; chunks are `ASSET_CHUNK` (40 KiB) of base64. The guest accepts aligned offsets only, puts out-of-order
  chunks back in order, ignores repeats, rejects a file larger or smaller than listed and checks the blake3 hash at
  the end. No chunk for `ASSET_STALL` (10 s): ask again from the first missing chunk, give up after 3 tries. A bad
  file fails that file only ("Couldn't download a room mod file: …"), not the connection. Limits in `mods.rs`:
  128 files, 32 MiB in all, 10 MiB per mod.
- **Pictures** (`pictures.rs`): a player's avatar / banner is a PNG of at most `MAX_PICTURE` (64 KiB), named by hash in
  their profile. Guests fetch from the host; the host fetches guests' pictures from them. Same chunk messages; a
  repeated chunk is ignored, a gap is asked for again, size / PNG / hash checked at the end, given up after `STALE` (10 s).

## Timeouts

| Constant | Value | When |
|---|---|---|
| `BODY_TIMEOUT` | 10 s | Message body stops partway |
| write | 8 s | Peer stops reading |
| welcome / hello / accept | 12 s / 5 s / 5 s | Handshake |
| `LOBBY_SILENT` | 15 s | Silent peer before the match |
| `HOST_SILENT` | 5 s | Silent host in a match |
| `TAKEOVER_AFTER` | 3 s | Before the next player hosts |
| load / ack | 30 s | Match start, ack lag |
| `ASSET_STALL` × 3 | 10 s | Mod file chunks |
| `pictures::STALE` | 10 s | Picture chunks |
