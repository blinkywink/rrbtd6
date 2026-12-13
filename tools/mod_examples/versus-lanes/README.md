# Versus Lanes (and its map, Twin Lanes)

A two-player versus mod (`src/lib.rs`, Rhai twin `lanes.rhai`) with its own original map, **Twin Lanes**:
two mirrored wavy tracks (track 0 the top lane, track 1 the bottom one, both running left to right),
10 units wide, with an unplaceable stone strip between them. Each player's side is the one nearer
their lane. Nothing in the map comes from the game.

## The match

Each player defends one lane and attacks the other. Both start with 100 lives of their own; the first
to run out loses, and if both run out in the same second the one with more lives left wins (level: no
one does). Round buttons are off: the mod runs the match itself.

- **Waves.** Every 20 seconds the same wave goes down both lanes, and the panel names the next one and
  counts down to it. There are 16 set waves (one camo, one regrow), then Ceramic and MOAB waves that
  keep growing and turn fortified.
- **Income.** Every 6 seconds each player is paid their income, which starts at $60.
- **Sends.** A button sends bloons down the other player's lane for a price and raises the sender's
  income for the rest of the match (the MOAB sends raise nothing). The other player's panel says what
  is coming. Eight tiles show the current sends and upcoming unlocks. From wave 5 on,
  each new unlock retires the oldest send until the final eight remain. A retired send
  cannot be bought. The unlock schedule follows.

  | Send | Price | Income | From |
  |---|---|---|---|
  | 8 Red | $25 | +$1 | start |
  | 10 Blue | $40 | +$2 | start |
  | 6 Green | $60 | +$3 | wave 1 |
  | 6 Yellow | $100 | +$5 | wave 2 |
  | 6 Pink | $150 | +$7 | wave 3 |
  | 6 Camo Green | $130 | +$4 | wave 4 |
  | 4 Lead | $220 | +$8 | wave 5 |
  | 8 Regrow Yellow | $240 | +$7 | wave 6 |
  | 5 Rainbow | $450 | +$12 | wave 7 |
  | 4 Ceramic | $900 | +$15 | wave 9 |
  | 1 MOAB | $1500 | none | wave 11 |
  | 1 Fortified MOAB | $2800 | none | wave 14 |

- **No-leak bonus.** A wave you stop without losing a life pays a bonus when the next one starts
  ($20 plus $10 per wave gone, at most $300).
- **Lives.** Each heart shows the lives left on that side. Lost lives cannot be bought back.
- **Sides.** A tower can only go on its owner's side of the map, and only fires at its owner's lane.
- **The HUD.** The blue and red counters above the lanes show each player's lives.
  The countdown between them names the next wave. Income and incoming alerts appear
  below your cash. In co-op, press the bloon button beside Go to open the eight sends.
  It takes the place of Powers. Press it again to close the tray.
  Each player opens it independently. The result includes the total sent and lives lost.
  A leak updates the counters on the next one-second tick. The shared life and round
  displays are hidden while this scoreboard is active.

The numbers are first guesses: nobody has played a real match with them yet.

## Build

    sh tools/mod_examples/build_all.sh versus-lanes
    powershell -ExecutionPolicy Bypass -File tools\mod_examples\build_all.ps1 versus-lanes    (Windows)

(needs `rustup target add wasm32-unknown-unknown`; `RTD6_WASM_TOOLCHAIN=<dir with rustup/ and cargo/>`
picks another toolchain.)

`map/make_map.py` (Python standard library only, deterministic) writes `map/twin-lanes.json` (the map's
`data`) and `assets/twin-lanes/` (`meta.json`, `verts.bin`, `idx.bin`: one ground quad;
`preview.png`: the drawn ground, which is its texture and the 2D view's terrain). The generated files
are committed (small, original); run the script again after changing the layout in it, then rebuild.
`mod.py` adds the map with `mod.map("twin-lanes", "Twin Lanes", 0, "twin-lanes", <data>)`.

## Play it locally

The mod folder is the example folder with the built manifest as `mod.json`:

    mkdir -p <install>/mods/versus-lanes
    cp -R tools/mod_examples/versus-lanes/assets <install>/mods/versus-lanes/assets
    cp tools/mod_examples/versus-lanes/out/mod.json <install>/mods/versus-lanes/
    cp tools/mod_examples/versus-lanes/out/assets/scripts/lanes.wasm <install>/mods/versus-lanes/assets/scripts/

Enable **Versus Lanes**, open a private co-op room, and select the mod in the room. Choose **Party Parade**
under Advanced for a left/right match. Player one builds left of center and player two builds on the right.
**Twin Lanes** under Beginner uses top and bottom lanes. Each tile overlays the quantity on the
bloon and shows the price below. Locked tiles show the unlock wave instead (for example, Wave 3). For a quick local room:
`RRBTD6_COOP_HOST=1 RRBTD6_COOP_MODS=versus-lanes RRBTD6_COOP_MAP=versus-lanes-twin-lanes` before launching.

Two Windows clients matched at frame 180 on both maps. `cargo test --bin btd6-game -- stand_in` plays whole matches with both
versions of the script on made-up bloons (no game data needed: the rules, the panel's lines, locked
sends, late waves, a tie, the bonus, rejected life purchases, the result on the panel); `-- twin_lanes` and `-- mod_versus_lanes` do the same on the real game data
(the map is in the catalogue, its placement, a whole match).
