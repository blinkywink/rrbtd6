# Mod shaders: spec (2026-12-09; owner decisions applied; first slice + stage D guards built, see As built)

> **2026-12-11:** script writes to data textures and uniforms (`shader_write`, `shader_texel`, `shader_dirty`,
> `shader_uniform`) exist only in a script's presentation module (`research/mod-presentation-layer.md`); the sim
> module and Rhai no longer have them, so the "from any sim hook" and Rhai text below is history.

Owner request: mods can change how the game's own world shaders draw, ship GLSL, and pass a small
block of script data (Wasm and Rhai) to the shader as a data texture. This is a spec only. File and
line references are to branch `wasm-mods` at 3d4e2e79. Style model: `mod-api-v2.md`. "As built"
notes go at the end once stages land. The owner's answers to the first draft's questions are in
section 8 and are reflected throughout.

## 0. Decisions in one table

| Question | Decision | Why (section) |
|---|---|---|
| Whole-program swap or hooks? | Hook functions spliced into engine-owned programs at **named markers**: `vec4 rtd6_fragment(vec4 stock)` per target. **Fragment hooks only**: vertex hooks were removed (owner, 2026-12-10); a manifest naming one is refused | Programs are shared across pipelines and differ per path; the engine keeps attributes, placement and blending; markers survive regenerating shaders (1.2, 1.3) |
| Targets | `sprites`, `particles`, `map`, `post` (world only, before any UI); `models` (fragment only) later | 1.1 |
| Never swappable | All UI (text, GrayscaleUI, menu shaders, macroquad's default), outlines, gradients, translated Unity effect shaders, the sharpen pass; and any target outside a match (menu worlds) | Readability; the Mods screen must always work; no stable contract (1.1) |
| Dialect | GLSL ES 1.00 (`#version 100`) function bodies; the engine adds `#version`, precision and the prelude | The only dialect every shipped context compiles (2.1) |
| Errors | Validation, compile or link failure: that target draws the stock shader, the message goes to the log, the mod's Mods entry and a toast. Never a crash (miniquad asserts become errors) | 2.3 |
| Hangs | 15 consecutive slow frames with mod shaders drawing: that mod's switch off at once (live, no restart), a dialog names it and offers **Disable all mod shaders** / **Keep playing**; a watchdog thread covers a GPU that never returns (next launch: every mod's switch off). No separate Safe Mode (owner, 2026-12-09) | 2.4 |
| Data textures | **2D only**, RGBA8, at most 4 per mod, each side at most 1024, **16 KiB (4096 texels) per mod**; 1D is N x 1 | 3.2 |
| Script to texture | `shader_write` copies bytes at the call into a staging copy; **`shader_dirty`** marks a texel range for upload; unmarked writes are not uploaded | 3.5 |
| Update rate | Writes only from sim hooks (60 Hz at most); uploads once per rendered frame of the ranges marked since the last one | Wasm memory is in the co-op checksum, so there is no per-frame script hook (4) |
| Shader clock | `rtd6_clock`: simulation ticks plus the renderer's sub-tick fraction; one-way, nothing can read it back | 1.4 |
| Which bloon is which texel | Presentation-only Look key `slot` (`visual_show`), passed through sprite vertices' unused `normal` | 3.4 |
| Rhai | The same calls with a `Blob`; practical for a few hundred texels per update | 3.7 |
| API version | **`api_version: 2`**, additive (no api 3); the host accepts 1 and 2 as today | 3.6 |
| Hashed / saved | Nothing. Shader files travel as art (10 MiB per mod) | 4 |
| Player control | **Opt-out, one control** (owner, 2026-12-09): a mod's shaders draw with the mod; the only control is its "Use its shaders" switch on its Mods page (by mod id). No global switch, no Safe Mode, no hotkey, no pause-menu button | 5 |

## 1. Targets

### 1.1 Inventory: every shader program in the renderer

All `#version 100` unless noted. Attributes are macroquad's mesh layout
(`vendor/macroquad/src/quad_gl.rs:592-595`: `position` vec3, `texcoord` vec2, `color0` Byte4,
`normal` vec4) unless noted; `Model` / `Projection` (mat4) are on every material
(`quad_gl.rs:885-886`).

| # | Program (file:line) | Used by | Extra uniforms / samplers | Varyings | Drawn | Target |
|---|---|---|---|---|---|---|
| 1 | `SPRITE_VS` + `SPRITE_FS` (render3d.rs:49, :63) as `SPRITE_MAT` (:75) | Bloon / projectile billboards (`SpriteBatch`, render3d.rs:1186-1218, up to 800 quads per call :1163), flat sprites (:1231-1244), transparent map parts (`draw_blended`, :710-730) | `Texture` | `lowp vec2 uv`, `lowp vec4 color` | Many per frame; bloons are one atlas batch (main.rs:934) | **`sprites`** |
| 2 | same program as `ADD_MAT` (render3d.rs:93), additive | `flat_sprite_additive` (beams, :110-122), additive map parts (:723) | as 1 | as 1 | A few | **`sprites`** (`RTD6_ADDITIVE` 1) |
| 3 | same program as `OPAQUE_MAT` (render3d.rs:393), depth write | Opaque map / prop parts, streaming path (`draw_inner` :677-701, fallback :666) | as 1 | as 1 | Per part | **`map`** |
| 4 | same program, raw pipeline `Programs::plain` (static_map.rs:45) | Cached map geometry (OpenGL only, :44) | as 1 | as 1 | Per cached run | **`map`** |
| 5 | `GRAD_VS` + `GRAD_FS` (render3d.rs:364, :376), `GRAD_MAT`, `Programs::gradient` (static_map.rs:46) | Backdrop gradient parts | `Bot`, `Mid`, `Top`, `Middle` | `highp float v` | Few | No (can join `map` later) |
| 6 | `SPRITE_VS` + `UP_FS` (render3d.rs:1352) as `UP_MAT` (:1375) | Sharpened blit of the offscreen 3D view (`draw_scaled` :1384; main.rs:4988) at render scale < 1 | `Texture`, `Texel` | uv, color | Once per frame when scaled | No (`post` replaces the blit while on) |
| 7 | `TOON_VS` + `TOON_FS` (anim.rs:23, :40), `Shaders` (:84-121) | Towers, heroes, animated / tinted MOAB-class models (`draw_meshes` :1249) | `Texture` | `uv`, `color`, `mediump vec3 n` | Per model part | **`models`** (later, fragment only) |
| 8 | `PLACE` + `BODY_VS` + `TOON_FS` (instanced.rs:19, :29; built :80-104, :173), per-instance `inst` vec4 | Instanced MOAB-class bloons | `Texture` | as 7 | Per model per run | **`models`** |
| 9 | `OUTLINE_VS` / `OUTLINE_FS` (anim.rs:50, :68; instanced.rs:46) | Silhouette outlines | `Forward` | `color` | Per model part | No |
| 10 | `PART_VS` + `PART_FS` / `PART_ADD_FS` (particles.rs:1753, :1767, :1777), `material()` :1788, per (blend, add colour) :1840 | Particle systems | `Texture`, `Tint` | `uv`, `color` | Per system | **`particles`** |
| 11 | `PART_VS` + `PART_FS` as `mesh_mat` (particles.rs:2117) | Mesh parts of particle prefabs | `Texture`, `Tint` | as 10 | Few | **`particles`** |
| 12 | `SDF_VS` + `SDF_FS` (ui.rs:10, :27; :225) | All text | `P0`, `FaceColor`, `OutlineColor`, `UnderlayColor`, `U` | `color`, `highp vec2 uv` | Per text run | **Never** (UI) |
| 13 | `GRAY_VS` + `GRAY_FS` (uitree.rs:1101, :1116) | GrayscaleUI (hud.rs:793) | `Texture` | uv, color | Per widget | **Never** (UI) |
| 14 | Vignette pair (frontend.rs:523-545) | Menu backgrounds | `Parameters` | uv, color | Menus | **Never** (UI) |
| 15 | Downsample pair (menus.rs:246-265) | Blurred menu backdrop | `SourceSize` | none | On menu open | **Never** (UI) |
| 16 | Translated Unity shaders, GLSL **330** (fx.rs:119; generated by tools/assets/dxbc_glsl.py:418, :446) | Water, waterfalls, god rays, effect materials | Per asset `vs_cbN[]`, `fs_cbN[]`, `tN` | Per asset | Per material | No for now (markers make it possible later, 1.3) |
| 17 | macroquad default (quad_gl.rs:1418, :1436) | Every 2D / UI draw | `Texture` | uv, color | Everywhere | **Never** (UI) |
| 18 | macroquad `inst_shader` (quad_gl.rs:120; :878) | Instanced static meshes (`Model::draw_at`, render3d.rs:733-737) | `Texture`; `inst0`, `inst1` | uv, color | Per batch | No (could join `models`) |
| 19 | macroquad snapshotter (quad_gl.rs:163, :174), macroquad UI (vendor/macroquad/src/ui.rs:1366) | Screen grabs, debug UI | `Texture` | uv | Rare | **Never** |

