# Mod shaders: draft spec (2026-12-09, not approved, nothing built)

Owner request: mods can change how the game's own shaders draw, ship GLSL, and pass a small block of
script data (Wasm, and Rhai if reasonable) to the shader as a 1D / 2D / 3D data texture. This is a
spec only. File and line references are to branch `wasm-mods` at 3d4e2e79. Model for the style:
`mod-api-v2.md`. "As built" notes go at the end once stages land.

## 0. Decisions in one table

| Question | Decision | Why (section) |
|---|---|---|
| Whole-program swap or hooks? | Hook functions in engine-owned programs: `vec4 rtd6_fragment(vec4 stock)` per target, plus `vec3 rtd6_vertex(vec3 p)` where a target allows it | Programs share code across pipelines and differ per path (instanced, static map); the engine keeps attributes, placement and blending (1.2) |
| First targets | `sprites`, `particles`, `map`, `post`; `models` (fragment only) in a later stage | 1.1 |
| Never swappable | All UI (SDF text, GrayscaleUI, menu shaders, macroquad's default), outlines, gradients, translated Unity effect shaders, the sharpen pass | Readability, the escape hatch must stay visible, no stable contract (1.1) |
| Dialect | GLSL ES 1.00 (`#version 100`) body text, the engine adds `#version`, precision and the prelude | The only dialect every shipped context compiles; all stock shaders use it (2.1) |
| Validation | A deterministic static check at mod load (the same on every peer), then a local GPU compile; a failure falls back to the stock shader and never stops the mod or the match | 2.3 |
| Data textures | RGBA8 only, nearest by default, at most 4 per mod, each at most 4096 texels (16 KiB) and 1024 per side; 3D is 2D slices | 3.2 |
| Byte budget | 16 KiB per mod (not the suggested 1-2 KiB), no shared pool | One texel per bloon for up to 4096 bloons, matching the 4096 look limit (3.2) |
| Script to texture | Copy at the call: `shader_data(id, offset, ptr, len)`; no live view of guest memory | The same call works in Rhai and Wasm (the API 2 rule), and nothing reads hashed memory outside a hook (3.5) |
| Update rate | Only from sim hooks (at most once per step, 60 Hz); the shader animates between steps with engine time uniforms | Wasm memory is in the co-op checksum, so a per-frame script hook would desync (4) |
| Which bloon is which texel | A new presentation-only Look key `slot` (`visual_show`), passed through the sprite vertices' unused `normal` attribute | 3.4 |
| Rhai | The same calls, taking a `Blob`; one operation per 16 bytes. Practical for a few hundred texels per update | 3.7 |
| API version | `api_version: 3` = 2 + shaders | 3.6 |
| Hashed / saved | Nothing. Shader files travel as art (10 MiB per mod) | 4 |
| Player control | Off until the player allows a mod's shaders; a global toggle, a hotkey, a pause-menu button and a crash-safe "safe mode" | 5 |

## 1. Targets

### 1.1 Inventory: every shader program in the renderer

"Prog" names the source constants. All are `#version 100` unless noted. Attributes come from
macroquad's mesh layout (`vendor/macroquad/src/quad_gl.rs:592-595`: `position` vec3, `texcoord`
vec2, `color0` Byte4, `normal` vec4) unless noted. `Model` / `Projection` (mat4) are on every
macroquad material (`quad_gl.rs:885-886`).