Notes:
- A target is a *role*: an override replaces every pipeline of that role (`SPRITE_VS/FS` feeds
  rows 1-4; `TOON_FS` has two vertex shaders, rows 7-8), so one object never looks different by
  draw path (static map vs streamed, instanced vs CPU posed).
- **Overrides exist only during a match.** The 3D menu worlds use the same map and sprite programs
  (render3d.rs:650-653), and they draw stock: the registry is built at match load and dropped when
  the match is left.
- **UI is never swappable**, and nothing a mod changes is drawn over or after the UI: rows 12-17
  and 19 have no target, and `post` covers the 3D world pass only (1.3). The mod overlay pass
  (icons, bars, floating text, `mod_visual::draw_overlay`, main.rs:5044) and the HUD come after it
  and are not post-processed.
- No stock fragment reads `normal`; sprite vertices set it to zero (render3d.rs:115, :1201,
  :1241): a free per-vertex channel for slots (3.4).

### 1.2 Who writes the programs, and why markers

The swappable programs (rows 1-4, 7-8, 10-11) are hand-written GLSL constants in the renderer that
reproduce Unity's shaders (comments name them: `TMP_SDF`, URP Particles/Unlit, GrayscaleUI). The
game's own material shaders (row 16) are *generated*: `tools/assets/dxbc_glsl.py` translates each
Unity shader's D3D11 bytecode to GLSL 330 at extraction (fx.rs:1-5), and its output changes
whenever a shader or the translator changes. Hand-written ones change when someone fixes a look.
Either way the engine must not depend on a program's text (a line number, an offset or a code
string). It splices only at explicit markers that the program's author or generator places, and a
test fails the build when a swappable program lacks them.

### 1.3 Hook markers

A marker is a whole line in a program's source:

```
marker  := ws* "//" ws* "@rtd6-hook" ws+ NAME (ws+ VAR)? ws* EOL
NAME    := "decl" | "vertex_position" | "vertex_out" | "fragment_color"
VAR     := [A-Za-z_][A-Za-z0-9_]*          (a local of the program's main)
```

| Marker | Stage | Meaning | Engine inserts at that line |
|---|---|---|---|
| `decl` | both | after the program's own declarations, before its first function | `#line` reset, the prelude (engine uniforms, data samplers and helpers, the mod's uniforms), engine varyings, then the mod's hook file |
| `vertex_position VAR` | vertex | `VAR` (vec3) holds the position before `Projection * Model` | Nothing: mod vertex hooks were removed (2026-12-10). The splicer still accepts the marker (extracted shaders carry it) and drops the line; the engine's own programs no longer have it |
| `vertex_out` | vertex | end of `main`, after all outputs | the writes of the engine varyings (`rtd6_uv`, `rtd6_slot`, `rtd6_world`, ...) |
| `fragment_color VAR` | fragment | `VAR` (vec4) holds the final colour; the next statement writes it out | `VAR = rtd6_fragment(VAR);` |

Rules:
- Each marker a target needs appears exactly once per stage (table in 1.4); markers are comments,
  so the stock program compiles to the same thing with or without them, and the no-mod path stays
  bit-identical (6.3).
- Hand-written programs adopt them in stage A; e.g. `SPRITE_FS` becomes
  `vec4 c = texture2D(Texture, uv) * color;` / `// @rtd6-hook fragment_color c` /
  `gl_FragColor = c;` (checked pixel-equal to today's).
- `dxbc_glsl.py` emits `decl` after its declarations (before `HELPERS`), `vertex_position` /
  `vertex_out` before its final output writes, and `fragment_color o0` after the `do { } while
  (false);` body and before `fragColor = o0;` (dxbc_glsl.py:471-472), so row 16 is spliceable
  once it gets a contract (not in this spec).
- The splicer reads lines, matches only marker lines, and refuses a program with a missing,
  duplicated, unknown or misplaced (wrong stage) marker. **A missing marker never produces a
  guessed splice**: the target becomes non-swappable for this build and every mod overriding it
  gets "<target> can't be changed by mods in this game version (its shader has no
  `fragment_color` marker)". That is an engine bug, so:
- Tests: a Rust unit test parses every program constant a target lists and checks its markers;
  `tools/tests/` gets a test that `dxbc_glsl.py`'s output has them; when `local_extracted/shaders`
  is present, a test checks the generated files too.

### 1.4 Target contracts (`RTD6_API 1`)

The fragment hook is `vec4 rtd6_fragment(vec4 stock)`; its result goes out under the target's
blend. `discard` is allowed. There is no mod vertex hook (removed 2026-12-10, owner): the vertex
stage gets only the engine's `vertex_out` writes, and a manifest `vertex` key is refused.

| Target | Markers needed | Fragment inputs | Blend / notes |
|---|---|---|---|
| `sprites` | `decl`, `vertex_out`, `fragment_color` | `rtd6_uv` (vec2), `rtd6_color` (vec4: native tint, fade and the stage E mod tint already multiplied; dropping it loses them), `Texture`, `rtd6_slot` (float, -1 none), `rtd6_kind` (0 none, 1 bloon, 2 tower, 3 projectile), `rtd6_world` (vec3, Unity x / height / z) | Alpha, or additive with `RTD6_ADDITIVE` 1; depth tested, not written |
| `particles` | `decl`, `vertex_out`, `fragment_color` | `rtd6_uv`, `rtd6_color`, `Texture`, `rtd6_tint` (the `Tint` uniform), `rtd6_world` | `RTD6_BLEND` 0 alpha / 1 add / 2 premultiplied; `RTD6_PARTICLE_ADD`, `RTD6_PARTICLE_MESH` |
| `map` | `decl`, `vertex_out`, `fragment_color` | `rtd6_uv`, `rtd6_color`, `Texture`, `rtd6_world` | Opaque, depth written; transparent map parts belong to `sprites` |
| `post` | `decl`, `vertex_out`, `fragment_color` | `rtd6_uv`, `Texture` (the finished **3D world view only**, before the mod overlay and all UI), `rtd6_texel` (vec2) | Opaque blit of the world view to its screen rect. The HUD, menus, text and the mod overlay draw after it, untouched |
| `models` (later) | `decl`, `vertex_out`, `fragment_color` | `rtd6_uv`, `rtd6_color`, `rtd6_normal`, `Texture` (no `rtd6_slot` / `rtd6_kind`: only `sprites` has them) | Opaque, alpha 1; outlines unchanged |

Engine uniforms in every hook:

| Name | Value |
|---|---|
| `rtd6_clock` vec4 | x: simulation tick mod 1800, y: tick div 1800, z: sub-tick fraction 0-1, w: game speed (0 paused) |
| `rtd6_real` float | seconds since the match was loaded, mod 1800 (runs while paused) |
| `rtd6_screen` vec4 | framebuffer width, height, 1 / width, 1 / height |
| `rtd6_u[8]` vec4 | the mod's numeric uniforms (3.3) |

Helpers: `float rtd6_tick()` (= y x 1800 + x, in `highp` where the stage has it) and
`float rtd6_phase(float period_ticks)` (= fract((tick + z) / period), computed without losing
precision).

**The clock.** The tick is `Game::sim_elapsed` (game.rs:5232), the step counter the simulation
already keeps (60 per second). The sub-tick fraction is the frame loop's step accumulator
(`acc`, main.rs:1440, advanced by `get_frame_time() * speed` at :2855, drained one step at a time in
sim_thread.rs:44-61) times 60, clamped to 0-1. The renderer draws the latest finished step and
does not interpolate entity positions, so the fraction is only for smoothing a shader's own
animation between ticks. It is split into x / y because `mediump` floats (the fragment default
where `highp` is missing) hold integers exactly only to 2048; 1800 ticks is 30 seconds.
- Paused (menu open, game paused): the tick stops and the fraction stays where it was; `rtd6_real`
  keeps running. Fast forward: the tick advances several steps per frame.
- Continue after a defeat and loading a save: the tick is part of the game state and resumes from
  its saved value. The engine has no simulation rewind (co-op has no rollback; replays re-run from
  the start), so within a match the tick never goes backwards.
- **One-way:** the clock is a uniform sent to the GPU; no call returns it, and nothing reads GPU
  results back (5). Scripts have their own tick (`ctx.tick`, abi.rs `CTX_TICK`) from the
  simulation, so determinism is unaffected.

`RTD6_API` rises only when an input is renamed or removed. A mod may write `#if RTD6_API >= 2`.
The static check (2.2) refuses a hook that uses an `rtd6_` name its target lacks.

## 2. GLSL dialect, platforms, validation, cost

### 2.1 What each shipped context compiles

miniquad's GL backend passes source to the driver unchanged (`vendor/miniquad/src/graphics/gl.rs:582-655`,
`new_shader` :890-900).

| Platform | Context (vendored miniquad) | Shipped | Notes |
|---|---|---|---|
| macOS | GL 3.2 core (native/macos.rs:1016-1017), OpenGL backend (Apple default, conf.rs:80; main.rs:538 keeps it) | Yes | Every stock `#version 100` shader compiles there today |
| Windows | WGL 3.1 core, forward compatible (native/windows/wgl.rs:411-420); 2.1 only with `RRBTD6_ALLOW_GL21` (:428-431) | Yes | Same |
| Linux | GLX by default (conf.rs:63-66), 2.1 requested (linux_x11/glx.rs:326-333), drivers return a compatibility context | Yes | Wayland / EGL asks for ES 2 (egl.rs:240), not the default |
| iOS | EAGL ES 3, then ES 2 (native/ios.rs:406-410) | Private builds only | Fragment `highp` on every iOS GPU |
| Android, browser | No build in the repo (only `tools/build_ios.sh`) | No | miniquad's wasm32 path is WebGL 1, GLSL 100 only (gl.rs:846); ES 1.00 keeps both possible |
| Metal | Not used; rows 4, 8, 18 already require GL | - | Under Metal, overrides are off and stock draws, with the message of 2.3 |

Mods write **GLSL ES 1.00** functions: `texture2D`, no `texelFetch`, no integer textures. Desktop
drivers accept more than ES 1.00 allows, so the static check enforces the portable subset.
Precision: `precision mediump float;` in the fragment prelude, `highp` under
`#ifdef GL_FRAGMENT_PRECISION_HIGH` (as SDF_FS already uses, ui.rs:28). The stock `uv` varying is
`lowp` (render3d.rs:52, a step of about 1/256 on ES hardware, lost at interpolation), so the
engine's `vertex_out` writes its own `rtd6_uv` (`highp`, else `mediump`) instead of widening it in
the fragment stage; the stock code keeps reading `uv`, so `stock` is exactly the stock output.

### 2.2 Source rules (the static check)

- Files are `assets/<folder>/<file>.glsl` (three path parts, `coop/src/mods.rs:61`), UTF-8 without
  NUL; at most 16 KiB per (fragment) hook, 64 KiB of shader source per mod.
  Counted in the mod's 10 MiB.