| # | Prog (file:line) | Used by | Extra uniforms / samplers | Varyings | Drawn | Swap? |
|---|---|---|---|---|---|---|
| 1 | `SPRITE_VS` + `SPRITE_FS` (render3d.rs:49, :63) as `SPRITE_MAT` (:75) | Bloon / projectile billboards (`SpriteBatch`, render3d.rs:1186-1218, up to 800 quads per call :1163), flat sprites (:1231-1244), transparent map parts (`draw_blended`, :710-730) | `Texture` | `lowp vec2 uv`, `lowp vec4 color` | Many per frame; bloons are one atlas batch (main.rs:934) | **`sprites`** |
| 2 | same program as `ADD_MAT` (render3d.rs:93), additive blend | `flat_sprite_additive` (beams, :110-122), additive map parts (:723) | as 1 | as 1 | A few | **`sprites`** (same hook; `RTD6_ADDITIVE` is 1) |
| 3 | same program as `OPAQUE_MAT` (render3d.rs:393), depth write | Opaque map / prop parts, streaming path (`draw_inner`, :677-701; `draw_map_inner`'s fallback :666) | as 1 | as 1 | Once per part per frame | **`map`** |
| 4 | same program, raw pipeline `Programs::plain` (static_map.rs:45) | Cached map geometry (the normal map path, OpenGL only :44) | as 1 | as 1 | One call per cached run | **`map`** |
| 5 | `GRAD_VS` + `GRAD_FS` (render3d.rs:364, :376) as `GRAD_MAT` and `Programs::gradient` (static_map.rs:46) | Sky / backdrop gradient parts | `Bot`, `Mid`, `Top` vec4, `Middle` float | `highp float v` | Few | No (rare, cosmetic; can join `map` later) |
| 6 | `SPRITE_VS` + `UP_FS` (render3d.rs:1352) as `UP_MAT` (:1375) | Sharpened blit of the offscreen 3D view (`draw_scaled`, :1384; main.rs:4988) when render scale < 1 | `Texture`, `Texel` vec2 | uv, color | Once per frame, only when scaled | No (replaced by `post` while a post shader is on) |
| 7 | `TOON_VS` + `TOON_FS` (anim.rs:23, :40) in `Shaders::unlit` and two culled copies (anim.rs:84-121) | Towers, heroes, animated / tinted MOAB-class models (CPU posed, `draw_meshes` anim.rs:1249) | `Texture` | `uv`, `color`, `mediump vec3 n` | Per model part | **`models`** (later stage, fragment only) |
| 8 | `PLACE` + `BODY_VS` + `TOON_FS` (instanced.rs:19, :29; built :80-104, :173) | Instanced MOAB-class bloons; extra per-instance attribute `inst` vec4 | `Texture` | as 7 | One call per model per run | **`models`** (same fragment hook) |
| 9 | `OUTLINE_VS` + `OUTLINE_FS` (anim.rs:50, :68) and instanced `OUTLINE_VS` (instanced.rs:46) | Silhouette outlines (normal pushed by `normal.w`) | `Forward` vec3 | `color` | Per model part | No (geometry trick; tint already has a path) |
| 10 | `PART_VS` + `PART_FS` / `PART_ADD_FS` (particles.rs:1753, :1767, :1777), `material()` :1788, per (blend, add colour) :1840 | Particle systems (alpha, additive, premultiplied) | `Texture`, `Tint` vec4 | `uv`, `color` | Per system per frame | **`particles`** |
| 11 | `PART_VS` + `PART_FS`, `mesh_mat` (particles.rs:2117) | Mesh parts of particle prefabs, depth written | `Texture`, `Tint` | as 10 | Few | **`particles`** |
| 12 | `SDF_VS` + `SDF_FS` (ui.rs:10, :27; material :225) | All TextMeshPro text | `P0`, `FaceColor`, `OutlineColor`, `UnderlayColor`, `U` | `color`, `highp vec2 uv` | Per text run | **No** (readability) |
| 13 | `GRAY_VS` + `GRAY_FS` (uitree.rs:1101, :1116) | GrayscaleUI (locked items, hud.rs:793) | `Texture` | uv, color | Per widget | No (UI) |
| 14 | Inline vignette pair (frontend.rs:523-545) | Hero / menu backgrounds | `Parameters` vec4 | uv, color | Menus | No (UI) |
| 15 | Inline downsample pair (menus.rs:246-265) | Blurred menu backdrop | `SourceSize` vec2; `for` loops 4x4 | none | On menu open | No (UI) |
| 16 | Translated Unity shaders, GLSL **330** (fx.rs:119; tools/assets/dxbc_glsl.py:418, :446) | Water, waterfalls, god rays, effect materials | Per asset: `vs_cbN[]`, `fs_cbN[]` vec4 arrays, samplers `tN` | Per asset | Per material | No (no stable contract; desktop GL only) |
| 17 | macroquad default `shader::VERTEX/FRAGMENT` (quad_gl.rs:1418, :1436) | Every 2D draw, UI, `draw_texture_ex`, default material | `Texture` | uv, color | Everywhere | No |
| 18 | macroquad `inst_shader::VERTEX` + default fragment (quad_gl.rs:120; built :878) | Instanced static meshes (`Model::draw_at`, render3d.rs:733-737) | `Texture`; per-instance `inst0`, `inst1` | uv, color | Per model batch | No (first set); could join `models` |
| 19 | macroquad snapshotter (quad_gl.rs:163, :174), macroquad UI (vendor/macroquad/src/ui.rs:1366, :1384) | `_ScreenTexture` grabs, macroquad's debug UI | `Texture` | uv | Rare | No |

Notes:
- The constants are shared across very different uses: `SPRITE_VS/FS` feed rows 1-4 and the vertex
  half of 6; `TOON_FS` is compiled with two vertex shaders (rows 7, 8). A target is therefore a
  *role*, and an override replaces every pipeline in that role, so one object never looks different
  depending on the draw path (static map vs streamed, instanced vs CPU posed).
- No stock fragment reads `normal`; sprite vertices set it to `Vec4::ZERO` (render3d.rs:1201,
  :1241, :115). It is a free per-vertex channel for entity slots (3.4).
- Rows 4, 8 and 18 exist only on the OpenGL backend (static_map.rs:44, instanced.rs:168,
  render3d.rs:735).

### 1.2 How a target is built

The engine owns every program. For a target with an override it builds an extra program at match
load:

```
#version 100                      <- engine
#define RTD6_API 1                <- engine: shader contract version (independent of api_version)
#define RTD6_TARGET_SPRITES 1     <- engine: which target / variant (RTD6_ADDITIVE, RTD6_PARTICLE_ADD...)
precision mediump float;          <- engine (fragment), highp where GL_FRAGMENT_PRECISION_HIGH
<prelude: engine uniforms, the mod's data textures and uniforms, helpers>   (3.3)
#line 1
<the mod's file>                  <- defines rtd6_fragment (and rtd6_vertex if allowed)
<engine main(): the stock code computing `stock`, then gl_FragColor = rtd6_fragment(stock)>
```

This mirrors how the instanced program is already assembled (`format!("#version 100\n{PLACE}{body}")`,
instanced.rs:85). The stock program stays as it is and is what draws when there is no override or
the override failed; the no-mod path never sees the new code (6.3).

Rejected: mods supplying the full vertex + fragment pair. A pair has to repeat the engine's
attribute names, the instancing `PLACE` code, the outline trick and the blending assumptions, and
breaks when any of them change. With hooks the stock result is one argument away, so a mod can
still ignore it and output anything: in effect a full fragment swap.

### 1.3 Target contracts (`RTD6_API 1`)

Every target's fragment hook is `vec4 rtd6_fragment(vec4 stock)`; the returned colour goes to
`gl_FragColor` under the target's blend. `discard` is allowed. Names the mod can read:

| Target | Fragment inputs | Vertex hook | Blend / notes |
|---|---|---|---|
| `sprites` | `rtd6_uv` (vec2), `rtd6_color` (vec4: native tint, fade and the stage E mod tint, already multiplied; a hook that drops it loses them), `Texture`, `rtd6_slot` (float, -1 none), `rtd6_kind` (float: 0 none, 1 bloon, 2 tower, 3 projectile), `rtd6_world` (vec3, Unity x / height / z) | `vec3 rtd6_vertex(vec3 p)`: GL-space position before `Projection * Model` | Alpha blended, or additive with `RTD6_ADDITIVE` 1. Depth tested, not written |
| `particles` | `rtd6_uv`, `rtd6_color`, `Texture`, `rtd6_tint` (vec4, the `Tint` uniform), `rtd6_world` | `rtd6_vertex` as above | Alpha, additive or premultiplied: `RTD6_BLEND` 0 / 1 / 2; `RTD6_PARTICLE_ADD` 1 for the add-colour variant; `RTD6_PARTICLE_MESH` 1 for mesh parts |
| `map` | `rtd6_uv`, `rtd6_color`, `Texture`, `rtd6_world` | none (the map's depth is what sprites test against) | Opaque, depth written; also transparent map parts are `sprites` |
| `post` | `rtd6_uv`, `Texture` (the finished 3D view, before the HUD), `rtd6_texel` (vec2, 1 / size) | none | Opaque blit to the screen. Engine renders the 3D view offscreen only while a post hook is on, multisampled and resolved to keep MSAA (6.1) |
| `models` (later) | `rtd6_uv`, `rtd6_color`, `rtd6_normal` (vec3, model space, the existing `n` varying), `Texture`, `rtd6_slot`, `rtd6_kind` | none (two vertex paths, rows 7 and 8) | Opaque, alpha forced to 1 by the stock code; outlines unchanged |

Engine uniforms in every hook (both stages):

| Name | Value |
|---|---|
| `rtd6_time` vec4 | x: sim seconds (steps / 60, stops while paused), y: seconds since the match was loaded (runs while paused), z: frame seconds, w: game speed (1, 2, 3) |
| `rtd6_screen` vec4 | framebuffer width, height, 1 / width, 1 / height |
| `rtd6_u[8]` vec4 | the mod's numeric uniforms (3.3), names `#define`d onto it |

Contract versioning: `RTD6_API` rises only when an input is renamed or removed; adding inputs keeps
it. A mod may write `#if RTD6_API >= 2`. Static validation (2.3) rejects a hook that references an
`rtd6_` name the target does not define, so a typo fails at load with a message, the same on every
player, not as a driver error.

## 2. GLSL dialect, platforms, validation, cost

### 2.1 What each shipped context compiles

All of it goes through miniquad's GL backend, which passes source to the driver unchanged
(`vendor/miniquad/src/graphics/gl.rs:582-655`, `new_shader` :890-900).

| Platform | Context (vendored miniquad) | Shipped | Notes |
|---|---|---|---|
| macOS | GL 3.2 core profile (native/macos.rs:1016-1017), OpenGL backend (Apple default `AppleGfxApi::GL`, conf.rs:80; main.rs:538 keeps the default) | Yes | Every stock `#version 100` shader compiles there today, and so do the GLSL 330 fx shaders |
| Windows | WGL 3.1 core, forward compatible (native/windows/wgl.rs:411-420); no 2.1 fallback unless `RRBTD6_ALLOW_GL21` (:428-431) | Yes | Same |
| Linux | GLX by default (`LinuxBackend::X11Only`, conf.rs:63-66), 2.1 requested (linux_x11/glx.rs:326-333), drivers return a compatibility context | Yes | Wayland / EGL asks for ES 2 (egl.rs:240) but is not the default |
| iOS | EAGL ES 3, then ES 2 (native/ios.rs:406-410) | Private builds only (HANDOFF: the IPA is never published) | Fragment `highp` exists on every iOS GPU |
| Android, browser | No build in the repo (only `tools/build_ios.sh`; a "Tap" string in menus.rs:317) | No | miniquad's wasm32 path is WebGL 1 with GLSL 100 only (gl.rs:846). Staying in GLSL ES 1.00 keeps both possible |
| Metal | Not used: the GL backend is the default, and rows 4 / 8 / 18 already require it | - | No GLSL to MSL translation is planned; under Metal, mod hooks are off and the stock shaders draw |

Decision: mods write **GLSL ES 1.00** (the language of every stock shader except the translated fx
shaders): `attribute` / `varying` / `texture2D` / `gl_FragColor`, no `texelFetch`, no integer
textures, no `sampler3D`. Desktop drivers accept more than ES 1.00 allows (while loops, dynamic
indexing, implicit conversions vary by vendor), so the static check (2.3) enforces the ES 1.00
rules that matter for portability instead of trusting the local driver.

Precision: the prelude declares `precision mediump float;` in the fragment stage and switches to
`highp` under `#ifdef GL_FRAGMENT_PRECISION_HIGH` (the SDF shader already uses `highp` in a fragment
shader, ui.rs:28). Index arithmetic in the helpers stays within 0..1024, which `mediump` represents
exactly, so data lookups are exact even where `highp` is missing. The stock texture coordinate is
a `lowp vec2 uv` varying (render3d.rs:52); lowp's step is about 1/256 on real ES hardware, and the
precision is lost at interpolation, so copying it into a wider variable in the fragment stage
restores nothing. The override's engine-built vertex shader therefore writes its own `rtd6_uv`
varying (`highp`, or `mediump` where the fragment stage lacks `highp`), and likewise `rtd6_slot`
and `rtd6_world`; the stock code keeps reading `uv`, so `stock` is bit-identical to the stock
shader's output.

### 2.2 Source rules

- A shader file is `assets/<folder>/<file>.glsl` (exactly three path parts, as
  `coop/src/mods.rs:61` `asset_path_ok` requires), UTF-8 without NUL, at most 16 KiB per fragment
  hook file and 8 KiB per vertex hook file, 64 KiB of shader source per mod. Counted in the mod's
  10 MiB.
- Not allowed (static check, tokens outside comments): `#version`, `#extension`, `#include`,
  `#pragma`, `#line`; any identifier starting with `gl_` other than `gl_FragCoord`,
  `gl_FrontFacing`, `gl_PointCoord`; any identifier starting with `_` (macroquad grabs the whole
  screen for every draw whose fragment source contains `_ScreenTexture`, quad_gl.rs:770); a
  `uniform`, `attribute` or `varying` declaration (all inputs come from the prelude); `sampler2D`
  parameters only for the prelude's samplers; `while`, `do`; `texture2DLod`, `texture2DProj*`
  and any `dFdx`-family call (extension-dependent on ES 2).
- `for` loops follow GLSL ES 1.00 Appendix A: `for (int i = A; i <op> B; i += C)` with integer
  literals (or `const int`s defined from literals), the index not written in the body. The checker
  computes the trip count; each loop is at most 64 iterations and the product of nested loops at
  most 256.
- `#define`, `#if`, `#ifdef`, `#else`, `#endif` are allowed (the hook may test `RTD6_*` macros).
- Identifiers the mod declares must not start with `rtd6_`.
- Shader texture lookups in a fragment hook: at most 32 calls written in the source (a loop body
  counts once per iteration). A rough cost cap, not a guarantee (2.4).

The checker is a small Rust tokenizer (comments, preprocessor lines, identifiers, numbers,
punctuation) plus a loop-header matcher: no GLSL parser and no new dependency. What it can't see
(macros that expand into forbidden tokens) is caught by tokenizing after the engine's own
preprocessing of `#define`s: the checker expands object-like and function-like macros the mod
defines before scanning; a macro that redefines a keyword is refused.

### 2.3 Validation and fallback

Two steps, deliberately separate:

1. **Static (deterministic)**, when the mod is loaded or a co-op room's mods are compiled
   (`Catalog::scan` / `content::compile` time, where icons are checked today, mod_visual.rs:87):
   manifest syntax, files present and within limits, the rules of 2.2, names in the hook against
   the target's contract, data texture names / sizes. Failure refuses the **mod** with a message,
   exactly as a bad icon does, and it is the same on every player, so a co-op room never has one
   peer with the mod and another without.
2. **GPU (local)**, when a match starts and the player allows the mod's shaders: compile and link
   each override program, for each pipeline of its target. A failure (driver message, an empty log,
   a link error, too many samplers, Metal backend) leaves that target on the stock program, shows
   "<mod>: sprites shader not used: <first line of the driver log>" in the Mods screen and the
   in-match toast area, and is logged. The mod and its scripts keep running. Never a panic.

Crash points to fix first (stage B): `load_shader` asserts the shader id is non-zero and that the
info log is at least 1 byte (gl.rs:649, :670), and the link path asserts the same (:614). A driver
that fails with an empty log panics today. They become errors. Stock materials keep their
`.expect` (render3d.rs:91 and others): those are the game's own and must compile. The override path
follows fx.rs:133-138 (log, `None`, stock).

### 2.4 GPU cost and hangs

A fragment shader can't be stopped once submitted; a long one stalls the frame and, past the OS
limit (Windows TDR about 2 s), can reset the driver and lose the context, which miniquad does not
survive. What we can do:

- **Make it unlikely:** the source rules above (bounded loops, no while, at most 32 written lookups,
  16 KiB), fragment-only data sampling, small textures.
- **Notice it:** per frame, the engine times passes that used a mod program. Where
  `ElapsedQuery::is_supported()` (vendor/miniquad/src/graphics.rs:925-960; `GL_TIME_ELAPSED`,
  desktop GL) it brackets those passes and reads results two frames later without waiting;
  elsewhere (iOS) only the whole frame time is available. Rule: a mod's overrides are turned off for the session if
  their passes take more than 6 ms on average over 120 frames, or any single frame with them takes
  over 250 ms (three times in a row), with the message "<mod>'s shaders were slowing the game and
  are off for this session".
- **Survive a hang or a driver crash:** a sentinel file `mod_shaders_running` in the settings folder
  is written before the first frame that draws with a newly compiled override and removed after
  300 good frames (and at a clean exit). If the game starts and finds it, it starts in **shader
  safe mode** (every mod shader off) and says which mods were active. The player can re-allow them.
  This also covers compiler crashes inside `glLinkProgram`.
- **Opt-in:** shaders of a mod are off until the player allows them in the mod's page (5).

## 3. Manifest, data textures, uniforms, scripts

### 3.1 Manifest

```json
{
  "api_version": 3,
  "id": "status-glow", "name": "Status Glow", "version": "1",
  "shaders": {
    "about": "Poisoned bloons glow green and pulse with their stacks.",
    "targets": {
      "sprites": { "fragment": "shaders/glow.glsl" },
      "post":    { "fragment": "shaders/haze.glsl" }
    },
    "data": [
      { "name": "glow", "size": [1024] },
      { "name": "heat", "size": [32, 32], "filter": "linear" },
      { "name": "fog",  "size": [16, 16, 8] }
    ],
    "uniforms": ["Pulse", "Haze"]
  }
}
```

- `targets`: keys from 1.3; values `{ "fragment": path, "vertex": path? }` (`vertex` only where the
  table allows). Paths are under `assets/` like `icons`.
- `data`: at most 4. `name` an identifier (1-24 chars, `[a-z][a-z0-9_]*`), `size` 1-3 numbers (the
  number is the dimension), `filter` `nearest` (default) or `linear`.
- `uniforms`: at most 8 identifiers (`[A-Za-z][A-Za-z0-9_]{0,23}`), each a vec4, zero at start.
- `about`: at most 200 characters, shown in the opt-in prompt.
- One mod per target: if two enabled mods override the same target, the one earlier in load order
  keeps it and the other's hook for that target is unused, with a message in the Mods screen. This
  is a local rendering choice; it never changes either mod's scripts or their call results.
  Chaining hooks (stock -> A -> B) is rejected for now: it would need renaming every identifier of
  each mod in one compilation unit, i.e. a GLSL parser.
- `modsdk.py`: `mod.shader("sprites", fragment="glow.glsl", source=...)`,
  `mod.shader_data("glow", 1024)`, `mod.shader_uniform("Pulse")`.

### 3.2 Data texture format, size and budget

- **Format: RGBA8 only.** miniquad's formats are RGB8, RGBA8, RGBA16F, depth and Alpha
  (graphics.rs:322-329); RGBA16F is uploaded as `GL_FLOAT` (gl.rs:96), which ES 2 doesn't take, and
  ES 2 / WebGL 1 float textures are an optional extension that is often not filterable. Bytes are
  also what scripts naturally write. Values reach the shader as 0-1; the prelude has unpacking
  helpers (3.3).
- **Dimensions:** 1D is a W x 1 2D texture (ES has no 1D textures). 3D is an atlas of D slices
  stacked vertically, W x (H x D): ES 2 / WebGL 1 have no 3D textures and miniquad has no 3D kind
  (`TextureKind` is 2D or cube, graphics.rs:431-434); slices work on every context. Each atlas side
  is at most 1024 (the GL 3 minimum `MAX_TEXTURE_SIZE`, and exact in `mediump`).
- **Budget:** at most 4096 texels (16 KiB) per texture and 16 KiB per mod. No pool shared between
  mods: a shared pool would let enabling one shader mod refuse an unrelated one (scripts included),
  and the worst case without it is small (a co-op room holds at most 16 data mods: 256 KiB of GPU
  memory).
  Why not 1-2 KiB: the main use is per-entity data (status, charge, owner colour), one texel per
  bloon. Big rounds have thousands of bloons on screen and the look limit is already 4096
  (mod_visual.rs:24). 16 KiB uploads in well under a millisecond, and RGBA8 at 4096 texels is the
  same texture cost as one 64 x 64 sprite. 1 KiB (256 texels) would force mods to multiplex slots.
- **Sampling:** `CLAMP_TO_EDGE`, no mipmaps (also satisfies ES 2's non-power-of-two rules),
  `nearest` unless `linear` is declared. Fragment stage only: ES 2 may have 0 vertex texture units,
  and `rtd6_vertex` gets no data samplers. Samplers per program: `Texture` + up to 4 data = 5, under
  ES 2's minimum of 8.

### 3.3 What the prelude declares

For each data texture `name` (index k), fragment stage only:

```glsl
uniform sampler2D rtd6_d<k>;           // engine name; the mod uses the generated helpers
uniform vec4 rtd6_dsize<k>;            // W, H, D, W*H*D
vec4 name_at(float i);                 // 1D: texel i (0-based; outside -> vec4(0))
vec4 name_at(vec2 ij);                 // 2D: texel (i, j)
vec4 name_uv(vec2 uv);                 // 2D: sampled at uv (0-1), with the declared filter
vec4 name_at(vec3 ijk);                // 3D: texel (i, j, slice k)
vec4 name_uvw(vec3 uvw);               // 3D: sampled; with `linear`, two slice samples mixed, each
                                       //     clamped half a texel inside its slice (no bleeding)
```

Only the overloads for the declared dimension exist. `name_at` computes
`texture2D(s, (vec2(i, j) + 0.5) / size)` (texelFetch is not in ES 1.00).

Unpacking helpers (all targets):

```glsl
float rtd6_byte(float x);              // 0-1 channel -> 0..255 integer value
float rtd6_u16(vec2 lohi);             // two channels -> 0..65535
float rtd6_unorm16(vec2 lohi);         // -> 0..1 with 16-bit precision
float rtd6_s8(float x);                // -> -128..127
vec3  rtd6_hsv(vec3 hsv);              // colour helper, common in effects
```

Uniforms: `uniform vec4 rtd6_u[8];` and `#define Pulse rtd6_u[0]` per declared name.

### 3.4 Entity slots: which texel is this bloon?

The shader needs a per-entity index, but sprites are batched (800 quads per call), so a uniform per
entity would break batches. Instead:

- `visual_show` / `show` takes a new key `slot` (0-4095, api 3): presentation-only, per
  (entity, mod), stored in the `Look` (mod_visual.rs:101) like `tint`, pruned with it, counted in
  the same per-mod look share, never hashed. `Look::parse` (:114) learns the key, refused below
  api 3.
- When the entity is drawn in a target whose override belongs to that mod, the engine writes
  `normal = vec4(slot + 1, kind, 0, 0)` into its vertices (`SpriteBatch::billboard_uv`, render3d.rs:1192,
  gains a `slot_next` like `shift_next` :1182; the bloon loop computes it beside `mod_tint`,
  main.rs:3714). No stock fragment reads `normal` (1.1), and without an override the write is
  skipped, so stock vertices stay as they are.
- `models` (later): a per-draw uniform on the CPU-posed path, and a fifth per-instance float on the
  instanced path (instanced.rs:96-101).
- A mod usually assigns slots in the same hook that writes the texels (example in 7), so both
  change on the same frame.

### 3.5 Update semantics

- Writes come from scripts in sim hooks only (any hook). Each call **copies** the bytes into the
  mod's staging buffer (`Runtime::shaders`, beside `Runtime::visuals`, not hashed, not saved) and
  marks the range dirty. The renderer uploads dirty ranges (`Texture2D::update_part`,
  vendor/macroquad/src/texture.rs:790) once per rendered frame, before the world pass, and sets the
  uniforms on the override materials. Several steps in one frame (fast forward): the last write
  wins.
- Every texture starts zeroed at match start, after a Continue and after loading a save: the
  staging buffer is presentation state and is not saved. Scripts refill on `on_new_game` /
  `on_round_start` / their next tick.
- There is **no per-frame script hook** (4). Smoothness between steps comes from `rtd6_time` in the
  shader (e.g. pulse phase, interpolation between two values the script wrote).
- Why copy, not share live guest memory: the owner's API 2 rule "Rhai and Wasm expose the same
  functions with the same timing" (mod-api-v2.md:19) can't hold for a view into Wasm memory; a live
  view would also have the renderer read hashed memory outside any hook, and a guest that changes
  its layout would silently draw garbage. The copy of at most 16 KiB costs about a microsecond. The
  SDK hides the copy (3.6): a static buffer plus `flush()` feels like shared memory.
- Per mod per step at most 64 KiB written (4 x its maximum); beyond that a call is refused
  (status 2). The count is per step and the same on every peer.

### 3.6 ABI (api_version 3)

Decision: **`api_version: 3`** = api 2 plus shaders, nothing removed.
- The co-op room check accepts only 1 and 2 (`coop/src/mods.rs:96`) and the manifest has
  `deny_unknown_fields` (renderer/src/modding.rs:16), so a client without shader support refuses a
  shader mod with the existing clear message instead of half-loading it.
- The ABI header already gates imports per version (`/// Needs api_version N`, abi.rs:7-8, :22-23);
  `API_VERSION_MAX` becomes 3.
- If api 2 is still unreleased when shaders land, folding them into 2 would also work (Q1).

New imports, in `abi.rs` style:

```rust
/// Needs api_version 3. The id of a manifest `shaders.data` texture or `shaders.uniforms` name
/// (textures 0-3, uniforms 16-23); u32::MAX if not declared. Look names up once.
#[link_name = "shader_id"] pub(crate) fn host_shader_id(name: *const u8, len: usize) -> u32;
/// Needs api_version 3. Copies `len` bytes from guest memory into data texture `id` at byte
/// `offset` (texel = offset / 4; 3D textures in slice-major, row-major order). Presentation only.
/// Charges 1 fuel per byte. Returns 0 done, 2 refused (unknown id, out of range, over the
/// per-step limit). Never depends on whether this player draws the shader.
#[link_name = "shader_data"] pub(crate) fn host_shader_data(id: u32, offset: u32, ptr: *const u8, len: usize) -> u32;
/// Needs api_version 3. Sets uniform `id` to (x, y, z, w). Returns 0 done, 2 refused.
#[link_name = "shader_uniform"] pub(crate) fn host_shader_uniform(id: u32, x: f32, y: f32, z: f32, w: f32) -> u32;
```

Plus the Look key `slot` through the existing `visual_show` (abi.rs:143): no new import.
NaN or infinite uniform components are refused (status 2), so no peer-specific values reach state.

SDK (`tools/modsdk-rs`, module `shader`):

```rust
pub mod shader {
    /// A data texture of N bytes mirrored in a static buffer; `flush` sends the dirty range.
    pub struct Data<const N: usize> { id: u32, bytes: [u8; N], lo: usize, hi: usize }
    impl<const N: usize> Data<N> {
        pub const fn new() -> Self;
        pub fn texel(&mut self, i: usize, rgba: [u8; 4]);   // marks dirty
        pub fn bytes_mut(&mut self) -> &mut [u8; N];          // marks all dirty
        pub fn flush(&mut self, name: &str) -> u32;           // looks the id up once
    }
    pub fn uniform(name: &str, v: [f32; 4]) -> u32;
    pub fn pack_u16(v: u16) -> [u8; 2];
    pub fn pack_unorm16(v: f32) -> [u8; 2];
}
// visual::Look gains `.slot(n: u16)`.
```

### 3.7 Rhai

The same three operations, same statuses and timing:

| Rhai | Wasm |
|---|---|
| `shader_data("glow", offset, blob)` -> status | `shader_data(id, offset, ptr, len)` |
| `shader_texel("glow", i, r, g, b, a)` -> status | (SDK `Data::texel`) |
| `shader_uniform("Pulse", [x, y, z, w])` -> status | `shader_uniform(id, x, y, z, w)` |
| `show(r, #{slot: 3})` | `Look::new().slot(3).show(r)` |

Cost: one operation per call plus one per 16 bytes copied (as query candidates are charged,
mod-api-v2.md "Stage B as built"). Rhai already has `Blob` (used by `set_data`,
mod_runtime.rs:352; max array size 8192, :327), and `blob(n, 0)` is one operation. The real cost is
filling it: about 3-4 operations per byte set in a loop (estimate), so a full 16 KiB rewrite is
out of reach of the 30,000 per callback; 256 texels written with `shader_texel` should be on the
order of 1,500 operations (estimate), which fits. The Rhai story: the same API, practical for a few hundred texels per update (every few
ticks or per round), uniforms freely; per-tick rewrites of thousands of texels are a Wasm job. To
be measured in stage C (`mod_hook_cost_*` style), and the doc gives the measured figures.

## 4. Determinism and co-op

- Shaders, data textures, uniforms and slots are presentation only. Nothing of them is in
  `coop_digest`, saves, replays or the simulation. What *is* hashed is unchanged: Wasm memory and
  globals (mod_wasm.rs:109-134), Rhai state, and mod slots.
- A script call's result and fuel must not depend on anything local, the rule stage E states
  (mod_visual.rs:1-4): statuses depend only on the arguments, the compiled manifest and per-step
  counts. Not on whether this player allowed the shaders, whether they compiled, the GPU, the
  backend, a headless run or safe mode. Reading guest memory for the copy doesn't change it, so the
  memory hash is unaffected; the fuel charged (1 per byte) is the same everywhere.
- Why no per-frame hook: frames differ per peer (frame rate, fast forward, pauses), and any statics
  a frame hook touched would enter the hashed memory differently on each peer. A presentation-only
  script would need a second instance with unhashed memory and read-only game access (Q3).
- Headless runs, `compare.sh` and the replay tests see the imports as working calls with no visible
  effect; the staging buffer exists without a renderer (it is plain bytes in `Runtime`), so
  results match a windowed run.
- Peers render differently when their GPUs or settings differ (one allowed the shaders, one is in
  safe mode, one driver refused the program). That is fine and stated in the docs.
- Transport: shader files are `assets/` files, listed by hash and fetched like model art and icons
  (README "Private co-op": up to 128 files / 32 MiB per room; each mod under 10 MiB in all). Not
  inline in the manifest, where they would eat the room's 24 KiB of manifest text. The static check
  runs on the room copy on every peer, so the mod is either in the room for everyone or refused.
  A peer whose driver can't compile a hook draws stock and gets the local message.

## 5. Security, abuse, accessibility

- **Reach:** GLSL has no file, network, clock or process access. The engine binds only the draw's
  own `Texture` and the mod's data textures; `_ScreenTexture` is refused (2.2), so a hook can't
  read the rest of the screen; `post` sees the 3D view the player is looking at, before the HUD.
  There is **no path from the GPU back to scripts or the simulation** (no readback, no query of
  compile results), so a shader can't leak data or change the game.
- **Driver attack surface:** shader compilers are complex native code; a hostile GLSL file could
  crash a driver or worse. Browsers put ANGLE's validator in front for this reason; we don't ship
  ANGLE. Mitigations: the strict static check (only an ES 1.00 subset passes; it is not a full
  validator), size caps, opt-in per mod, and `mods/trusted.json` (reviewed mods) as the only ones
  whose shaders may be allowed without the warning wording. Q4 asks whether to go further.
- **GPU hang / slowdown:** 2.4.
- **Texture limits:** 3.2; sizes are declared, checked at load, and allocated once.
- **Precision / driver bugs:** stock code is unchanged; a hook that looks different on one vendor
  is the mod's problem, and the fallback is the stock shader. `RTD6_API` and the prelude are the
  only engine surface to keep stable.
- **Readability and accessibility:** a mod can make the world unreadable or strobe.
  - UI programs (rows 12-17) are never swappable, so menus, the HUD, text and the escape hatches
    below always draw normally; `post` runs before the HUD.
  - Opt-in: a mod's shaders are off until the player allows them on its page ("This mod changes
    how the game draws. It can make the screen hard to read or flash. Allow?" plus its `about`).
    The choice is local (settings `mod_shaders`), also in co-op, where it never blocks joining.
  - Global "Mod shaders" switch in the Mods screen and in Settings.
  - A fixed hotkey that turns all mod shaders off for the session (proposal **Ctrl+F8**; F1-F6 and
    F11 are taken, main.rs:1803-2887; check keybinds.rs when building), not rebindable to nothing.
  - A "Mod shaders: off" button in the pause menu (iOS has no keyboard).
  - Safe mode after a crash (2.4).

## 6. Rendering integration plan

### 6.1 Engine changes

- `renderer/src/mod_shaders.rs` (new): manifest types (`Shaders`, `Target`, `DataDecl`), the static
  checker (2.2), prelude and program assembly (1.2), limits, and `Staging` (bytes, dirty ranges,
  uniforms, per-step counts) kept in `Runtime`.
- `ShaderRegistry` (renderer side, thread-local, rebuilt at match load from the room's or enabled
  mods, the player's choices and safe mode): per target `Option<Override>` holding the compiled
  materials / raw pipelines for each pipeline variant of the role, the data `Texture2D`s, and a
  `Cell<bool>` "any override" read at the swap points.
- Swap points (one line each, `registry::with(Target::Sprites, stock, |m| ...)`):
  render3d.rs `draw_sprite_geometry` (:128), `flat_sprite_additive` (:117), `draw_blended`
  (:723-725), `OPAQUE_MAT` uses (:666, :680), static_map.rs `Programs::shared` (:42-51, a second
  `Programs` for the override), particles.rs `material()` (:1788) and `mesh_mat` (:2117);
  later anim.rs `Shaders` (:84-121) and instanced.rs `Program::new` (:173).
- `post`: while a post hook is on, the world pass renders into the offscreen target already used
  for render scale (main.rs:3037-3060, `view_rt`), and the blit uses the override instead of
  `draw_scaled` (main.rs:4988). Costs a full-screen pass and one render target, only then.
  MSAA: that target is created with `sample_count: 1` (main.rs:3041) while the window uses
  `adv.msaa` (default 4: advanced.rs:79, main.rs:536), so a post hook would silently drop world
  antialiasing. The post path creates a multisampled target and resolves it before the blit where
  miniquad reports `resolve_attachments` (gl.rs:836, every desktop GL 3 context), else the post
  hook runs without MSAA and the Mods screen says so.
- Slots: `SpriteBatch::slot_next`, the bloon / projectile draw loops (main.rs:3714-3750),
  `mod_visual::Look::slot`.
- Imports: `mod_wasm.rs` linker (gated by api 3), `mod_runtime.rs` Rhai functions,
  `mod_refs::Api` for the shared logic, `tools/modsdk-rs/src/abi.rs` + `lib.rs`, `tools/modsdk.py`.
- `vendor/miniquad/src/graphics/gl.rs:614, :649, :670`: asserts to errors.
- `coop/src/mods.rs:96`: accept 3. Mods screen: opt-in, messages, toggle; pause menu button; hotkey.

### 6.2 Stages

| Stage | Content | Proof | Estimate |
|---|---|---|---|
| A | `mod_shaders.rs`: manifest, static checker, contracts, prelude assembly, limits, api 3 gating, co-op accept 3, asset listing, `modsdk.py` helpers | Unit tests: each rule in 2.2 (accept / refuse with the message), contract names per target, macro expansion, loop trip counts, size and share accounting, a mod refused identically from a room copy | 1.5 days |
| B | Registry, GPU compile with fallback, swap points for `sprites`, `particles`, `map`; miniquad asserts | Pixel checks under `RRBTD6_RENDER_CHECK` (as `verify_sprite_submission`, render3d.rs:176): an identity hook (`return stock;`) gives the same pixels as stock; a deliberately broken hook falls back without a panic; the empty-log path tested by a forced error | 2 days |
| C | Data textures, uniforms, `slot`, imports (Wasm + Rhai), SDK | Tests in `game/` style: writes never change `coop_digest` (a run with and without a shader-writing mod's calls), statuses identical with no renderer, fuel 1 per byte, per-step limit, Rhai op cost measured; a pixel check reading a slot's texel | 2 days |
| D | Guards: opt-in UI, global switch, hotkey, pause button, sentinel safe mode, `ElapsedQuery` watchdog | Simulated slow hook (a 64-iteration loop over 32 lookups at 4K) trips the watchdog; sentinel left behind starts in safe mode | 1.5 days |
| E | `post` (offscreen + blit) and `models` (anim.rs + instanced.rs, per-instance slot) | Identity hooks pixel-equal to stock on both model paths (`RRBTD6_INSTANCE_CHECK` style) | 2 days |
| F | User docs (`mods/README.md` "Shaders"), the example mod, `abi.rs` header test | `abi_header_matches_host_imports` passes; the example builds and runs on Mac and Windows | 1 day |

About 10 days in all. Stages A and C touch only mod code and the runtime; B and E touch render
paths shared with everything.

### 6.3 No-mod cost

Zero and bit-identical: without an override the swap points read one `Cell<bool>` and call the
same stock material in the same order; no extra uniforms, varyings, vertices or passes. Proof per
stage: `RRBTD6_RENDER_CHECK` pixel checks before / after equal, `frame_bench.rs` within noise, the
`mod_free_*` digest tests unchanged (the sim is untouched apart from the new `Runtime` field). With
an identity hook the output must equal stock too, which tests the assembly and the contract.

## 7. Worked example: status glow

A Wasm mod with a `poison` status (stage D style) makes poisoned bloons glow, pulsing faster with
more stacks. Folder `mods/status-glow/`.

`mod.json` (excerpt):

```json
{
  "api_version": 3, "id": "status-glow", "name": "Status Glow", "version": "1",
  "statuses": [{ "id": "poison", "on": "bloon", "duration": 5.0, "max_stacks": 8,
                 "reapply": "add_refresh", "tick": 1.0, "tick_damage_per_stack": 1 }],
  "shaders": {
    "about": "Poisoned bloons glow and pulse with their stacks.",
    "targets": { "sprites": { "fragment": "shaders/glow.glsl" } },
    "data": [{ "name": "glow", "size": [256] }],
    "uniforms": ["Glow"]
  }
}
```

`assets/shaders/glow.glsl`:

```glsl
// glow texel: r = stacks / 8, g = seconds left / 5, b = pulse phase offset, a = 255 when used.
vec4 rtd6_fragment(vec4 stock) {
    if (rtd6_kind != 1.0 || rtd6_slot < 0.0) return stock;
    vec4 g = glow_at(rtd6_slot);
    if (g.a == 0.0) return stock;
    float speed = 2.0 + 10.0 * g.r;
    float pulse = 0.5 + 0.5 * sin(rtd6_time.y * speed + g.b * 6.2832);
    // A rim from the sprite's own alpha: brighter where neighbours are transparent.
    float edge = 0.0;
    for (int k = 0; k < 4; k++) {             // 4 iterations: within the loop rules (2.2)
        float a = float(k) * 1.5708;
        edge += 1.0 - texture2D(Texture, rtd6_uv + vec2(cos(a), sin(a)) * 0.004).a;
    }
    vec3 col = Glow.rgb * (0.4 + 0.6 * pulse) * (0.5 + 0.5 * g.g);
    vec3 rgb = stock.rgb + col * (0.35 + edge * 0.25) * stock.a;
    return vec4(rgb, stock.a);
}
```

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
    glow.bytes_mut().fill(0);
    for (i, &r) in hits[..n].iter().enumerate() {
        let stacks = status::stacks(r, "poison").unwrap_or(0);
        let left = status::time_left(r, "poison").unwrap_or(0.0);
        let phase = (rtd6::entity::id(r) % 251) as u8;           // stable per bloon
        glow.texel(i, [(stacks * 32).min(255) as u8, (left / 5.0 * 255.0) as u8, phase, 255]);
        Look::new().slot(i as u16).seconds(0.2).show(r);         // same hook: slot and texel agree
    }
    glow.flush("glow");
}
```

Slots are re-dealt each update (the slot is the query index), so there is no free list to keep;
`seconds(0.2)` lets a bloon that is no longer poisoned drop its slot by itself. Cost per update:
one query, charged 10 fuel per bloon *examined* (every live bloon, not only the matches: about
25,000 fuel at 2,500 bloons, mod-api-v2.md "Query cost"), 256 `show` calls, two status reads per
match, and 1,024 fuel for the copy; far under the 1,000,000 per call. Rhai version: the same loop
with `shader_texel` and `show(r, #{slot: i, seconds: 0.2})`; an estimate of 3,000-5,000
operations at 256 matches (to be measured in stage C), under the 30,000 per callback; fine every
6 ticks.

A heat-haze variant uses `post` with a 32 x 32 `heat` texture (`filter: linear`) the script fills
from fire towers' positions each round, and offsets `rtd6_uv` by
`heat_uv(rtd6_uv).r * sin(rtd6_time.y * 8.0 + rtd6_uv.y * 60.0) * 0.004`.

### Docs pages (what `mods/README.md` "Shaders (`api_version: 3`)" says)

1. What a shader mod can do, the five targets with one picture each, and that the player must
   allow it; presentation only, never in the checksum, can look different on other players.
2. Manifest `shaders` (3.1) and the file rules (2.2), with every refusal message.
3. The hook and the contract table (1.3), the engine uniforms, `RTD6_API`.
4. Data textures: sizes, the helpers, slots, update timing (sim hooks only, last write per frame,
   zeroed on load), the copy cost, the per-step limit; Rust `shader::Data` and Rhai `shader_texel`.
5. Limits table and what happens when a GPU refuses a hook; the hotkey, the toggle, safe mode.
6. The worked example in full (`tools/mod_examples/status-glow`).

## 8. Open questions for the owner (defaults apply if unanswered)

1. **api_version 3, or fold shaders into 2?** Default: 3, so old clients refuse shader mods with
   the existing message and the shader surface can evolve separately. If api 2 has not been
   released when this lands, 2 is also acceptable.
2. **Budget:** 16 KiB per mod (4096 texels), no shared pool, instead of 1-2 KiB? Default: yes,
   so one texel per bloon covers the 4096 looks a game can show.
3. **A per-frame presentation script** (a second, unhashed Wasm instance with read-only access,
   running each rendered frame) for effects that need more than 60 Hz updates? Default: no for
   now; `rtd6_time` in the shader covers animation, and it doubles the scripting surface.
4. **Driver safety:** keep the in-house static checker, or add a real ES 1.00 validator (for
   example vendoring glslang's front end, a large C++ dependency, or writing a parser)? Default:
   the checker plus opt-in, trusted-list wording and safe mode; revisit if mods with shaders are
   published in the online catalogue.
5. **Targets and conflicts:** start with `sprites`, `particles`, `map`, `post`, then `models`;
   keep all UI, text, outlines and translated effect shaders out; when two mods override one
   target, load order wins with a message (no chaining)? Default: yes to all.
6. **Hooks instead of whole programs:** the request was to swap the game's vertex and fragment
   shaders; the spec gives hook functions inside engine-owned programs (fragment hooks on every
   target, vertex hooks on `sprites` and `particles` only), not full replacement pairs (1.2).
   Default: hooks. Full pairs could be added later for `post` alone, where the contract is tiny.

## As built

(Nothing yet.)