- Refused (tokens outside comments): `#version`, `#extension`, `#include`, `#pragma`, `#line`;
  identifiers starting with `gl_` except `gl_FragCoord`, `gl_FrontFacing`, `gl_PointCoord`;
  identifiers starting with `_` (macroquad grabs the whole screen for every draw whose fragment
  source contains `_ScreenTexture`, quad_gl.rs:770); `uniform` / `attribute` / `varying`
  declarations; `while`, `do`; `texture2DLod`, `texture2DProj*`, `dFdx`-family calls; the text
  `@rtd6-hook` (a mod file can't add markers); identifiers starting with `rtd6_` that the mod
  declares, or uses but its target lacks.
- `for` loops follow ES 1.00 Appendix A: `for (int i = A; i <op> B; i += C)` with literals or
  literal `const int`s, the index not written in the body; at most 64 iterations each, 256 for a
  nest.
- At most 64 texture lookups written in a fragment hook (raised from 32, 2026-12-09) (a loop body counts once per iteration).
- `#define` / `#if` / `#ifdef` / `#else` / `#endif` allowed; macros are expanded before the scan;
  a macro redefining a keyword is refused.

The checker is a small Rust tokenizer plus a loop-header matcher: no GLSL parser, no new
dependency, deterministic.

### 2.3 Errors and fallback

Two kinds of check, one outcome:

1. **Manifest (deterministic, refuses the mod):** the `shaders` JSON, file paths, sizes, and the
   `data` / `uniforms` declarations. These decide what script calls return (3.5), so they must be
   valid on every peer; a bad one refuses the mod at load like a bad icon (mod_visual.rs:87).
2. **Per target (falls back):** the source rules of 2.2 (deterministic), the marker splice (1.3),
   then the local GPU compile and link of each pipeline of the role (the driver, the backend). Any
   failure: **that target draws the stock shader**; the mod's other targets, its scripts and the
   match carry on. Never a panic.

Where the message appears:
- **Log** (stderr and the game log): the full text, including the whole driver log.
- **Mods screen**: on the mod's entry a red line "Shader problem: <target>" and, on its page, each
  failing target's message. Kept until the next match load.
- **Toast** at match start, once per mod per match: "<Mod name>: <target> shader not used. See
  Mods for details."

Wording: "<Mod name>: <target> shader not used: <reason>". `<reason>` is one line, at most 200
characters, control characters removed: for the static check, our own sentence with the file and
line (`shaders/glow.glsl:12: while loops are not allowed`); for the driver, its first error line
as given (formats differ by vendor; a `#line 1` before the hook file makes its line numbers refer
to the mod's file), prefixed "graphics driver:"; for a missing marker, the sentence of 1.3; for an
empty log, "graphics driver: compile failed without a message".

**Crash points fixed first (stage B):** `load_shader` asserts a non-zero shader id and a log of at
least 1 byte (gl.rs:649, :670), and the link path asserts the same (:614). A driver that fails with
an empty log panics today. All three become `ShaderError`s. Stock materials keep their `.expect`
(render3d.rs:91 and others: they are the game's own); the override path follows fx.rs:133-138
(log, `None`, stock).

### 2.4 Hangs and very slow shaders

A submitted draw can't be stopped. What the game can observe, and what it does:

- **What is measurable.** The frame loop already times its CPU work (`frame_cpu`, main.rs:5895)
  and the wait in `next_frame().await` (main.rs:5898-5902), where the swap blocks while the GPU
  is behind. A **very slow** shader shows as long frames dominated by that wait; frames still
  complete, so the loop can react. A **truly hung** GPU never completes the swap (or a later
  driver call): the main thread is stuck inside the driver and the loop observes nothing.
- **The OS watchdogs.** Windows resets the GPU after about 2 s (TDR) and the process loses its GL
  context (miniquad can't recover, so the game ends or shows nothing); macOS restarts the GPU and
  usually terminates the offending app; Linux depends on the driver (amdgpu / i915 reset after
  seconds, NVIDIA may need the display server restarted); iOS's watchdog kills the app. So a true
  hang ends the process; only the *next* launch can help.

Rule for slow frames: a frame is **stalled** if it took over 200 ms, its swap wait was more than
half of that, and at least one mod override drew in it. Frames are not counted during loading,
in the first 60 frames after a match load (driver compiles), or while the window is in the
background. **15 consecutive stalled frames** (3 s or more at under 5 fps) trigger the dialog.
Where `ElapsedQuery` works (graphics.rs:925-960, desktop GL timer queries, read two frames later
without waiting) the engine also knows which target, and so which mod, took the time; otherwise it
names every mod whose override drew in those frames.

For a true hang: a **watchdog thread** gets a heartbeat from the frame loop. If no heartbeat
arrives for 3 s while mod overrides are active, it writes a small report file
(`mod_shaders_hang.json` beside the settings, atomic rename) with the mods whose overrides were
drawing, before the OS acts; a heartbeat afterwards (it recovered) removes it again. A heartbeat
gap without mod overrides writes nothing.

**The dialog** (stock UI, which mods can't change). Owner decision: "Safe Mode" is just "disable
all mod shaders", through the one per-mod switch:
- The mods that drew are switched off first (persistently) and the match's overrides are rebuilt
  without them on the next frame, so the dialog draws at normal speed and no restart is needed.
- Text: "Drawing stalled for <n> frames (<s> s) while <Mod name>'s <target> shader was in use.
  <Mod name>'s shaders are now off; turn them back on on its page in Mods."
- Buttons: **Disable all mod shaders** (every shader mod of the match switched off) / **Keep
  playing** (the others keep drawing).
- After a true hang, the next launch reads the report, switches every installed mod's shaders off,
  deletes the report and opens the dialog: "The game stopped responding last time while <...> was
  drawing. Every mod's shaders are now off; you can turn them back on, one mod at a time, on its
  page in Mods." with **OK**.

Prevention stays as before: the source rules, fragment-only data sampling, small textures, the
player's switches.

## 3. Manifest, data textures, uniforms, scripts

### 3.1 Manifest

```json
{
  "api_version": 2,
  "id": "status-glow", "name": "Status Glow", "version": "1",
  "shaders": {
    "about": "Poisoned bloons glow green and pulse with their stacks.",
    "targets": {
      "sprites": { "fragment": "shaders/glow.glsl" },
      "post":    { "fragment": "shaders/haze.glsl" }
    },
    "data": [
      { "name": "glow", "size": [1024, 1] },
      { "name": "heat", "size": [32, 32], "filter": "linear" }
    ],
    "uniforms": ["Glow", "Haze"]
  }
}
```

- `targets`: keys `sprites`, `particles`, `map`, `post` (`models` later); values
  `{ "fragment": path }`; a `vertex` key is refused ("shaders.targets.<t>.vertex: vertex hooks
  were removed; ...", 2026-12-10). Paths are under
  `assets/`, like `icons`. No UI or menu target exists.
- `data`: at most 4 textures; `name` `[a-z][a-z0-9_]{0,23}`; `size` `[width, height]` (a
  one-number `[n]` means `[n, 1]`); `filter` `nearest` (default) or `linear`.
- `uniforms`: at most 8 names `[A-Za-z][A-Za-z0-9_]{0,23}`, each a vec4, zero at start.
- `about`: at most 200 characters, shown when the player is asked to allow the shaders.
- One mod per target: if two enabled mods override the same target, the earlier in load order
  keeps it and the other gets a message (local rendering only; scripts and call results are
  unaffected). No chaining (it would need renaming each mod's identifiers: a GLSL parser).
- `modsdk.py`: `mod.shader("sprites", fragment="glow.glsl", source=...)`,
  `mod.shader_data("glow", 1024, 1)`, `mod.shader_uniform("Glow")`.

### 3.2 Data textures: 2D only

- **2D only.** A 1D table is an N x 1 texture. No 3D textures (ES 2 / WebGL 1 lack them and
  miniquad has no 3D kind: `TextureKind` is 2D or cube, graphics.rs:431-434); a mod that wants a
  volume lays it out in 2D itself.
- **Format: RGBA8 only.** miniquad has RGB8, RGBA8, RGBA16F, depth and Alpha (graphics.rs:322-329);
  RGBA16F uploads as `GL_FLOAT` (gl.rs:96), which ES 2 doesn't take, and float textures on ES 2 /
  WebGL 1 are an optional, often unfilterable extension. Bytes are what scripts write; the prelude
  unpacks (3.3).
- **Dimensions:** width and height each 1-1024 (1024 is the GL 3 minimum `MAX_TEXTURE_SIZE`; every
  shipped context is GL 3 or iOS, which has more; ES 2's minimum is only 64, so a future ES 2 port
  would check the limit at load and fall back per 2.3), and width x height at most 4096 texels.
  So: up to 1024 x 1 as a 1D table, 64 x 64 square, 1024 x 4 wide.
- **Budget: 16 KiB per mod** (4096 RGBA8 texels over its up to 4 textures). No pool shared between
  mods (one mod can't make another fail); a room has at most 16 data mods, so 256 KiB at worst.
  Why not the suggested 1-2 KiB: the main use is one texel per entity, and the look limit is 4096
  (mod_visual.rs:24); 16 KiB uploads in well under a millisecond and costs the same as one 64 x 64
  sprite.
- **Sampling:** clamp to edge, no mipmaps (also ES 2's non-power-of-two rule), the declared
  filter. Fragment stage only (ES 2 may have no vertex texture units); `Texture` + 4 data = 5
  samplers, under ES 2's minimum of 8.

### 3.3 What the prelude declares

For each data texture `name` (index k), fragment stage only:

```glsl
uniform sampler2D rtd6_d<k>;      // engine names; mods use the helpers
uniform vec4 rtd6_dsize<k>;       // width, height, 1 / width, 1 / height
vec4 name_at(vec2 ij);            // texel (i, j); outside -> vec4(0)
vec4 name_slot(float i);          // texel i in row-major order (i % width, i / width)
vec4 name_uv(vec2 uv);            // sampled at uv (0-1) with the declared filter
```

`name_at` is `texture2D(s, (ij + 0.5) * size.zw)` (no `texelFetch` in ES 1.00); index arithmetic
stays under 1024 per axis, exact in `mediump`.
Unpacking helpers: `rtd6_byte(x)` (0-1 -> 0..255), `rtd6_u16(vec2 lohi)`, `rtd6_unorm16(vec2)`,
`rtd6_s8(x)`, `rtd6_hsv(vec3)`. Uniforms: `uniform vec4 rtd6_u[8];` and `#define Glow rtd6_u[0]`
per declared name.

### 3.4 Entity slots

Sprites are batched (800 quads per call), so a per-entity uniform would break batches. Instead:
- `visual_show` / `show` takes a new key `slot` (0-4095, api 2): presentation-only, per (entity,
  mod), stored in the `Look` (mod_visual.rs:101) like `tint`, pruned with it, counted in the same
  per-mod look share, never hashed. `Look::parse` (:114) learns the key.
- When the entity is drawn in a target whose override belongs to that mod, the engine writes
  `normal = vec4(slot + 1, kind, 0, 0)` into its vertices (`SpriteBatch::billboard_uv`,
  render3d.rs:1192, gets a `slot_next` like `shift_next` :1182; the bloon loop computes it beside
  `mod_tint`, main.rs:3714). Without an override the write is skipped.
- `models` (later): a per-draw uniform on the CPU-posed path, a per-instance float on the
  instanced path (instanced.rs:96-101).
- The shader reads the texel with `name_slot(rtd6_slot)`.

### 3.5 Writes, dirty marking and uploads

- **`shader_write`** (from any sim hook) copies bytes into the mod's staging copy of the texture
  (`Runtime::shaders`, beside `Runtime::visuals`: not hashed, not saved). It does **not** mark
  anything for upload.
- **`shader_dirty(id, first_texel, count)`** marks a range of texels (row-major order; `count` 0
  means the whole texture) for upload. Marks accumulate per texture as one covering range (the
  union's first and last texel) until the renderer uploads.
- **Unmarked writes** stay in the staging copy and reach the GPU only when a later mark covers
  them. Writing without marking is how a script prepares several updates and publishes them
  together.
- **Upload cadence:** once per rendered frame, before the world pass, the renderer uploads each
  marked range and clears the mark: one `update_part` (vendor/macroquad/src/texture.rs:790) of the
  rows the range spans, or of the exact span if it is within one row. At most the whole texture
  per frame (16 KiB per mod). Several sim steps in one frame (fast forward): their marks are
  merged, the latest bytes win. A paused game uploads nothing new.
- Uniforms (`shader_uniform`) take effect on the next frame; 8 vec4s are sent every frame, no
  marking.
- Every texture starts zeroed at match start, after Continue and after loading a save. Scripts
  refill and mark in `on_new_game` / their next tick.
- Copy, not shared live memory: the owner's API 2 rule "Rhai and Wasm expose the same functions
  with the same timing" (mod-api-v2.md:19) can't hold for a view into Wasm memory, and a live view
  would read hashed memory outside any hook. The SDK's buffer type makes it feel shared (3.6).
- Per mod per step at most 64 KiB written; past that a write is refused (status 2). Marks are
  free of a byte limit (they move no bytes).
- Overrides off, a mod switched off, headless: calls behave identically (same statuses, same fuel); the
  staging copy is simply not uploaded.

### 3.6 ABI: additive in api_version 2

Decision (owner): **no api 3.** Shaders are part of `api_version: 2`, added without changing
anything existing.
- The host accepts 1 and 2 as today (`coop/src/mods.rs:96` unchanged). `shaders` in a manifest
  needs `api_version: 2` (an api 1 manifest with it is refused, as `icons` are,
  mod_visual.rs:74).
- The new imports carry `/// Needs api_version 2` in `abi.rs` (the host test parses it, abi.rs:22-23);
  `API_VERSION_MAX` stays 2. An api 2 mod without `shaders` is unaffected: the calls on a mod with
  no declarations return "refused" (2).
- Older builds: a manifest with `shaders` fails their `deny_unknown_fields` (modding.rs:16) and a
  module importing `shader_*` fails their link check, both with the existing load errors. Co-op
  already requires identical builds (README "Private co-op"), so no room mixes them.
- Docs site: the API selector stays 1 / 2 (website/build_docs.py `[[api2]]` blocks, `PAGE_API`);
  the new "Shaders" page is an API 2 page. GLSL blocks show for both languages; the script parts
  use `[[rhai]]` / `[[wasm]]` blocks under the Language selector, like the other API 2 pages.

Imports:

```rust
/// Needs api_version 2. The id of a manifest `shaders.data` texture (0-3) or `shaders.uniforms`
/// name (16-23); u32::MAX if not declared. Look names up once.
#[link_name = "shader_id"] pub(crate) fn host_shader_id(name: *const u8, len: usize) -> u32;
/// Needs api_version 2. Copies `len` bytes from guest memory into data texture `id`'s staging
/// copy at byte `offset` (texel = offset / 4, row-major). Not uploaded until marked with
/// `shader_dirty`. 1 fuel per byte. Returns 0 done, 2 refused (unknown id, out of range, over
/// the per-step limit). Never depends on whether this player draws the shader.
#[link_name = "shader_write"] pub(crate) fn host_shader_write(id: u32, offset: u32, ptr: *const u8, len: usize) -> u32;
/// Needs api_version 2. Marks `count` texels from `first` (count 0: all) of texture `id` for
/// upload on the next frame. Returns 0 done, 2 refused.
#[link_name = "shader_dirty"] pub(crate) fn host_shader_dirty(id: u32, first: u32, count: u32) -> u32;
/// Needs api_version 2. Sets uniform `id` to (x, y, z, w); NaN or infinity refused. Returns 0 / 2.
#[link_name = "shader_uniform"] pub(crate) fn host_shader_uniform(id: u32, x: f32, y: f32, z: f32, w: f32) -> u32;
```

Plus the Look key `slot` through the existing `visual_show` (abi.rs:143).

SDK (`tools/modsdk-rs`, module `shader`):

```rust
pub mod shader {
    /// A data texture mirrored in a static buffer of N bytes, with its own dirty range.
    pub struct Data<const N: usize> { id: u32, bytes: [u8; N], lo: usize, hi: usize }
    impl<const N: usize> Data<N> {
        pub const fn new() -> Self;
        pub fn texel(&mut self, i: usize, rgba: [u8; 4]);    // writes the buffer, widens the range
        pub fn bytes_mut(&mut self) -> &mut [u8; N];           // the whole buffer becomes dirty
        /// `shader_write` of the dirty bytes, then `shader_dirty` of the same texels; clears the range.
        pub fn flush(&mut self, name: &str) -> u32;
    }
    pub fn uniform(name: &str, v: [f32; 4]) -> u32;
    pub fn pack_u16(v: u16) -> [u8; 2];
    pub fn pack_unorm16(v: f32) -> [u8; 2];
}
// visual::Look gains `.slot(n: u16)`.
```

### 3.7 Rhai

| Rhai | Wasm |
|---|---|
| `shader_write("glow", offset, blob)` -> status | `shader_write(id, offset, ptr, len)` |
| `shader_texel("glow", i, r, g, b, a)` -> status (a 4-byte write, not marked) | SDK `Data::texel` |
| `shader_dirty("glow", first, count)`, `shader_dirty("glow")` (all) -> status | `shader_dirty(id, first, count)` |
| `shader_uniform("Glow", [x, y, z, w])` -> status | `shader_uniform(id, x, y, z, w)` |
| `show(r, #{slot: 3})` | `Look::new().slot(3).show(r)` |

Same statuses, timing and marking rules. Cost: one operation per call plus one per 16 bytes copied
(as query candidates, mod-api-v2.md "Stage B as built"). `Blob` exists (mod_runtime.rs:352; arrays
up to 8192, :327). Filling a blob in a loop costs about 3-4 operations per byte (estimate), so a
full 16 KiB rewrite does not fit the 30,000 per callback; a few hundred `shader_texel` calls do
(estimate: 256 texels on the order of 1,500 operations). Rhai is for a few hundred texels per
update; per-tick rewrites of thousands are a Wasm job. Measured in stage C; the docs give the
figures.

## 4. Determinism and co-op

- Shaders, data textures, marks, uniforms, slots and the clock are presentation only: nothing of
  them is in `coop_digest`, saves, replays or the simulation. What is hashed is unchanged (Wasm
  memory and globals, mod_wasm.rs:109-134; Rhai state; mod slots).
- Call results and fuel depend only on the arguments, the manifest and per-step counts, never on
  whether this player turned the shaders off, whether they compiled, the GPU or a headless
  run: the stage E rule (mod_visual.rs:1-4). Reading guest memory for the copy doesn't change it.
- No per-frame script hook: frames differ per peer, and statics a frame hook touched would enter
  the hashed memory differently on each.
- The clock is one-way (1.4), and no GPU result is read back (5).
- Peers render differently when their GPUs or choices differ; that is fine and documented.
- Transport: shader files are `assets/` files, sent like model art and icons (hash-listed, up to
  128 files / 32 MiB per room, each mod under 10 MiB), not inline in the 24 KiB room manifest text.
  The manifest checks run on every peer's room copy, so the mod is in the room for everyone or
  refused. A peer whose driver refuses a hook draws stock and gets the message.

## 5. Security, abuse, accessibility

- **Reach:** GLSL has no file, network, clock or process access. Only the draw's `Texture` and the
  mod's data textures are bound; `_ScreenTexture` is refused, so a hook can't read the rest of the
  screen; `post` sees the world view only. No GPU result reaches scripts or the simulation.
- **Driver attack surface:** a hostile GLSL file could crash a driver. Browsers put ANGLE's
  validator in front; we don't ship one. Mitigations: the strict subset (not a full validator),
  size caps, the per-mod switch, the stall dialog.
- **Hangs and slowness:** 2.4. **Texture limits:** 3.2, declared and allocated once.
- **Driver bugs / precision:** stock code is unchanged; a broken hook falls back (2.3).
- **Readability:** a mod can make the world unreadable or strobe, but never the UI: no UI program
  has a target, `post` covers only the world view, and the overlay, HUD and menus draw after it.
  So the Mods screen is always usable, and it is the switch:
  - **Opt-out, one control (owner decisions, replacing the first draft's opt-in):** a mod's shaders draw while
    the mod is enabled. Its page has a "Use its shaders" switch (keyed by mod id; a new version of
    a shader keeps the choice) and its list entry a "Shaders" / "Shaders off" tag. The choice is
    local (settings `mod_shaders_mod_off`), also in co-op, and never blocks joining. Why opt-out
    is safe enough: enabling the mod is already a choice; the UI and the Mods screen can never be
    drawn by a mod, so the switch is always reachable; a broken hook falls back to stock (2.3); a
    slow one trips the stall dialog, which switches it off at once, and after a hang the next
    launch switches every mod's shaders off (2.4); a mod switched off stays off until the player
    switches it on again. There is no global switch and no Safe Mode: the per-mod switch is the
    only control.
  - The first draft's hotkey and pause-menu button are dropped: with the UI out of reach of mods,
    the Mods screen is always reachable and readable, and the stall dialog covers the case where
    the game becomes too slow to navigate.

## 6. Rendering integration plan

### 6.1 Engine changes

- `renderer/src/mod_shaders.rs` (new): manifest types, the static checker (2.2), the marker
  splicer (1.3), prelude generation, limits, and `Staging` (bytes, marks, uniforms, per-step
  counts) in `Runtime`.
- Markers in the hand-written programs (render3d.rs, particles.rs, anim.rs, instanced.rs,
  static_map.rs uses render3d's) and in `tools/assets/dxbc_glsl.py`'s output.
- `ShaderRegistry` (renderer, thread-local, built at match load, dropped on leaving it): per target
  the compiled override materials / raw pipelines for each pipeline of the role, the data
  textures, the error messages, and a `Cell<bool>` read at the swap points.
- Swap points: render3d.rs `draw_sprite_geometry` (:128), `flat_sprite_additive` (:117),
  `draw_blended` (:723-725), `OPAQUE_MAT` uses (:666, :680); static_map.rs `Programs::shared`
  (:42-51); particles.rs `material()` (:1788), `mesh_mat` (:2117); later anim.rs `Shaders`
  (:84-121) and instanced.rs `Program::new` (:173).
- `post`: while a post hook is on, the **3D world pass** renders into the offscreen target used for
  render scale (main.rs:3037-3060), and the blit uses the override instead of `draw_scaled`
  (main.rs:4988), before the mod overlay (main.rs:5044) and the HUD. MSAA: that target is
  single-sampled (main.rs:3041) while the window uses `adv.msaa` (default 4: advanced.rs:79,
  main.rs:536); the post path uses a multisampled target resolved before the blit where miniquad
  reports `resolve_attachments` (gl.rs:836), else it runs without MSAA and the mod's page says so.
- Slots: `SpriteBatch::slot_next`, the draw loops (main.rs:3714-3750), `mod_visual::Look::slot`.
- Clock: the frame loop passes `sim_elapsed`, `acc` and `speed` to the registry each frame.
- Imports: `mod_wasm.rs` linker, `mod_runtime.rs` Rhai functions, `mod_refs::Api` shared logic,
  `abi.rs` + `lib.rs`, `modsdk.py`.
- Guards: frame-loop stall counter (main.rs:5895-5902), watchdog thread, dialog, Safe Mode
  setting and `--safe-mode-shaders`, Mods-screen permission, messages and banner.
- `vendor/miniquad/src/graphics/gl.rs:614, :649, :670`: asserts become errors.

### 6.2 Stages

| Stage | Content | Proof | Estimate |
|---|---|---|---|
| A | `mod_shaders.rs` (manifest, static checker, contracts, prelude), markers in the hand-written programs and in `dxbc_glsl.py`, the marker tests, `modsdk.py` helpers | Unit tests: every rule of 2.2, contract names per target, macro expansion, loop counts, size limits; marker tests (missing / duplicate / wrong stage -> non-swappable with the 1.3 message, never a splice); stock programs with markers pixel-equal to before | 2 days |
| B | Registry, splice, GPU compile with fallback, the three miniquad asserts, error messages (log, Mods screen, toast); `sprites`, `particles`, `map` | `RRBTD6_RENDER_CHECK` pixel checks (as `verify_sprite_submission`, render3d.rs:176): identity hook (`return stock;`) equals stock; a broken hook falls back with the message; a forced empty-log failure doesn't panic; menu worlds draw stock | 2 days |
| C | Data textures, `shader_write` / `shader_dirty` / `shader_uniform`, `slot`, the clock, Wasm + Rhai, SDK | `game/` tests: writes never change `coop_digest`; same statuses and fuel with no renderer; unmarked writes not uploaded, merged marks upload once; per-step limit; Rhai cost measured; a pixel check reading a slot's texel; clock stops when paused | 2 days |
| D | Stall detection, watchdog thread, dialog, Safe Mode (setting, file, relaunch flag, banner, permission reset), opt-in UI, global switch | A test hook made slow (64 iterations x 32 lookups at full screen) trips the dialog and names the mod; a simulated missed heartbeat writes the Safe Mode file; `--safe-mode-shaders` starts with no overrides | 2 days |
| E | `post` (offscreen world pass, MSAA resolve, blit before overlay and HUD) and `models` (anim.rs + instanced.rs, per-instance slot) | Identity hooks pixel-equal to stock on both model paths (`RRBTD6_INSTANCE_CHECK` style); with `post` on, the HUD pixels equal the no-post frame | 2 days |
| F | User docs (website "Shaders" API 2 page, `mods/README.md`), the example mod, `abi.rs` header test | `abi_header_matches_host_imports` passes; the example builds and runs on Mac and Windows | 1 day |

About 11 days. A and C touch mod code and the runtime; B, D and E touch render and frame-loop
paths shared with everything.

### 6.3 No-mod cost

Zero and bit-identical: markers are comments; without an override the swap points read one
`Cell<bool>` and bind the same stock material in the same order; no extra uniforms, varyings,
vertices, passes or threads (the watchdog thread starts only when an override is active). Proof
per stage: `RRBTD6_RENDER_CHECK` pixel checks equal before / after, `frame_bench.rs` within noise,
the `mod_free_*` digest tests unchanged.

### 6.4 Risks

- Drivers accepting what ES 1.00 forbids differently: covered by the static subset; residual
  vendor differences fall back per target.
- A true GPU hang still ends the process; the watchdog report only makes the next launch safe.
- `post` costs an offscreen pass and, with MSAA, a resolve; measured in stage E.
- Marker drift in regenerated shaders: caught by the tests, not at a player's runtime.

## 7. Worked example: status glow

A Wasm mod with a `poison` status makes poisoned bloons glow, pulsing faster with more stacks.
Folder `mods/status-glow/`.

`mod.json` (excerpt):

```json
{
  "api_version": 2, "id": "status-glow", "name": "Status Glow", "version": "1",
  "statuses": [{ "id": "poison", "on": "bloon", "duration": 5.0, "max_stacks": 8,
                 "reapply": "add_refresh", "tick": 1.0, "tick_damage_per_stack": 1 }],
  "shaders": {
    "about": "Poisoned bloons glow and pulse with their stacks.",
    "targets": { "sprites": { "fragment": "shaders/glow.glsl" } },
    "data": [{ "name": "glow", "size": [256, 1] }],
    "uniforms": ["Glow"]
  }
}
```

`assets/shaders/glow.glsl`:

```glsl
// glow texel: r = stacks / 8, g = seconds left / 5, b = pulse phase offset, a = 255 when used.
vec4 rtd6_fragment(vec4 stock) {
    if (rtd6_kind != 1.0 || rtd6_slot < 0.0) return stock;   // bloons with a slot only
    vec4 g = glow_slot(rtd6_slot);
    if (g.a == 0.0) return stock;
    float period = 60.0 - 45.0 * g.r;                         // ticks per pulse: faster with stacks
    float pulse = 0.5 + 0.5 * sin(6.2832 * (rtd6_phase(period) + g.b));
    float edge = 0.0;                                         // rim from the sprite's own alpha
    for (int k = 0; k < 4; k++) {
        float a = float(k) * 1.5708;
        edge += 1.0 - texture2D(Texture, rtd6_uv + vec2(cos(a), sin(a)) * 0.004).a;
    }
    vec3 col = Glow.rgb * (0.4 + 0.6 * pulse) * (0.5 + 0.5 * g.g);
    return vec4(stock.rgb + col * (0.35 + edge * 0.25) * stock.a, stock.a);
}
```

The pulse runs on the simulation clock, so it stops while paused and speeds up on fast forward.

`src/lib.rs` (excerpt):

```rust
use rtd6::{entity::Ref, query::Query, shader, status, visual::Look};

static mut GLOW: shader::Data<{ 256 * 4 }> = shader::Data::new();

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() { shader::uniform("Glow", [0.3, 1.0, 0.35, 1.0]); }

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {             // manifest tick_interval: 6 (10 times a second)
    let mut hits = [0 as Ref; 256];
    let n = Query::bloons().status("poison").run(&mut hits).unwrap_or(0);
    let glow = unsafe { &mut *core::ptr::addr_of_mut!(GLOW) };
    glow.bytes_mut().fill(0);             // whole buffer dirty: last update's slots are cleared too
    for (i, &r) in hits[..n].iter().enumerate() {
        let stacks = status::stacks(r, "poison").unwrap_or(0);
        let left = status::time_left(r, "poison").unwrap_or(0.0);
        let phase = (rtd6::entity::id(r) % 251) as u8;           // stable per bloon
        glow.texel(i, [(stacks * 32).min(255) as u8, (left / 5.0 * 255.0) as u8, phase, 255]);
        Look::new().slot(i as u16).seconds(0.2).show(r);         // same hook: slot and texel agree
    }
    glow.flush("glow");                   // shader_write + shader_dirty: uploaded next frame
}
```

Slots are re-dealt each update (the query index), so there is no free list; `seconds(0.2)` lets a
bloon that is no longer poisoned lose its slot by itself. Cost per update: one query at 10 fuel per
bloon *examined* (every live bloon: about 25,000 fuel at 2,500 bloons, mod-api-v2.md "Query
cost"), 256 `show` calls, two status reads per match, 1,024 fuel for the copy; far under the
1,000,000 per call. Rhai: the same loop with `shader_texel`, `show(r, #{slot: i, seconds: 0.2})`
and one `shader_dirty("glow")`; an estimated 3,000-5,000 operations at 256 matches (measured in
stage C), under the 30,000 per callback.

A heat-haze variant uses `post` (world only; the HUD stays sharp) with a 32 x 32 `heat` texture
(`filter: linear`) the script fills from fire towers' positions each round and marks once:
`rtd6_uv + heat_uv(rtd6_uv).r * sin(6.2832 * rtd6_phase(40.0) + rtd6_uv.y * 60.0) * 0.004`.

### Docs pages

Website page "Shaders" (API 2; Rhai / Wasm blocks for script parts) and `mods/README.md`
"Shaders (`api_version: 2`)":
1. What a shader mod can do: the targets with one picture each, world only and never the UI, the
   player must allow it, presentation only, can look different on other players.
2. Manifest `shaders` and the file rules, with every refusal message.
3. Hooks, the contract table, the engine uniforms and the tick clock, `RTD6_API`.
4. Data textures: 2D sizes, the helpers, slots, write / mark / upload timing, zeroed on load, the
   cost; Rust `shader::Data`, Rhai `shader_texel` / `shader_dirty`.
5. Errors (where they show, what they say), the stall dialog and Safe Mode, the permission
   switches.
6. The worked example in full (`tools/mod_examples/status-glow`).

## 8. Decisions (owner, 2026-12-09)

1. **API version:** fold into `api_version: 2`, no api 3. Additive: api 2 mods may declare
   `shaders`; the new imports are "Needs api_version 2"; the host accepts 1 and 2 as today; the
   docs API selector stays 1 / 2 (3.6).
2. **Textures are 2D only.** No 3D textures or slice atlases; 1D is N x 1. Budget 16 KiB (4096
   RGBA8 texels) per mod; each side at most 1024 (3.2).
3. **Errors:** a validation, compile or link failure falls back to the stock shader for that
   target and shows a message in the log, the mod's Mods entry and a toast; never a crash; the
   three miniquad asserts become errors (2.3).
4. **Hangs:** 15 consecutive stalled frames open a dialog naming the mod and offering Restart in
   Safe Mode (persisted setting, relaunch flag, re-enable from the Mods screen); a watchdog thread
   covers a true hang. Hotkey and pause-menu button dropped (2.4, 5).
5. **Shader clock in simulation ticks** with the sub-tick fraction; one-way (1.4).
6. **Hooks at named markers**, never at fixed lines or code strings; hand-written and generated
   programs carry the same markers; a missing marker makes the target non-swappable with an
   error, tested at build time (1.3).
7. **Dirty marking:** `shader_write` stages, `shader_dirty` marks texel ranges; only marked ranges
   upload, once per frame (3.5). Same in Rhai.
8. **UI is never swappable; `post` applies to the 3D world only**, before the overlay and UI (1.1,
   1.4).

Earlier defaults kept: 16 KiB per mod with no shared pool; no per-frame presentation script; the
in-house static checker rather than a full validator; the target set; load order on conflicts;
hooks rather than whole programs.

## As built

### First slice (2026-12-09): stage A + the stage B core, `sprites` fragment only

Built end to end for one target; everything else in A-F is still open.
- **Markers** (`render3d.rs` `SPRITE_VS` / `SPRITE_FS`): `decl` + `vertex_out` in the vertex
  program, `decl` + `fragment_color gl_FragColor` in the fragment one. Deviation from 1.3: the
  `fragment_color` VAR is `gl_FragColor`, placed *after* the existing write (the hook line is
  `gl_FragColor = rtd6_fragment(gl_FragColor);`), because the spec's `vec4 c` rewrite changes the
  stock text. With markers only as extra lines, `stock()` (marker lines removed) is **byte for
  byte** the old program; `sprite_vs()` / `sprite_fs()` feed every stock consumer (SPRITE_MAT,
  ADD_MAT, OPAQUE_MAT, UP_MAT, static_map's raw pipeline). Test
  `mod_shaders::marker_tests::stock_sprite_program_is_byte_identical` holds the old literals.
  No `vertex_position` marker yet (it needs a `vec3` local = a code change), so vertex hooks fall
  back with the 1.3 message. Markers a hook needs are checked per hook kind (fragment: `decl`,
  `vertex_out`, `fragment_color`), not "all four".
- **`renderer/src/mod_shaders.rs`**: marker parser / splicer (refuses unknown, duplicate,
  wrong-stage, malformed lines), the 2.2 checker (comment stripping, directive allow-list, token
  scan, object- and function-like macro expansion with argument substitution, Appendix A loop
  headers with const ints, nest product, lookups x loop iterations, hook-function presence,
  `rtd6_` names: declared / not in this build / unknown; the raw text `_ScreenTexture` anywhere,
  comments included, since macroquad's screen grab is a substring test), manifest types + `validate` +
  `check_files`, `sprite_program` (prelude, `#line 0` so driver lines are the mod file's: macOS
  confirmed GLSL ES 1.00's "next line is n+1"), the registry (thread-local, keyed by the
  `Arc` in `Game::mod_shaders`, built on the first world pass of a new match), `begin_world` /
  `end_world` around the world pass in main.rs (menu worlds, overlay and HUD draw stock),
  `sprite_override` read by `render3d::with_sprite_mat` (flat additive sprites, sprite geometry,
  `draw_blended`); `verify_sprite_submission` stays stock.
- **sprites inputs in this build:** `stock`, `rtd6_uv` (own highp varying), `rtd6_color`
  (`#define` of the stock `color` varying), `Texture`, `rtd6_world` (Model x position, z negated),
  `RTD6_API` 1, `RTD6_ADDITIVE`. `rtd6_slot` / `rtd6_kind` / clock / screen / helpers are refused
  as "not available ... in this game version" until stage C.
- **Manifest:** `shaders { about, targets }` (api 2). `data` / `uniforms` are refused ("needs a later
  version"); `models` is an unknown target. `particles` / `map` / `post` load and fall back with
  "... has no `decl` marker". Files: `assets/<folder>/<file>.glsl`, caps 16 / 8 / 64 KiB, UTF-8 no
  NUL, folder named after the id; counted by `mod_bytes` (test). A shader-only mod does not go
  through `game_json` (the game data stays untouched): `modding::shader_decls` fills
  `GameData::mod_shaders` in `game_data` (main.rs); a content mod's `compile` carries them, and
  `room_json` (co-op) requires the hook files in the room's assets. `GameData` /
  `Game::mod_shaders` carry `Decl { owner, name, targets }`: not in `coop_digest`.
- **Errors:** miniquad `gl.rs` asserts (create shader / program, empty log) are `ShaderError`s, and
  failed shaders / programs are deleted. Messages go to stderr and to the mod's Mods-screen page
  ("SHADER PROBLEM", `mod_shaders::problems`), kept until the next match load. One mod per target
  in load order, also when the first one fails (spec wording). **No toast yet** (the game has no
  toast system), no red line on the list entry, no permission switch.
- **SDK / docs:** `modsdk.py` `Mod.shader_hook(target, fragment, vertex=, about=)`; example
  `tools/mod_examples/sprite-tint` (Rust + Python tests); `mods/README.md` "Shaders",
  `mods/mod.schema.json` `shaders`, website page "Shaders" (API 2).
- **Seen on macOS** (autotest screenshots, temporary root): a solid-blue hook turns the bloons blue
  while Quincy, the map, particles and HUD stay stock; a hook with an undeclared name logs the
  driver line (`ERROR: 0:2: ...`) and draws stock; no panic.
- Next: see the second pass below.

### Second pass (2026-12-09): permission, messages, stall detection, watchdog, Safe Mode (stage D)

- **Player switches (5), opt-out since the third pass:** `renderer/src/shader_guard.rs`. Settings
  `mod_shaders_mod_off` = `{mod id: true}` for mods the player turned off (by id only: a changed
  file keeps the choice); `mod_shaders_off` is the global switch. The registry (`mod_shaders::sync`)
  builds nothing in Safe Mode, with the global switch off, or for a mod switched off. Co-op:
  always the local settings; a peer who turned them off draws stock. Mods screen
  (`mod_browser.rs`): a SHADERS section on a shader mod's page (`about`, switches "Use its
  shaders", "Mod shaders", and "Safe Mode" while it is on); the list entry's summary starts with a
  "Shaders" tag, "Shaders off" (yellow) when off. (The second pass's opt-in, keyed by a files hash,
  with an "allow" toast, is gone.)
- **Messages (2.3):** toast at match load per failing mod ("<Mod>: <target> shader not used. See
  Mods for details."; `Hud::draw_shader_guard`, top centre, 6 s, at most 3). Red list line "Shader
  problem: <target>". Problems = the last match load's, else `mod_shaders::static_problems`
  (markers + 2.2 check, no GPU), so they show before any match.
- **Stall (2.4):** `shader_guard::Detector`: stalled = an override drew (`mod_shaders::take_drew`),
  window not minimized / unfocused, more than `WARMUP_FRAMES` 60 after a match's overrides were
  built, frame > 200 ms, `next_frame` wait > half the frame. 15 in a row: mod shaders off for the
  run, then the dialog. Any good frame resets. Loading screens are a different loop (no
  measurement there). A window drag or a debugger stop is one long frame, so it is never a run.
  Only `sprites` exists, so the culprit is always known: no timer queries. Test hook
  `RRBTD6_SHADER_STALL_TEST=<ms>` (frames where a mod shader drew report that time).
- **Watchdog:** a thread started by the first frame an override draws. `pace` and the loading
  loop call `beat_idle`, and a match frame calls `heartbeat(active, mods)`. A gap over 3 s with
  `active` writes `mod_shaders_safe_mode.json` (beside the settings, atomic). A heartbeat after
  that removes it again: a window drag or a long load recovered. `shader_guard::startup` (launch)
  folds the file into the settings: Safe Mode on, the named mods' own switch turned off (kept
  off after Safe Mode ends, so the others draw again without the culprit), and the dialog. Test hook `RRBTD6_SHADER_HANG_TEST=<s>`: the main thread stops, then the process exits.
- **Dialog:** a CommonPopup (`RejoinPopup` with `ask_ok` for one button). It is drawn last in the
  front end and in matches. Input under it is blocked through `ModUi::modal` and the front end's
  `block_input`. **Restart in Safe Mode** sets `mod_shaders_safe_mode`, records the mods and
  switches them off, then spawns `current_exe` with the same arguments plus
  `--safe-mode-shaders` and exits. It leaves as closing the window does: no extra save. iOS only
  gets a toast. **Keep playing** = off for this run only.
- **Seen on macOS (autotest screenshots):** (second pass, opt-in) a not-allowed mod drew stock and toasted; the stall test
  opens the dialog after 75 frames; the hang test writes the file after 3 s and the next launch
  opens "Safe Mode" with the mod named, permission withdrawn (now: switched off), file removed. The Mods page shows the
  switches and the red line. The slowest hook the rules allow (256 iterations of transcendental
  math + 32 lookups) ran at 60 fps on this Mac's bloon sprites, so a real stall wasn't seen.
- Still open: targets other than `sprites` (particles, map, post, models), vertex hooks, data
  textures, uniforms, slots, the clock; Windows / Linux visual checks.

### Third pass, part 2 (2026-12-09): every target of the first set, vertex hooks, generator markers

- **Builder:** `mod_shaders::hooked(Program, fragment, vertex)` for every target; `programs_of`
  lists each role's programs (sprites / map / post: `SPRITE_VS` + `SPRITE_FS`; particles:
  `PART_VS` + `PART_FS` / `PART_ADD_FS`; models: `TOON_VS` + `TOON_FS` and the instanced
  `#version 100` + `PLACE` + `BODY_VS`). Tests: every program's stock text equals the pre-marker
  literal (ad97ff64), every target has its markers, hooks splice into every program, stock lines
  stay in order.
- **`vertex_position` deviation:** the VAR is the attribute `position` (it can't be assigned), and
  the marker is the first line of `main`. With a vertex hook the engine inserts `vec3 rtd6_p =
  rtd6_vertex(position);` and `#define position rtd6_p`, so the stock lines stay byte for byte and
  the rest of `main` (including `rtd6_world`) uses the moved position. Vertex hook functions go at
  `decl` in the vertex stage.
- **Swap points:** `particles.rs` (each of the 7 variants (blend x add colour, mesh) built at
  load; `Tint` is set on overrides for every variant so `rtd6_tint` holds); `render3d`
  `with_opaque_mat` and `static_map` (the raw pipeline is rebuilt from `raw_override` per registry
  generation and checked at load by compiling it once); `anim::draw_meshes` per cull and
  `instanced.rs` body programs (raw, per generation). A role is built for every program or for
  none (a failure in any of them falls back for the whole target).
- **`post`:** `begin_world` returns whether it is on; the world pass then goes to the offscreen
  target (single-sampled: no MSAA while on) and `mod_shaders::draw_post` blits it with the hook
  (uniform `rtd6_texel`) before the overlay and the HUD. At render scale 1 the offscreen camera
  keeps the window's map viewport (`world_viewport`), so post frames the world exactly as the direct
  path. (The render-scale path keeps its old full-target framing, unchanged.)
- **Generator:** `tools/assets/dxbc_glsl.py` emits `decl` (before `HELPERS`), `vertex_position
  position` (first in `main`), `vertex_out` (last in `main`) and `fragment_color o0` (before
  `fragColor = o0;`). `tools/tests/test_dxbc_glsl_markers.py` translates a small program and
  checks every marker and its place, and checks extracted `local_extracted/shaders/*.json` that
  carry markers (extractions before this have none and are skipped). Row 16 still has no target.
- **Seen on macOS:** a test mod with every target colours the bloons (sprites), the path (map),
  Quincy (models) and the falling leaves (particles); a post hook greys and blurs the world with the
  HUD untouched; `tools/mod_examples/world-look` draws its grade and vignette.
- Not done: `models` slots (stage C's per-instance slot), MSAA resolve for `post`.

### Simplification (2026-12-09, owner): one control, no Safe Mode

Supersedes the Safe Mode and global-switch parts of the second and third passes above. The only
player control is the mod's "Use its shaders" switch (`mod_shaders_mod_off`). Removed: the global
"Mod shaders" switch, the Safe Mode setting, banner and switch, `--safe-mode-shaders` and the
relaunch. Old settings keys (`mod_shaders_off`, `mod_shaders_safe_mode`,
`mod_shaders_safe_mode_mods`, `mod_shaders_allowed`) are deleted at launch
(`shader_guard::startup`). Stall: `shader_guard::stalled` switches the mods that drew off
(persistently) and `mod_shaders::invalidate` rebuilds the overrides on the next frame, so the
game recovers live (no restart: the renderer has nothing to reset once the slow program stops
drawing); the dialog offers **Disable all mod shaders** / **Keep playing**. Hang: the watchdog's
report (`mod_shaders_hang.json`) makes the next launch switch every installed shader mod off and
say which mod was drawing. Stall detection, the stock fallback, the toast and the red list line
are unchanged.

### Third pass, part 3 (2026-12-09): data textures, uniforms, slots, the clock (stage C)

- **Manifest:** `shaders.data` (`DataDecl { name, size, filter }`; at most 4, each side 1-1024,
  4096 texels in all, names `[a-z][a-z0-9_]{0,23}`) and `shaders.uniforms` (at most 8, not
  `rtd6*`, `gl_*` or keywords). `Decl` carries both into `GameData::mod_shaders`.
- **Staging:** `Game::mod_shader_data` (`mod_shaders::Shared`, an `Arc<Mutex<Staging>>` shared with
  display copies, built zeroed by `Game::new`: match start, Continue, loads). Not in
  `coop_digest` or saves; test `mod_shader_data_is_presentation_only` (game/mod_event_tests.rs)
  drains the staging every step and gets the same checksums.
- **Deviation, per-step limit:** the 64 KiB write limit is per hook *call* (`Call::shader_bytes`),
  not per step. A per-step counter would be state outside the call deciding a status; a cloned
  game re-running a step could then see a different status. Statuses depend only on the manifest,
  the arguments and the call.
- **ABI** (api 2, `tools/modsdk-rs/src/abi.rs`; `abi_header_matches_host_imports` passes):
  `shader_id(name, len) -> u32`, `shader_write(id, offset, ptr, len) -> u32`,
  `shader_dirty(id, first, count) -> u32`, `shader_uniform(id, x, y, z, w: f64) -> u32`. The
  uniform takes **f64** (spec: f32), because the header grammar and its test know i32 / i64 / f64
  only; the host stores f32. Cost: 1 unit per call plus 1 per 10 bytes written (1 Wasm fuel per
  byte). SDK: `shader::Data<N>` (`texel`, `bytes_mut`, `flush`), `shader::uniform`,
  `pack_u16`, `pack_unorm16`, `visual::Look::slot`. Rhai: `shader_write`, `shader_texel`,
  `shader_dirty` (2 forms), `shader_uniform`. Not checked: the SDK on wasm32 (no wasm target on
  this Mac; `cargo check` on the host passes).
- **Slots:** Look key `slot` (0-4095; refused on projectiles like the other non-tint keys).
  `mod_visual::slot`; main.rs's bloon loop gives the `sprites` owner's slot to
  `SpriteBatch::normal_next` (`normal = (slot + 1, 1, 0, 0)`) only while that override is on.
  The hooked sprite VS declares `attribute vec4 normal` and writes `rtd6_slot` / `rtd6_kind`.
  Bloons only so far (kind 1). Towers / projectiles (2, 3) and the instanced `models` slot are not
  built.
- **Renderer:** each drawing mod's data textures are created (zeroed, clamp, its filter) at
  build. `frame_inputs` (in `begin_world`, once per frame while on) uploads each marked range (one
  `update_part` of the rows, or the exact span within a row) and sets every override's
  `rtd6_clock`, `rtd6_real`, `rtd6_screen`, `rtd6_u[8]`, `rtd6_dsize<k>` and the `rtd6_d<k>`
  samplers. A (re)build marks everything staged so far for upload, so a rebuild after a switch
  change doesn't lose data; this can upload writes that were never marked (small deviation).
- **Clock:** x = tick mod 1800, y = tick div 1800, z = the loop's owed time x 60 clamped to 0-1,
  w = game speed, or 0 when no step has run for 0.1 s. `rtd6_phase` reduces each part mod the
  period before adding.
- **Raw paths:** while a `map` or `models` override is on, the cached static map streams and
  instanced models are CPU-posed, because their raw pipelines can't bind the hook's uniforms and
  textures. This replaces part 2's raw-pipeline overrides and costs only with such a mod.
- **Example:** `tools/mod_examples/status-glow` (Rhai version of section 7; Python test + Rust
  checks: `status_glow_example_passes_every_check`, game test
  `mod_status_glow_example_fills_its_texels_and_slots`).
- **Seen on macOS:** a test mod writing alternating blue / green texels and slots for every bloon,
  plus a `Mix` uniform, drew each bloon in its texel's colour. The clock's animation was not
  checked visually (one screenshot); its prelude compiles in every target.

### Vertex hooks removed (2026-12-10, owner decision)

- Mods supply fragment hooks only. Removed: `Hooks.vertex` as a usable field (kept only so
  `validate` refuses it by name), the `rtd6_vertex` splice, `MAX_VERTEX_BYTES`, vertex static
  checks, the `vertex_position` lines in `SPRITE_VS` / `PART_VS`, `modsdk.py`'s `vertex=`, the
  schema's `vertex`, and world-look's `sway.glsl`. The engine's `vertex_out` varyings stay.
