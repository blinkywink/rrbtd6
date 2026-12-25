"""Writes the mod API docs site (public/docs/) from the page list below.

The output is plain static HTML, committed as-is: the site has no build step. A little JavaScript (docs-opts.js)
adds the Language and API selectors; without it every page shows everything.
Edit a page here, then run:

    python website/build_docs.py
"""
import html
from doc_snippets import *
import os
import re

import sdk_api

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "public", "docs")
GH = "https://github.com/blinkywink/rrbtd6"
DISCORD = "https://discord.gg/GBah4crmpC"
YT = "https://youtube.com/@rusttd6"
YT_SVG = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M23.5 6.2a3 3 0 0 0-2.1-2.1C19.5 3.6 12 3.6 12 3.6s-7.5 0-9.4.5A3 3 0 0 0 .5 6.2C0 8.1 0 12 0 12s0 3.9.5 5.8a3 3 0 0 0 2.1 2.1c1.9.5 9.4.5 9.4.5s7.5 0 9.4-.5a3 3 0 0 0 2.1-2.1c.5-1.9.5-5.8.5-5.8s0-3.9-.5-5.8zM9.6 15.6V8.4l6.2 3.6-6.2 3.6z"/></svg>'
GH_SVG = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 .5C5.65.5.5 5.65.5 12a11.5 11.5 0 0 0 7.86 10.92c.58.1.79-.25.79-.56v-2c-3.2.7-3.88-1.37-3.88-1.37-.52-1.33-1.28-1.69-1.28-1.69-1.04-.71.08-.7.08-.7 1.15.08 1.76 1.19 1.76 1.19 1.03 1.76 2.69 1.25 3.35.96.1-.75.4-1.25.73-1.54-2.55-.29-5.24-1.28-5.24-5.69 0-1.26.45-2.29 1.19-3.1-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.77 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.59.23 2.76.11 3.05.74.81 1.19 1.84 1.19 3.1 0 4.42-2.7 5.39-5.26 5.68.41.36.78 1.06.78 2.14v3.17c0 .31.21.67.8.56A11.5 11.5 0 0 0 23.5 12C23.5 5.65 18.35.5 12 .5z"/></svg>'
DC_SVG = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20.3 4.4A19.6 19.6 0 0 0 15.4 3l-.6 1.3a18.2 18.2 0 0 0-5.5 0L8.6 3a19.5 19.5 0 0 0-4.9 1.5C.6 9.1-.3 13.6.2 18.1a19.7 19.7 0 0 0 6 3l1.3-2.1c-.7-.3-1.4-.6-2-1l.5-.4a14 14 0 0 0 12 0l.5.4c-.6.4-1.3.7-2 1l1.3 2.1a19.6 19.6 0 0 0 6-3c.5-5.2-.9-9.7-3.5-13.7zM8.1 15.3c-1.2 0-2.2-1.1-2.2-2.4s1-2.4 2.2-2.4 2.2 1.1 2.2 2.4-1 2.4-2.2 2.4zm7.8 0c-1.2 0-2.2-1.1-2.2-2.4s1-2.4 2.2-2.4 2.2 1.1 2.2 2.4-1 2.4-2.2 2.4z"/></svg>'


DOC_LANG = {"rhai": "rhai", "rust": "wasm", "toml": "wasm"}  # code language -> docs language choice


RUST_BLOCKS = []  # every Rust sample on the docs pages, compiled by tools/check_doc_snippets.sh


# Code colours, added here at build time (no script needed): comments, strings, numbers and keywords.
KEYWORDS = {
    "rust": "as break const continue crate else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while",
    "rhai": "let const if else switch for in while loop do until break continue return throw try catch fn private import export as true false this",
    "python": "and as assert break class continue def del elif else except False finally for from if import in is lambda None not or pass raise return True try while with yield",
    "glsl": "uniform in out inout const if else for while return void float int bool vec2 vec3 vec4 mat2 mat3 mat4 sampler2D true false discard struct",
    "json": "true false null",
    "toml": "true false",
    "shell": "",
}
COMMENT = {"rust": r"//[^\n]*", "rhai": r"//[^\n]*", "glsl": r"//[^\n]*", "python": r"#[^\n]*", "toml": r"#[^\n]*", "shell": r"(?<![^\s])#[^\n]*"}
STRING = {"rust": r'r#"[\s\S]*?"#|"(?:\\.|[^"\\])*"', "rhai": r'"(?:\\.|[^"\\])*"|`[^`]*`', "json": r'"(?:\\.|[^"\\])*"',
          "python": r'"""[\s\S]*?"""|\'\'\'[\s\S]*?\'\'\'|"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'', "toml": r'"(?:\\.|[^"\\])*"',
          "shell": r'"(?:\\.|[^"\\])*"|\'[^\']*\'', "glsl": None}
TOKENS = {}


def highlight(src, lang):
    """`src` escaped, with <span class="tok-c|s|n|k"> around comments, strings, numbers and keywords.
    The text is unchanged: taking the tags out gives html.escape(src)."""
    if lang not in KEYWORDS:
        return html.escape(src)
    if lang not in TOKENS:
        parts = []
        if COMMENT.get(lang):
            parts.append(f"(?P<c>{COMMENT[lang]})")
        if STRING.get(lang):
            parts.append(f"(?P<s>{STRING[lang]})")
        parts.append(r"(?P<n>(?<![\w.])\d[\d_]*(?:\.\d+)?(?:[eE][+-]?\d+)?(?![\w]))")
        words = KEYWORDS[lang].split()
        if words:
            parts.append(r"(?P<k>\b(?:" + "|".join(words) + r")\b)")
        TOKENS[lang] = re.compile("|".join(parts))
    out, at = [], 0
    for m in TOKENS[lang].finditer(src):
        out.append(html.escape(src[at:m.start()]))
        out.append(f'<span class="tok-{m.lastgroup}">{html.escape(m.group())}</span>')
        at = m.end()
    out.append(html.escape(src[at:]))
    return "".join(out)


def code(src, lang="", doc=None):
    """A code block (escaped, coloured). Rhai and Rust blocks belong to one choice of the docs' language selector
    (`doc` sets it for others, such as the Python build file of a Wasm script). The wrapper holds the Copy
    button docs-ui.js adds."""
    doc = doc or DOC_LANG.get(lang)
    tag = f' data-doc-lang="{doc}"' if doc else ""
    if lang == "rust":
        RUST_BLOCKS.append(src.strip(chr(10)))
    return f'<div class="code-wrap"{tag}><pre class="code" data-lang="{lang}"{tag}><code>{highlight(src.strip(chr(10)), lang)}</code></pre></div>'


def note(text, kind="note"):
    label = {"note": "Note", "warn": "Limit", "tip": "Tip"}[kind]
    return f'<div class="callout {kind}"><strong>{label}</strong><p>{text}</p></div>'


MARK = re.compile(r"^@(rhai|wasm|api2) ")
ATTR = {"rhai": ' data-doc-lang="rhai"', "wasm": ' data-doc-lang="wasm"', "api2": ' data-doc-api="2"'}


def table(head, rows, cols=()):
    """`cols`: the docs language ("rhai"/"wasm"/None) each column belongs to. A row whose first cell starts with
    "@rhai ", "@wasm " or "@api2 " is shown only for that choice, and so is a row whose last cell, under an
    "API" heading, is "2"; that column then goes (the selector says which API)."""
    api = bool(head) and head[-1] == "API"
    def cell(tag, i, c, th=False):
        a = ATTR[cols[i]] if i < len(cols) and cols[i] else ""
        if api and i == len(head) - 1:
            a += ' class="api-col"'
        return f"<{tag}{a}>{c}</{tag}>"
    th = "".join(cell("th", i, h) for i, h in enumerate(head))
    out = []
    for r in rows:
        r = list(r)
        m = MARK.match(r[0])
        attrs = ""
        if m:
            attrs = ATTR[m.group(1)]
            r[0] = r[0][m.end():]
        if api and r[-1] == "2":
            attrs += ATTR["api2"]
        out.append(f"<tr{attrs}>" + "".join(cell("td", i, c) for i, c in enumerate(r)) + "</tr>")
    tr = "".join(out)
    return f'<div class="table"><table><thead><tr>{th}</tr></thead><tbody>{tr}</tbody></table></div>'

# Sample code, from tools/mod_examples/ (Rust and manifests) or checked in the engine (Rhai).
WASM_SHIELD = '''
#![no_std]
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use rtd6_mod::{decide, cmd};

static CHARGES: AtomicU32 = AtomicU32::new(5);

#[unsafe(no_mangle)]
pub extern "C" fn before_damage() {
    let left = CHARGES.load(Relaxed);
    if left == 0 { return; }
    CHARGES.store(left - 1, Relaxed);
    decide::cancel();
    if left == 1 { decide::unsubscribe(); }
}

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    cmd::cash(100.0).send();
}
'''
CARGO_TOML = '''
[package]
name = "wasm-shield"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
rtd6-mod = { path = "../../modsdk-rs" }

[profile.release]
opt-level = "s"
lto = true
panic = "abort"
strip = true

[workspace]
'''
SHIELD_PY = '''
mod = Mod("wasm-shield", "Wasm Shield", api_version=2)
mod.wasm_script("shield",
    file="target/wasm32-unknown-unknown/release/wasm_shield.wasm")
'''
POISON_PY = '''
mod = Mod("poison-hits", "Poison Hits", api_version=2)
mod.status("poison", on="bloon", duration=3.0,
           max_stacks=5, reapply="add_refresh",
           tick=0.5, tick_damage_per_stack=1, inherit=True, immune=["lead"],
           visual={"tint": "#90ff70", "bar": "stacks", "color": "#5ad93a"})
mod.script("poison", file="poison.rhai")
'''
POISON_RHAI = '''
fn on_hit(ctx) {
    let cause = ctx.event.source.cause;
    // Not the poison's own ticks.
    if cause == "attack" || cause == "ability" {
        apply(ctx.event.ref, "poison", 1, 0.0, ctx.event.source.tower);
    }
    ()  // on_hit returns nothing
}
'''
TIMER_RHAI = '''
// Damage each new bloon once, two seconds after it appears.
fn on_bloon_spawn(ctx) {
    timer(ctx.event.ref, "fuse", 120);
    []
}
fn on_timer(ctx) {
    damage(ctx.event.ref, 1, "fuse", 0);
    []
}
'''
LEAK_RHAI = '''
// A leak never costs more than 10 lives.
fn before_leak(ctx) {
    if ctx.event.lives > 10 { return #{lives: 10}; }
}
// Each leaked bloon pays $25.
fn on_bloon_gone(ctx) {
    if ctx.event.reason == "leaked" { return [#{op: "cash", amount: 25}]; }
    []
}
'''
DRUMS_RS = '''
#![no_std]
use rtd6_mod::entity::{self, Query, Ref};
use rtd6_mod::{field, status};

const RADIUS: f64 = 60.0;

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let (fx, fy) = (field("tower.x"), field("tower.y"));
    let mut villages = [0 as Ref; 16];
    let Some(n) = Query::towers().name("MonkeyVillage")
        .run(&mut villages) else { return };
    for &v in &villages[..n.min(villages.len())] {
        let (Some(x), Some(y)) =
            (entity::get(v, fx), entity::get(v, fy)) else { continue };
        let mut near = [0 as Ref; 64];
        let Some(m) = Query::towers().circle(x, y, RADIUS).exclude(v)
            .run(&mut near) else { continue };
        for &t in &near[..m.min(near.len())] {
            status::apply(t, "drums", 1, 0.0, v);
        }
    }
}
'''
LEAK_RS = '''
use rtd6_mod::{decide, events};

const MAX_LIVES: f64 = 10.0;

#[unsafe(no_mangle)]
pub extern "C" fn before_leak() {
    let lives = events::lives();
    if lives > MAX_LIVES { decide::lives(MAX_LIVES); }
}
'''
PROJ_PY = '''
mod = Mod("my-mod", "My Mod", api_version=2)
mod.spawn_template("spikes", "RoadSpikes", pierce=5)
mod.spawn_template(
    "bomb",
    "/tower_tiers/BombShooter/tiers/000/attacks/0/weapons/0"
    "/projectile/on_contact/0/projectile")
'''
TRAP_RS = '''
use rtd6_mod::{event, event_text, events, fields::id, projectile};

#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_gone() {
    if events::reason() != events::POPPED { return; }
    let mut buf = [0u8; 48];
    let template = match event_text(id::EVENT_BLOON, &mut buf) {
        Some("trap-bloons-SpikeBloon") => "spikes",
        Some("trap-bloons-BombBloon") => "bomb",
        _ => return,
    };
    projectile::spawn(template, event::x(), event::y(), 0.0);
}
'''
INPUT_PY = '''
mod = Mod("spike-drop", "Spike Drop", api_version=2)
mod.spawn_template("spikes", "RoadSpikes", pierce=10)
mod.input(claim_keys=["B"], mouse_move=True)
'''
INPUT_RHAI = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "mod_examples", "spike-drop", "drop.rhai"), encoding="utf-8").read()
INPUT_RS = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "mod_examples", "spike-drop", "src", "lib.rs"), encoding="utf-8").read().replace("#![no_std]\n", "")
CAMERA_RHAI = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "mod_examples", "orbit-camera", "orbit.rhai"), encoding="utf-8").read()
CAMERA_RS = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "mod_examples", "orbit-camera", "src", "lib.rs"), encoding="utf-8").read().replace("#![no_std]\n", "")
CAMERA_CMD_RHAI = '''
// A camera 60 above the map's south edge, looking up the map and 30 degrees down,
// blended in over half a second (30 steps).
[#{op: "camera", eye: [0, 60, -150], yaw: 0, pitch: -30, fov: 70, blend_ticks: 30}]
'''
CAMERA_CMD_RS = '''
use rtd6_mod::camera::{self, Camera};

#[unsafe(no_mangle)]
pub extern "C" fn on_open() {
    // A camera 60 above the map's south edge, looking up the map and 30 degrees down,
    // blended in over half a second (30 steps).
    Camera::new([0.0, 60.0, -150.0]).yaw(0.0).pitch(-30.0).fov(70.0).blend_ticks(30).send();
    // Mouse look for player 0, with the pointer locked.
    Camera::new([0.0, 12.0, -140.0]).look(0.15, -80.0, 60.0).player(0).send();
    camera::pointer_lock(true, Some(0));
}
'''

STATUS_PY = '''
mod = Mod("my-mod", "My Mod", api_version=2)
mod.status("poison", on="bloon", duration=5.0,
           max_stacks=8, reapply="add_refresh",
           tick=1.0, tick_damage_per_stack=1, inherit=True, immune=["lead"],
           modify={"speed": 0.9})
'''


PAGES = []


def versioned(head, rows, two=()):
    """A table with an API column: 2 for rows whose first cell names one of `two`, else 1."""
    return table(head + ["API"], [r + ["2" if any(t in r[0] for t in two) else "1"] for r in rows])


# Markers in a page body open a block shown only for one choice of the docs selectors: [[rhai]], [[wasm]],
# [[api2]] (needs API 2); [[/]] closes it. A block hidden by the selection leaves no trace in the page.
BLOCK = re.compile(r"\[\[(rhai|wasm|api2|/)\]\]")


def blocks(body):
    def one(m):
        k = m.group(1)
        return "</div>" if k == "/" else f"<div{ATTR[k]}>"
    return BLOCK.sub(one, body)


def imports_body():
    """The Wasm host imports, read from tools/modsdk-rs/src/abi.rs (the host's own test parses the same
    lines), so the list can't fall behind: module, name, signature and what it does."""
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "modsdk-rs", "src", "abi.rs"),
               encoding="utf-8").read().split("\n")
    out, module, doc = {}, None, []
    for line in src:
        t = line.strip()
        m = re.match(r'#\[link\(wasm_import_module = "([a-z_0-9]+)"\)\]', t)
        if m:
            module, doc = m.group(1), []
            continue
        if t.startswith("///"):
            doc.append(t[3:].strip())
            continue
        m = re.match(r'#\[link_name = "([a-z_0-9]+)"\] pub\(crate\) fn \w+\(([^)]*)\)(?: -> (\w+))?;', t)
        if m and module:
            text = re.sub(r"^Needs api_version \d+\.\s*", "", " ".join(doc))
            sig = f"{m.group(1)}({m.group(2)})" + (f" -> {m.group(3)}" if m.group(3) else "")
            out.setdefault(module, []).append(["<code>" + html.escape(sig) + "</code>",
                                               re.sub(r"`([^`]+)`", r"<code>\1</code>", html.escape(text, quote=False))])
        doc = []
    return "\n".join(f"<h3>Module <code>{mod}</code></h3>\n" + table(["Import", "Does"], rows) for mod, rows in out.items())


def page(slug, group, title, summary, body):
    PAGES.append({"slug": slug, "group": group, "title": title, "summary": summary, "body": blocks(body)})


# ---------------------------------------------------------------- Getting started

page("", "Getting started", "Overview",
     "RustTD6's own mod format: plain files, built on your computer, loaded by the native client.",
     f"""
<p class="lead">Mods are authored in files, not an in-game editor. You describe what you want in a Python
script (or any language that writes JSON), build it once into a <code>mod.json</code> manifest, and RustTD6
compiles that into its native simulation. Optional event scripts, written in Rhai or Rust, add real running code and
custom in-match UI.</p>

<div class="cards">
  <a class="card" href="/docs/quick-start/"><strong>Quick start</strong><span>Your first tower, bloon and mode in five minutes.</span></a>
  <a class="card" href="/docs/first-script/"><strong>Your first script</strong><span>A step-by-step mod that pays a bonus every round.</span></a>
  <a class="card" href="/docs/content/"><strong>Content operations</strong><span>Clone, patch, copy and rearrange the game's data.</span></a>
  <a class="card" href="/docs/scripts/"><strong>Event scripts</strong><span>Rhai callbacks that react to rounds, pops and towers.</span></a>
  <a class="card" href="/docs/ui/"><strong>Custom UI</strong><span>Native panels, buttons and popups owned by your script.</span></a>
  <a class="card" href="/docs/entities/"><strong>Entities &amp; hooks</strong><span>Inspect and edit live towers, bloons and projectiles.</span></a>
  <a class="card" href="/docs/models/"><strong>Custom models</strong><span>Import OBJ meshes or bake rigged Blender animation.</span></a>
  <a class="card" href="/docs/cheat-sheet/"><strong>Cheat sheet</strong><span>Every call, hook and command on one page.</span></a>
</div>

<h2 id="steps">Start simple, go further when you need to</h2>
<ol class="flow">
  <li><strong>Change the game's data.</strong> New towers, bloons and modes with a few lines of Python: <a href="/docs/quick-start/">Quick start</a>.</li>
  <li><strong>Add a script.</strong> React to rounds and pops, give cash, build panels: <a href="/docs/first-script/">Your first script</a>.</li>
  <li><strong>Work with single entities.</strong> <a href="/docs/api2/">API 2</a> adds per-bloon data, timers, queries, hit events and statuses like poison.</li>
  <li><strong>Write the script in Rust.</strong> <a href="/docs/wasm/">WebAssembly scripts</a> do the same job as Rhai in a compiled language.</li>
</ol>
<p>Each step is optional. Most mods never need the last two.</p>

<h2 id="how">How a mod runs</h2>
<ol class="flow">
  <li><strong>Author.</strong> Write <code>mods/&lt;id&gt;/mod.py</code> using the SDK (<code>tools/modsdk.py</code>).</li>
  <li><strong>Build.</strong> <code>python tools/modsdk.py build mods/&lt;id&gt;/mod.py</code> writes <code>mod.json</code>. Your script runs only when you build it.</li>
  <li><strong>Load.</strong> In the client, open Mods, press Reload Mods and enable it. The manifest is validated and compiled into native data.</li>
  <li><strong>Play.</strong> Start a new local game. Edit, rebuild and reload as often as you like, with no client restart.</li>
</ol>

<h2 id="what">What you can change</h2>
<ul class="checks">
  <li>New towers cloned from existing ones, with their own stats, projectiles, upgrades, shop position and models</li>
  <li>New bloons, edits to rounds and round groups, and new or changed modes</li>
  <li>Any existing native field through JSON Pointer paths (<code>set</code>, <code>copy</code>, <code>insert</code>, <code>remove</code>)</li>
  <li>Text and visibility of existing menu nodes</li>
  <li>Event scripts: cash, lives, spawning, popups, custom UI, entity queries and behaviour interceptors</li>
  <li>With <a href="/docs/api2/">API 2</a>: per-entity data and timers, hit and leak events, statuses, and tints, icons and bars</li>
  <li>With API 2: <a href="/docs/camera/">cameras</a>, <a href="/docs/input/">keys and mouse</a>, <a href="/docs/shaders/">shaders</a> and a <a href="/docs/presentation/">presentation layer</a> that runs on each player's machine every frame</li>
</ul>

{note("This is not a MelonLoader compatibility layer: BTD6 MelonLoader mods do not run in RustTD6, and no DLLs are injected. Never bundle or redistribute extracted BTD6 content in a mod.")}

<h2 id="scope">Where mods apply</h2>
<p>Content mods apply to every local game. Official events bypass local content mods.
In private co-op rooms the host's room mod set replaces each player's local selection.</p>
""")

page("quick-start", "Getting started", "Quick start",
     "Build and load a mod that adds a tower, a bloon and a mode.",
     f"""
<h2 id="needs">You need</h2>
<ul>
  <li>An installed copy of RustTD6. The SDK ships with it at <code>tools/modsdk.py</code>.</li>
  <li>Python 3.10 or newer (only for building; nothing runs in Python during play).</li>
</ul>

<h2 id="systems">On Windows, macOS and Linux</h2>
<p>RustTD6 installs into a folder of its own. The SDK is in its <code>tools</code> folder and your mods go in its
<code>mods</code> folder; <strong>Open Mods Folder</strong> on the Mods screen opens it. Setup also puts a Python
there, so you don't have to install one.</p>
{table(["System", "Installation folder", "Its Python"], [
    ["Windows", "<code>%LOCALAPPDATA%\\RustTD6</code> (or the folder you picked in setup)", "<code>python\\python.exe</code>"],
    ["macOS", "<code>~/Library/Application Support/RustTD6</code>", "<code>python/bin/python3</code>"],
    ["Linux", "<code>~/.local/share/RustTD6</code>", "<code>python/bin/python3</code>"],
])}
<p>Your own Python works too: <code>py</code> or <code>python</code> on Windows, <code>python3</code> on macOS and Linux.</p>

<h2 id="write">1. Write the mod</h2>
<p>Save this as <code>mods/quickstart/mod.py</code>, next to your game. <a href="/mods/quickstart.py" download>Download it</a>.</p>
{code('''# The SDK supplies Mod when it builds this script.
mod = Mod("quickstart", "Quick Start",
          description="A custom dart, bloon and mode.")

dart = mod.tower("dart", base="DartMonkey", cost=100)
dart.projectile(damage=3, pierce=4)
dart.weapon(rate=0.5)

mod.bloon("durable-red", base="Red", maxHealth=5)
mod.mode("training", base="Medium", cash=2000, lives=300)''', "python")}

<h2 id="build">2. Build its manifest</h2>
<p>From the installation folder:</p>
{code("python tools/modsdk.py build mods/quickstart/mod.py", "shell")}
<p>With the Python that setup installed, on each system:</p>
{code("""# Windows (PowerShell)
cd $env:LOCALAPPDATA\\RustTD6
.\\python\\python.exe tools\\modsdk.py build mods\\quickstart\\mod.py

# macOS
cd ~/Library/Application\\ Support/RustTD6
python/bin/python3 tools/modsdk.py build mods/quickstart/mod.py

# Linux
cd ~/.local/share/RustTD6
python/bin/python3 tools/modsdk.py build mods/quickstart/mod.py""", "shell")}
<p>This writes <code>mods/quickstart/mod.json</code>. You can also generate the same JSON from another language.</p>

<h2 id="enable">3. Enable it</h2>
<ol>
  <li>Turn on <strong>Settings → Advanced → UI → Show Mods Button</strong>.</li>
  <li>Open <strong>Mods</strong> and press <strong>Reload Mods</strong>.</li>
  <li>Flip the switch beside <em>Quick Start</em>. Selecting its row only previews its properties and settings.</li>
</ol>

<h2 id="play">4. Play</h2>
<p>Start a new local game. Your tower is in the shop, your bloon is in Sandbox, and the mode screen has a
custom-mode selector with <em>training</em>.</p>

<h2 id="iterate">Edit, rebuild, reload</h2>
<p>Change the script, build again, then press Reload Mods. Changes apply to the next new or restarted game.
A match already in progress keeps the definitions it started with.</p>
{note("Hiding the Mods button doesn't disable enabled mods. Enabling and selecting are separate: the switch controls whether a mod is active.", "tip")}
""")

page("first-script", "Getting started", "Your first script",
     "Step by step: a mod that pays a growing bonus after every round.",
     f"""
<p class="lead">Content edits change the game's data. Scripts add behaviour that runs during a match. This
tutorial builds a small script mod from an empty folder.</p>

<h2 id="folder">1. Make the folder</h2>
<p data-doc-lang="rhai">Create <code>mods/round-bonus/</code> next to your game, with two files in it.</p>
<p data-doc-lang="wasm">Create a Rust crate <code>tools/mod_examples/round-bonus/</code> in the
<a href="{GH}">RustTD6 repository</a> (see <a href="/docs/wasm/#needs">what you need</a>), with a
<code>Cargo.toml</code>, a <code>src/lib.rs</code> and a <code>mod.py</code>.</p>

<h2 id="mod">2. Write mod.py</h2>
{code('''mod = Mod("round-bonus", "Round Bonus", description="Extra cash every round.")
mod.script("bonus", file="bonus.rhai")''', "python")}
{code(BONUS_PY_RS, "python", "wasm")}
<p>The mod has no content edits, just one script. <code>file</code> is read from the same folder when you build.</p>

[[wasm]]
<h2 id="cargo">Write Cargo.toml</h2>
{code(cargo_toml("round-bonus"), "toml")}
[[/]]

<h2 id="script" data-doc-lang="rhai">3. Write bonus.rhai</h2>
<h2 id="script-rust" data-doc-lang="wasm">3. Write src/lib.rs</h2>
{code('''fn on_new_game(ctx) {
    this.bonus = 50;
    [#{op: "popup", title: "Round Bonus",
      body: "You get extra cash after every round."}]
}

fn on_round_end(ctx) {
    if ctx.sandbox { return []; }
    let paid = this.bonus;
    this.bonus += 25;
    [#{op: "cash", amount: paid}]
}''', "rhai")}
{code(BONUS_RS, "rust")}
<ul>
  <li><code>on_new_game</code> runs once when the match starts. It stores the first bonus in <code data-doc-lang="rhai">this</code><span data-doc-lang="wasm">a static</span> and shows a popup.</li>
  <li><code>on_round_end</code> runs after every round. It skips Sandbox, pays the bonus, and raises it by 25 for next time.</li>
  <li data-doc-lang="rhai">Each callback returns a list of commands. An empty list, <code>[]</code>, means "do nothing".</li>
  <li data-doc-lang="wasm">A hook is an exported <code>extern "C" fn()</code> named like the Rhai callback, with no argument and no
  return value. It reads the match with calls such as <code>ctx::sandbox()</code> and sends each command with
  the typed builders in <code>cmd</code> (<code>cmd::cash(50.0).send()</code>), which write it, by number, into the module's own
  command buffer: no JSON, and no host call.</li>
</ul>

<h2 id="build">4. Build and play</h2>
{code("python tools/modsdk.py build mods/round-bonus/mod.py", "shell", "rhai")}
{code("""cd tools/mod_examples/round-bonus
cargo build --release --target wasm32-unknown-unknown
cd ../../..
python tools/modsdk.py build tools/mod_examples/round-bonus/mod.py \\
    --out mods/round-bonus/mod.json""", "shell", "wasm")}
<p>Open <strong>Mods</strong>, press <strong>Reload Mods</strong>, switch on <em>Round Bonus</em> and start a new
game. The popup appears, and your cash jumps after each round: 50, then 75, then 100.</p>

<h2 id="next">Take it further</h2>
<ul>
  <li data-doc-lang="rhai">Scale with progress instead: <code>[#{{op: "cash", amount: 50 + ctx.round * 10}}]</code>.</li>
  <li data-doc-lang="wasm">Scale with progress instead: pay <code>50 + ctx::round() as i64 * 10</code>.</li>
  <li>Send extra bloons at the start of each round with <code>on_round_start</code> and a <code>spawn</code> command.</li>
  <li>Add a button and a panel with <a href="/docs/ui/">Custom UI</a>.</li>
  <li>React to single hits or poison bloons with <a href="/docs/api2/">API 2</a>.</li>
</ul>
{note("If a callback errors or returns a bad command, that script is switched off for the rest of the match. See <a href='/docs/troubleshooting/'>Troubleshooting</a>.", "tip")}
<p>Every hook, field and command is listed in <a href="/docs/scripts/">Event scripts</a>.</p>
""")

page("api2", "Getting started", "About Mod API versions",
     "What API 1 and API 2 each cover, how to pick one with api_version, and what API 2 adds: scripts that act on single bloons, towers and projectiles.",
     f"""
<p class="lead">API 1 scripts mostly react to the match. API 2 lets a script follow individual entities: remember
something about this bloon, wake up later for that tower, hear about each hit, or put a status on a target and let
the game run it.</p>

<h2 id="adds">What it adds</h2>
<ul class="checks">
  <li><a href="/docs/entity-api/">References, data and timers</a>: read and change one entity, keep your own data on it, wake up for it later, and search for others</li>
  <li><a href="/docs/events/">Events</a>: hits, leaks, spawns and ends, and who dealt the damage</li>
  <li><a href="/docs/statuses/">Statuses</a>: poison, slows and auras that the game counts down for you</li>
  <li><a href="/docs/visuals/">Visuals</a>: tints, icons, bars, effects and floating text</li>
  <li><a href="/docs/projectiles/">Projectiles</a>: put road spikes, mines, explosions or your own projectile on the map</li>
  <li><a href="/docs/input/">Keys &amp; mouse</a>: players' key presses, clicks, moves and scrolling, the same in co-op</li>
  <li><a href="/docs/camera/">Camera</a>: your own world camera, a mouse look and a pointer lock</li>
  <li><a href="/docs/shaders/">Shaders</a>: GLSL fragment hooks for sprites, particles, the map, the post pass and models, with data textures and uniforms your script fills</li>
  <li><a href="/docs/presentation/">Presentation layer</a>: a second module that runs on each player's machine every frame, for a camera, screen text and shader data that must not wait for co-op</li>
  <li><a href="/docs/versus/">Players &amp; versus</a>: who did what in co-op, cash per player, lanes, holding back abilities and rounds</li>
</ul>
<p>All of it except the presentation layer and shader data is available from Rhai and from <a href="/docs/wasm/">WebAssembly</a>, with the same timing.
Those two belong to a Wasm script's presentation module (Rust, or Rhai source).</p>

<h2 id="versions">API 1 and API 2</h2>
<p>A mod picks its version with <code>api_version</code> in the manifest. API 2 includes everything in API 1, so
there is one reference, and it marks which version each feature needs. Rhai mods that don't use anything new can
stay on 1; Rust (Wasm) scripts need 2.</p>

<h2 id="on">Turn it on</h2>
{code('mod = Mod("my-mod", "My Mod", api_version=2)', "python")}
<p>Everything API 1 has keeps working. Without <code>api_version=2</code> the new calls are errors (which switch the
script off) and the new hooks never run.</p>

<h2 id="example">Example: poison on every hit</h2>
<p>Declare the status in <code>mods/poison-hits/mod.py</code>:</p>
{code(POISON_PY, "python", "rhai")}
{code(POISON_PY_RS, "python", "wasm")}
<p data-doc-lang="rhai">Apply it from <code>mods/poison-hits/poison.rhai</code>:</p>
<p data-doc-lang="wasm">Apply it from the Rust module <code>src/lib.rs</code>:</p>
{code(POISON_RHAI, "rhai")}
{code(POISON_RS, "rust")}
<p>That is the whole mod. Each hit from a tower adds a stack, up to 5. The game counts the three seconds down, deals
1 damage per stack every half second, credits the pops to the tower, and tints the bloon and draws a bar. Your
script only runs when something is hit.</p>
{code("python tools/modsdk.py build mods/poison-hits/mod.py", "shell", "rhai")}
<p data-doc-lang="wasm">Build the module and the manifest as in <a href="/docs/wasm/#build">WebAssembly mods</a>, with the crate named <code>poison-hits</code>.</p>

<h2 id="next">Next</h2>
<p>Start with <a href="/docs/entity-api/">References, data &amp; timers</a>, or read a working mod under
<a href="/docs/examples/#api2">Examples</a>.</p>
""")

page("first-wasm", "Getting started", "Your first Wasm mod on Windows",
     "From an empty folder to a Rust mod running in the game, every command in PowerShell.",
     f"""
<p class="lead">This builds a small mod in Rust that pays a growing cash bonus at the end of every round. It takes about
fifteen minutes, most of it installing Rust. Every command is for <strong>PowerShell</strong> on Windows; nothing here needs
<code>sh</code>. <a href="/docs/wasm/">WebAssembly mods</a> is the reference this page leads into.</p>

<h2 id="install">1. Install the tools</h2>
<ol>
  <li><strong>Rust.</strong> Get <code>rustup-init.exe</code> from <a href="https://rustup.rs/" target="_blank" rel="noopener">rustup.rs</a>
  and accept the defaults. It needs Rust 1.85 or newer.</li>
  <li><strong>Python</strong> 3.10 or newer, from <a href="https://www.python.org/downloads/" target="_blank" rel="noopener">python.org</a>
  (tick "Add python.exe to PATH").</li>
  <li><strong>The RustTD6 repository</strong>, which holds the Rust SDK: download it from <a href="{GH}">GitHub</a> or
  <code>git clone {GH}</code>.</li>
</ol>
<p>Open a new PowerShell window in the repository folder, add the WebAssembly target and check all three answer:</p>
{code("""rustup target add wasm32-unknown-unknown
rustc --version
python --version""", "shell")}
{note("If <code>python</code> opens the Microsoft Store or isn't found, use <code>py</code> in its place in every command below.", "tip")}

<h2 id="folder">2. Make the mod's folder</h2>
<p>A Rust mod is a small Rust library next to a Python build file. Put it beside the repository's examples, so the path to
the SDK is short:</p>
{code("""mkdir tools\\mod_examples\\first-wasm\\src
cd tools\\mod_examples\\first-wasm""", "shell")}
<p>Create these three files in it. <code>Cargo.toml</code>:</p>
{code(FIRST_WASM_TOML, "toml")}
<p><code>src\\lib.rs</code>, the script itself:</p>
{code(FIRST_WASM_RS, "rust")}
<p><code>mod.py</code>, which names the mod and points at the module Rust will build (dashes in the package name become
underscores in the file name):</p>
{code(FIRST_WASM_PY, "python", "wasm")}
<p>A hook is an exported function named after its event, here <code>on_round_end</code>. The
<a href="/docs/scripts/#hooks">event list</a> has the rest, and <a href="/docs/wasm/#read">Reading and answering</a> shows
what a hook can read and do.</p>

<h2 id="build">3. Build it</h2>
<p>Still in the mod's folder, compile the module. Then go back to the repository folder and build the manifest into the
game's <code>mods</code> folder:</p>
{code("""cargo build --release --target wasm32-unknown-unknown
cd ..\\..\\..
python tools\\modsdk.py build tools\\mod_examples\\first-wasm\\mod.py --out mods\\first-wasm\\mod.json""", "shell")}
<p>The first <code>cargo build</code> takes a minute or two. The second command writes <code>mods\\first-wasm\\mod.json</code>
and copies the module beside it, under <code>assets\\scripts</code>. If your game is installed somewhere else, point
<code>--out</code> at its <code>mods</code> folder; the last folder must be named <code>first-wasm</code>, after the mod's ID.</p>

<h2 id="play">4. Turn it on and play</h2>
<ol>
  <li>To see the script's <code>log</code> lines in the game, set this in the PowerShell window you start the game from:
  <code>$env:RRBTD6_MOD_LOG = "screen"</code></li>
  <li>Start RustTD6. Turn on <strong>Settings → Advanced → UI → Show Mods Button</strong> if you haven't.</li>
  <li>Open <strong>Mods</strong>, press <strong>Reload Mods</strong> and flip the switch beside <em>First Wasm</em>.</li>
  <li>Start a new game and finish a round. Your cash goes up by the bonus, and a line such as
  <code>Mod log first-wasm:bonus: round 1: paid 60</code> shows.</li>
</ol>

<h2 id="change">5. Change it</h2>
<p>Edit <code>src\\lib.rs</code>, run the two build commands again, press <strong>Reload Mods</strong> and start a new game.
The game doesn't need a restart. A match already under way keeps the module it started with.</p>

<h2 id="wrong">If something goes wrong</h2>
<ul>
  <li><strong><code>can't find crate for core</code>:</strong> the WebAssembly target isn't installed. Run
  <code>rustup target add wasm32-unknown-unknown</code> again.</li>
  <li><strong><code>failed to read ... modsdk-rs</code>:</strong> the folder isn't two levels under <code>tools</code>. Fix the
  <code>path</code> in <code>Cargo.toml</code> so it reaches <code>tools\\modsdk-rs</code>.</li>
  <li><strong>The build file can't find the <code>.wasm</code>:</strong> run <code>cargo build</code> first, and check the file
  name in <code>mod.py</code> against <code>target\\wasm32-unknown-unknown\\release</code>.</li>
  <li><strong>The mod isn't in the list:</strong> its folder under <code>mods</code> must be named <code>first-wasm</code>.</li>
  <li><strong>A toast says the script stopped:</strong> it names the reason, such as a panic's message and line.
  <a href="/docs/troubleshooting/">Troubleshooting</a> has more.</li>
</ul>

<h2 id="next">Where next</h2>
<div class="cards">
  <a class="card" href="/docs/wasm/"><strong>WebAssembly mods</strong><span>Everything a module can read and answer, and its limits.</span></a>
  <a class="card" href="/docs/entity-api/"><strong>Entity API</strong><span>Bloons, towers and projectiles by reference.</span></a>
  <a class="card" href="/docs/examples/"><strong>Example mods</strong><span>Twenty finished mods to read and rebuild.</span></a>
  <a class="card" href="/docs/recipes/"><strong>Recipes</strong><span>Short answers to common wants.</span></a>
</div>
""")

page("wasm", "Getting started", "WebAssembly mods",
     "Write your mod's scripts in Rust, compiled to sandboxed WebAssembly modules.",
     f"""
<p class="lead">A script can be a WebAssembly module instead of Rhai source. Rhai and Wasm scripts have the same hooks
and can run side by side, even in one mod. Start with <a href="/docs/first-script/">Rhai</a> unless you already know
Rust or your script does a lot of work every step.</p>

<h2 id="needs">You need</h2>
<ul>
  <li><code>api_version=2</code> in the mod (<code>Mod(..., api_version=2)</code>): Wasm scripts start at <a href="/docs/api2/">API 2</a>.</li>
  <li>Rust 1.85 or newer, with the Wasm target: <code>rustup target add wasm32-unknown-unknown</code>. On Windows,
  macOS and Linux alike, <a href="https://rustup.rs">rustup.rs</a> installs Rust; run the target command after it in a new terminal.</li>
  <li>Python 3.10 or newer, to build the manifest</li>
  <li>The <a href="{GH}">RustTD6 repository</a>: the Rust SDK is <a href="{GH}/tree/main/tools/modsdk-rs"><code>tools/modsdk-rs</code></a></li>
</ul>

<h2 id="first">A first module</h2>
<p>This is the <a href="{GH}/tree/main/tools/mod_examples/wasm-shield">Wasm Shield</a> example: it absorbs the first
five hits on any bloon and pays $100 each round.</p>
{code(WASM_SHIELD, "rust")}
<p>A hook is an exported <code>extern "C" fn()</code> with the same name as the Rhai callback. There is no
<code>this</code>: keep state in statics. A script must be <code>#![no_std]</code>.</p>
<p>Its <code>Cargo.toml</code> (the path assumes your folder sits in <code>tools/mod_examples/</code>):</p>
{code(CARGO_TOML, "toml")}
<p>And its <code>mod.py</code>:</p>
{code(SHIELD_PY, "python")}

<h2 id="build">Build it</h2>
{code("""cd tools/mod_examples/wasm-shield
cargo build --release --target wasm32-unknown-unknown
cd ../../..
python tools/modsdk.py build tools/mod_examples/wasm-shield/mod.py \\
    --out mods/wasm-shield/mod.json""", "shell")}
<p>Point <code>--out</code> at your game's <code>mods/</code> folder if the repository is somewhere else. The SDK copies
the module into the mod's <code>assets/scripts/</code> and records its SHA-256 in the manifest. A mod with a module
<strong>must be in a folder named after its ID</strong>. Then reload, enable and start a new match as usual.</p>
<p>To build the repository's examples in one go, run <code>sh tools/mod_examples/build_all.sh [example ...]</code>, or in a
Windows shell <code>powershell -ExecutionPolicy Bypass -File tools\\mod_examples\\build_all.ps1 [example ...]</code>.</p>
<p>A script that fails is off for the rest of the match, and a toast says which one and why: "ran out of fuel", or for a
Rust panic its message and place. The SDK keeps the panic message for the game (feature <code>panic-message</code>, on by
default, about 2 KiB in a module that can panic; <code>default-features = false</code> leaves it out).</p>

<h2 id="template">Start from the template</h2>
<p>To start a new Rust mod without copying an example, use the template in
<a href="{GH}/tree/main/tools/modsdk-rs/template"><code>tools/modsdk-rs/template</code></a> with
<a href="https://github.com/cargo-generate/cargo-generate">cargo-generate</a> (<code>cargo install cargo-generate</code>):</p>
{code("""cargo generate --git https://github.com/blinkywink/rrbtd6 tools/modsdk-rs/template --name my-mod""", "shell")}
<p>It asks for the mod's name and where the SDK is. Leave the SDK path empty to get it from GitHub, or give the path to
<code>tools/modsdk-rs</code> in your checkout to build against your copy. You get a <code>Cargo.toml</code>, a
<code>mod.py</code>, a <code>src/lib.rs</code> with two hooks and a README with the build commands above.</p>

<h2 id="debugging">Debugging</h2>
<p><code>log(text)</code> says a line for you, the mod's author. The game prints it as
<code>Mod log &lt;mod id&gt;:&lt;script id&gt;: &lt;text&gt;</code> and never reads it back, so a line changes nothing in a
match, its co-op checksum or a replay. A presentation module has <code>present::frame::log</code>, and a Rhai script's
<code>print</code> and <code>debug</code> go to the same place.</p>
{code(WASM_LOG_RS, "rust")}
<p>Lines go to the game's console output. A Windows build has no console, so set the environment variable
<code>RRBTD6_MOD_LOG</code> before you start the game: <code>screen</code> shows each line as a toast in the game, and
anything else is a file the lines are added to.</p>
{code("""# PowerShell
$env:RRBTD6_MOD_LOG = "screen"        # or a file: "mod_log.txt"
# sh
RRBTD6_MOD_LOG=mod_log.txt ./btd6-game""", "shell")}
<p>A line is cut at 200 characters and put on one line; a text over 1 KiB is refused (<code>log</code> in the SDK cuts
it for you). The game keeps at most 60 lines a second and then says how many it dropped. Each byte costs 1 fuel, so a
<code>log</code> left in a shipped mod is cheap, but take out the ones in hot hooks.</p>

<h2 id="read">Reading and answering</h2>
{table(["Rust", "What it does"], [
    ["<code>ctx::cash()</code>, <code>lives()</code>, <code>round()</code>, <code>tick()</code>, <code>popped()</code>, <code>tower_count()</code>, <code>bloon_count()</code>, <code>sandbox()</code>", "The match, as numbers, in any hook"],
    ["<code>bloon::hp()</code>, <code>layer()</code>, <code>x()</code>, <code>distance()</code>, …", "The hit bloon, in <code>before_damage</code>"],
    ["<code>event::damage()</code>, <code>pierce()</code>, <code>speed()</code>, …", "<code>before_damage</code> has <code>damage</code>; <code>before_fire</code> has them all"],
    ["<code>bloon_is(\"Red\")</code>, <code>bloon_has_tag(tag)</code>", "Tests on the hit bloon"],
    ["<code>num(id)</code>, <code>event_text(id, &amp;mut buf)</code>", f"Any field by number (<code>fields::id::EVENT_COST</code>; the <a href='/docs/fields/'>field list</a>); text fields such as <code>EVENT_TOWER</code> with <code>event_text</code>"],
    ["<code>helpers::track_count()</code>, <code>track_info(path)</code>, <code>point_at(path, distance)</code>, <code>closest_point(x, y)</code>, <code>ability(tower, index)</code>, <code>hero_level_xp(tower, level)</code>, <code>next_upgrade(tower, path)</code>, <code>players()</code>, <code>cash_of(slot)</code>", "Read helpers: numbers in, numbers out, <code>None</code> when the answer isn't there. Signatures and what they return are under <a href='/docs/entities/#helpers'>Read helpers</a>"],
    ["<code>Query::bloons()…rows(&amp;[fields], &amp;mut out)</code>", "Entities and their fields in one call: a row per match"],
    ["<code>decide::cancel()</code>, <code>damage(v)</code>, <code>count(n)</code>, <code>speed(v)</code>, <code>pierce(v)</code>, <code>direction(v)</code>, <code>unsubscribe()</code>", "An interceptor's decision (<code>before_*</code> only)"],
    ["<code>cmd::cash(amount)</code> … <code>.send()</code>", "Any <a href='/docs/scripts/#commands'>command</a>: required fields are arguments, optional ones methods (<code>.player(1)</code>); a nested value (a widget, a query) is built in a closure with <code>str</code>, <code>num</code>, <code>map(key)</code> … <code>end()</code>. Not from <code>before_*</code> hooks"],
])}
<p>Every module of the Rust SDK; the API 2 ones need <code>api_version=2</code> (<a href="/docs/api2/">About Mod API versions</a>).</p>
{versioned(["Module", "What it is for"], [
    ["<code>ctx</code>, <code>bloon</code>, <code>event</code>", "The match, the hit bloon and the hook's event, as numbers (above)"],
    ["<code>cmd</code>, <code>helpers</code>, <code>fields</code>", "Typed command builders, read helpers and the field ids, generated from the engine's tables"],
    ["<code>decide</code>", "An interceptor's decision (cancel, change damage, count, speed...)"],
    ["<code>entity</code>", "<a href='/docs/entity-api/'>Bloons, towers and projectiles by reference</a>: get, set, damage, data and timers"],
    ["<code>events</code>", "What the <a href='/docs/events/'>hit, bloon, projectile and status hooks</a> were about: the hit, the source, the bloon's track"],
    ["<code>status</code>", "<a href='/docs/statuses/'>Statuses</a>: apply, remove and read stacks"],
    ["<code>visual</code>", "<a href='/docs/visuals/'>Looks on entities</a>: tint, icon, bar, effect, floating text"],
    ["<code>projectile</code>", "<a href='/docs/projectiles/'>Projectiles</a> from your templates"],
    ["<code>players</code>, <code>track</code>", "<a href='/docs/versus/'>Co-op players</a> (mask, count, cash, ending the match) and the map's tracks (count, the nearest point)"],
    ["<code>input</code>", "<a href='/docs/input/'>Keys and mouse</a> in <code>on_key</code> and <code>on_mouse</code>, stamped with the player"],
    ["<code>camera</code>", "<a href='/docs/camera/'>The world camera</a>: set, reset, look mode, pointer lock"],
    ["<code>present</code> (with <code>present::frame</code>)", "The <a href='/docs/presentation/'>presentation module</a>'s side and its link to the sim module: publish, queues, messages, per-frame calls"],
    ["<code>shader</code>", "<a href='/docs/shaders/'>Shader data</a>: textures and uniforms, written from a presentation module only"],
], ("entity", "events", "status", "visual", "projectile", "players", "track", "input", "camera", "present", "shader"))}

<h2 id="limits">Limits</h2>
<p>Wasm is metered in <em>fuel</em>, roughly a count of instructions run.</p>
{table(["Limit", "Value"], [
    ["Module size", "1 MiB"],
    ["Memory", "4 MiB"],
    ["Fuel per call", "1,000,000. Going over disables the script for the match."],
    ["Debug lines (<code>log</code>)", "1 KiB a call, shown up to 200 characters; 60 lines a second kept; 1 fuel a byte"],
    ["Fuel per script per simulation step", "20,000,000, plus a 2,000,000 reserve for <code>on_tick</code> and <code>on_timer</code> (always enough for one full-limit call). A call that might not get its full allowance is skipped for that step."],
    ["Commands per callback", "512; the SDK's command buffer holds 64 KiB (the host takes up to 256 KiB)"],
    ["<code>tick_interval</code>", "1–3600 simulation steps"],
])}
<ul>
  <li>Only the SDK's imports are available: no files, network or clock.</li>
  <li>Modules that change tables at run time (<code>table.set</code>, <code>grow</code>, <code>fill</code>, <code>copy</code>, <code>init</code>, <code>elem.drop</code>) or have mutable reference globals are refused.</li>
  <li>Floating point is deterministic, so co-op players compute the same results. A room sends the module to every player like model art.
  <code>no_std</code> has no <code>sqrt</code>: use the SDK's <code>rtd6_mod::sqrt</code> (within 1 ulp, the same bits on every player).</li>
</ul>

<h2 id="imports">Host imports</h2>
<p>The SDK wraps all of these; you only need the raw list to write a module in another language. Pointers and lengths are
into the module's own memory; strings are UTF-8. A result is 0 done, 1 entity gone, 2 refused, unless the line says
otherwise. Every import needs <code>api_version: 2</code>. Sim modules import <code>rtd6</code>,
<a href="/docs/presentation/">presentation modules</a> <code>rtd6_present</code>.</p>
{imports_body()}
""")

page("recipes", "Getting started", "Recipes",
     "Short, complete answers to common modding tasks.",
     f"""
<p>Each recipe uses only the documented API. Put the Python lines in your <code>mod.py</code> after
<code>mod = Mod(...)</code><span data-doc-lang="rhai">, and the Rhai in a script embedded with <code>mod.script(...)</code></span><span data-doc-lang="wasm">, and the Rust in the <code>src/lib.rs</code> of a
<a href="/docs/wasm/">Wasm script</a> crate (add <code>#![no_std]</code> at the top, and <code>mod.wasm_script(...)</code> to <code>mod.py</code>)</span>.</p>

<h2 id="price">Change a tower's price</h2>
{code('mod.set("/towers/DartMonkey/cost", 100)', "python")}

<h2 id="cash">Start a mode with more cash and lives</h2>
{code("""mod.set("/modes/Medium/cash", 1500)
mod.all_modes(lives=500)            # every mode defined so far""", "python")}

<h2 id="faster-dart">A faster, harder-hitting copy of a tower</h2>
{code("""dart = mod.tower("sharp-dart", base="DartMonkey", cost=250)
dart.weapon(rate=0.4)               # seconds between shots
dart.projectile(damage=2, pierce=5)
dart.shop(after="DartMonkey")""", "python")}

<h2 id="tough-bloon">A tougher bloon</h2>
{code('mod.bloon("armoured-red", base="Red", maxHealth=20, isCamo=True)', "python")}

<h2 id="shop">Hide or move shop entries</h2>
{code("""mod.existing_tower("BananaFarm").shop(visible=False)
mod.existing_tower("SniperMonkey").shop(index=0, category="primary")""", "python")}

<h2 id="round-bonus">Pay a growing bonus every round</h2>
{code("""fn on_new_game(ctx) { this.bonus = 50; [] }
fn on_round_end(ctx) {
    if ctx.sandbox { return []; }
    this.bonus += 25;
    [#{op: "cash", amount: this.bonus}]
}""", "rhai")}
{code(R_BONUS_RS, "rust")}

<h2 id="shield">A shield that absorbs the first 10 health hits</h2>
{code("""fn on_new_game(ctx) { this.charges = 10; [] }
fn before_damage(ctx) {
    this.charges -= 1;
    #{cancel: true, unsubscribe: this.charges <= 0}
}""", "rhai")}
{code(R_SHIELD_RS, "rust")}
<p>The last charge applies its decision and then mutes the hook, so later hits cost nothing.</p>

<h2 id="no-sell">Stop a tower type being sold</h2>
{code('fn before_sell(ctx) { #{cancel: ctx.event.tower == "DartMonkey"} }', "rhai")}
{code(R_NOSELL_RS, "rust")}

<h2 id="double">Double every projectile's damage</h2>
{code("fn before_fire(ctx) { #{damage: ctx.event.damage * 2} }", "rhai")}
{code(R_DOUBLE_RS, "rust")}

<h2 id="wave">Send an extra wave every fifth round</h2>
{code("""fn on_round_start(ctx) {
    if ctx.round % 5 != 4 { return []; }
    [#{op: "spawn", name: "Pink", count: 20, spacing: 0.15},
     #{op: "popup", title: "Bonus wave", body: "20 Pinks incoming!"}]
}""", "rhai")}
{code(R_WAVE_RS, "rust")}

<h2 id="heal">Top up lives when they get low</h2>
{code("""fn on_round_end(ctx) {
    if ctx.lives < 20 { return [#{op: "lives", value: 20}]; }
    []
}""", "rhai")}
{code(R_HEAL_RS, "rust")}
{note("Commands from one callback are validated together; if any is invalid, none apply and the script stops for that match.", "tip")}
""")

page("mods-menu", "Getting started", "The Mods menu",
     "Finding, enabling and previewing installed mods, and mod artwork.",
     """
<h2 id="list">Installed mods</h2>
<p>The Mods screen lists every folder in <code>mods/</code> that has a valid <code>mod.json</code>, up to 256 folders.
<strong>Open Mods Folder</strong> opens the installation directory. Enabled IDs are saved in local settings
under <code>mods</code>; missing or invalid enabled IDs are reported rather than silently removed.</p>

<h2 id="search">Search and filters</h2>
<p>The search box matches names, IDs and descriptions as you type. <em>All</em>, <em>Enabled</em> and
<em>Disabled</em> filters combine with the search. The gold outline marks the mod whose details you're
viewing; its switch controls whether it's enabled. Filtering never changes activation.</p>

<h2 id="catalogue">The online catalogue</h2>
<p>The Mods screen also lists the mods in the <a href="https://github.com/blinkywink/rusttd6-mods">RustTD6 catalogue</a>: each one's
icon, author and version, and whether it's installed, out of date or not installed, with its gallery and description on its page.</p>
<ul>
  <li><strong>Install</strong> or <strong>Update</strong> downloads the mod's zip and refuses it unless its size and SHA-256 match the catalogue.</li>
  <li>Only files under the mod's own folder are unpacked, under 10 MiB in all, and its <code>mod.json</code> must be valid and carry the listed ID and version.</li>
  <li>The new copy replaces the installed one in one step. Your settings for the mod are kept.</li>
  <li>An installed mod starts disabled until you turn it on.</li>
  <li>If the catalogue can't be reached, your installed mods work as always.</li>
</ul>
<p>The site's <a href="/mod-gallery/">Mods page</a> lists the same catalogue. To list your own mod there, see the catalogue repository's README.</p>

<h2 id="controls">Switches and settings</h2>
<p>A mod's page shows the controls its author declared: number
boxes with + and - for <a href="/docs/manifest/#settings">settings</a>. Click a number to type one: Enter saves, Escape cancels. A value
outside the range, or off the step, is refused and the saved one stays. Your choices are kept when the mod is disabled.</p>

<h2 id="icon">Mod artwork</h2>
<p>Put an optional <code>icon.png</code> beside your <code>mod.json</code>:</p>
<ul>
  <li>Transparent or opaque PNG, at most 512 × 512 pixels and 1 MiB.</li>
  <li>The list and details view use the same icon and keep its aspect ratio.</li>
  <li>Missing or invalid images fall back to the standard mod icon.</li>
</ul>
<p>Press Reload Mods after changing artwork. Co-op rooms send the icon and gallery with the mod's <code>assets/</code> files, so players who download the mod see the same page.</p>
""")

# ---------------------------------------------------------------- Content API

page("manifest", "Content API", "The manifest",
     "The fields of mod.json and the rules every manifest must follow.",
     f"""
<p><code>mods/&lt;folder&gt;/mod.json</code> is strict JSON. The SDK writes it for you, but any tool can.</p>
{code('''{
  "api_version": 1,
  "id": "quickstart",
  "name": "Quick Start",
  "version": "1.0.0",
  "description": "A custom dart, bloon and mode.",
  "content": [ ... ]
}''', "json")}

<h2 id="fields">Fields</h2>
{versioned(["Field", "Required", "Rules"], [
    ["<code>api_version</code>", "yes", "<code>1</code>, or <code>2</code> for <a href='/docs/api2/'>API 2</a>"],
    ["<code>id</code>", "yes", "Unique, lowercase, 1–64 ASCII letters, digits or <code>._-</code>, starting alphanumeric. Keep it stable between releases."],
    ["<code>name</code>", "yes", "Nonempty, at most 80 UTF-8 bytes"],
    ["<code>version</code>", "yes", "At most 32 bytes"],
    ["<code>description</code>", "no", "At most 1024 bytes"],
    ["<code>content</code>", "no", "List of content operations (see <a href='/docs/content/'>Content operations</a>)"],
    ["<code>author</code>, <code>icon</code>, <code>gallery</code>", "no", "Shown on the mod's page: the author (64 bytes), an icon PNG and up to 8 gallery screenshots (<a href='/docs/mods-menu/'>The Mods menu</a>)"],
    ["<code>accent</code>", "no", "Colours the mod page's title and headings: one of <code>blue</code>, <code>green</code>, <code>red</code>, <code>orange</code>, <code>yellow</code>, <code>purple</code>, <code>pink</code>, <code>teal</code>"],
    ["<code>statuses</code>", "no", "API 2 only: <a href='/docs/statuses/'>status</a> declarations, at most 32"],
    ["<code>shaders</code>", "no", "API 2 only: <a href='/docs/shaders/'>GLSL fragment hooks</a> (<code>targets</code>, <code>about</code>) and the data textures and uniforms they read (<code>data</code>, <code>uniforms</code>); hooks are at most 16 KiB each and 64 KiB in all. The SDK writes it: <code>shader_hook</code>, <code>shader_data</code>, <code>shader_uniform</code>"],
    ["<code>icons</code>", "no", "API 2 only: <a href='/docs/visuals/#icons'>icon PNGs</a> under <code>assets/</code>, at most 32"],
    ["<code>projectiles</code>", "no", "API 2 only: <a href='/docs/projectiles/'>projectile templates</a> scripts spawn, at most 64"],
    ["<code>input</code>", "no", "API 2 only: <a href='/docs/input/#claims'>keys and buttons</a> the mod claims, and whether it gets mouse moves"],
    ["<code>on_new_sandbox</code>, <code>settings</code>", "no", "Optional Sandbox starting values (<a href='#sandbox'>below</a>); <code>settings</code> also holds the mod's <a href='#settings'>own settings</a>"],
], ('statuses', 'icons', 'projectiles', 'input', 'shaders'))}
<p>Text metadata can't contain control characters. Duplicate IDs are invalid.</p>

<h2 id="order">Order and conflicts</h2>
<ul>
  <li>Operations inside a mod run in written order.</li>
  <li>Mods follow the local Mod Manager order, or sorted ID order by default. Rooms start from sorted IDs.</li>
  <li>An add-on can declare <code>"requires": ["shared-framework"]</code> or call <code>mod.require_mod("shared-framework")</code>. Required mods must be in the enabled set and load first. Missing requirements and cycles report an error. Players install and enable dependencies themselves.</li>
  <li><code>"load_after": ["optional-mod"]</code> (SDK <code>mod.load_after("optional-mod")</code>) applies an ordering rule only when both mods are enabled.</li>
  <li><code>"conflicts": ["alternative-mod"]</code> (SDK <code>mod.conflict_with("alternative-mod")</code>) rejects the pair when both mods are enabled. Either mod can declare it. The error identifies the two mods.</li>
  <li>The SDK prefixes your content IDs with your mod ID, so names don't collide.</li>
  <li>Two writes to the same exact <code>set</code> path conflict.</li>
</ul>

<h2 id="validation">Validation</h2>
<p>Unknown operations, duplicate IDs, missing or misspelled fields, bloon child cycles and conflicting writes are
rejected. Definitions are deserialized before use; an invalid content transaction leaves the base data unchanged
and reports its error in the client log.</p>
{note("A manifest is limited to 4 MiB and 100,000 content edits.", "warn")}
<h2 id="sandbox">Optional: Sandbox starting values</h2>
<p>A mod can also set the cash and lives a new local Sandbox starts with, and let players adjust them from the mod's settings:</p>
{code('''"on_new_sandbox": { "starting_cash": 100000 },
"settings": { "starting_cash": { "min": 0, "max": 1000000, "step": 10000 } }''', "json")}
<p>Values are whole numbers (cash 0–1e12, lives 1–1e9); two enabled mods setting the same value conflict.</p>

<h2 id="settings">Optional: settings of your own</h2>
<p>A mod can offer number settings of its own on the Mods screen and use them in its content. Each has a name (1–32 of
<code>a-z</code>, <code>0-9</code> and <code>_</code>, starting with a letter), a <code>label</code> and a <code>default</code>.
Content refers to one with <code>{{"$setting": "name"}}</code> wherever a number goes in <code>set</code> and <code>patch</code>
values and in the numbers of <a href="/docs/heroes/#upgrade-rules"><code>upgrade_rules</code></a> and
<a href="/docs/heroes/#generate-tiers"><code>generate_tiers</code></a>:</p>
{code('''"settings": { "max_tiers": { "min": 7, "max": 15, "step": 1, "default": 15, "label": "Max Tiers" } },
"content": [ { "op": "upgrade_rules", "max_paths": 3, "max_total": { "$setting": "max_tiers" } } ]''', "json")}
<p>In a Python build file, <a href="/docs/python-sdk/#settings"><code>mod.setting(...)</code></a> writes the entry and returns
the reference.</p>
<p>A mod may have up to 16 settings of its own. The content is checked at each setting's default, lowest and highest value
when the mod loads, so a range the content can't take is reported then. A co-op room's host sends its own values to the room.</p>

<h2 id="editor">Optional: let your editor check mod.json</h2>
<p>If you write <code>mod.json</code> by hand, the <a href="/mods/mod.schema.json">JSON schema</a> lets an editor complete field names and
underline mistakes before the game sees them. In VS Code, add this to <code>.vscode/settings.json</code> in the folder you open:</p>
{code("""{{
  "json.schemas": [
    {{ "fileMatch": ["**/mods/*/mod.json"], "url": "https://rusttd6.com/mods/mod.schema.json" }}
  ]
}}""", "json")}
<p>Don't put a <code>"$schema"</code> line in <code>mod.json</code> itself: the game refuses keys it doesn't know. The game's own check when
the mod loads is still the one that counts; the schema catches most mistakes earlier, not all of them.</p>

<p><a href="{GH}/blob/main/mods/mod.schema.json">JSON schema on GitHub</a> · <a href="{GH}/blob/main/mods/README.md">Format reference on GitHub</a></p>
""")

page("content", "Content API", "Content operations",
     "Every operation a manifest's content list can contain.",
     f"""
<p>The <code>content</code> list is the heart of a mod. Each entry is one operation, applied in order.</p>

<h2 id="tower"><code>tower</code></h2>
{code('''{"op": "tower", "id": "quickstart.dart", "base": "DartMonkey",
 "patch": {"cost": 100}}''', "json")}
<p>Clones a non-hero tower: its upgrade tiers, shop entry and shared visual references. <code>patch</code> changes existing
base fields such as cost, range or icon. No game assets are copied or distributed. A cloned hero joins the hero list, not the
shop; see <a href="/docs/heroes/">Heroes &amp; crosspaths</a>.</p>

<h2 id="bloon"><code>bloon</code></h2>
{code('''{"op": "bloon", "id": "quickstart.durable-red", "base": "Red",
 "patch": {"maxHealth": 5}}''', "json")}
<p>Clones a bloon and adds it to the Sandbox list. Native camel-case fields include <code>maxHealth</code>,
<code>isCamo</code>, <code>speed</code>, <code>radius</code> and <code>children</code>. Children must exist and can't form cycles.</p>

<h2 id="mode"><code>mode</code> and <code>all_modes</code></h2>
{code('''{"op": "mode", "id": "quickstart.training", "base": "Medium",
 "patch": {"cash": 2000}}
{"op": "all_modes", "patch": {"lives": 500}}''', "json")}
<p><code>mode</code> clones a mode; new IDs appear in the mode screen's custom selector (IDs are stable names, not indices).
<code>all_modes</code> patches every mode present at that point in the list.</p>

<h2 id="set"><code>set</code></h2>
{code('''{"op": "set", "path": "/modes/Medium/cash", "value": 1500}
{"op": "set", "path": "/towers/DartMonkey/cost", "value": 100}''', "json")}
<p>Replaces an existing field addressed by a JSON Pointer. Roots:</p>
{table(["Root", "Contains"], [
    ["<code>towers</code>", "Tower definitions (shop cost, range, footprint…)"],
    ["<code>tower_tiers</code>", "Per-tier attacks, weapons, projectiles and upgrades"],
    ["<code>bloons</code>", "Bloon definitions"],
    ["<code>modes</code>", "Difficulties and modes"],
    ["<code>start</code>", "Starting values"],
    ["<code>rounds</code>, <code>round_sets</code>", "Round groups and round sets"],
    ["<code>freeplay</code>", "Freeplay round groups"],
    ["<code>heroes</code>, <code>power_towers</code>, <code>power_projectiles</code>", "Hero and power-tower definitions, and power projectiles"],
])}
<p>Inspect your own <code>local_extracted/game/game.json</code> for native field names and supported behaviours.</p>

<h2 id="upgrade-patch"><code>upgrade_patch</code></h2>
{code('''{"op": "upgrade_patch", "tower": "quickstart.dart", "path": 0, "tier": 2,
 "cost": 250, "name": "Sharper Darts", "stats": {"range": 40}}''', "json")}
<p>Edits an upgrade and every tower state that includes it (later tiers and crosspaths). The SDK's
<a href="/docs/upgrades/"><code>tower.upgrade</code></a> writes it. On a hero, <code>path</code> is 0, <code>tier</code> is the
level, and <code>xp</code> replaces <code>cost</code>.</p>

<h2 id="ability"><code>ability</code></h2>
{code('''{"op": "ability", "tower": "quickstart.quincy", "tier": 12, "name": "Volley",
 "patch": {"cooldown": 50.0, "custom_tag": "volley"}}
{"op": "ability", "tower": "quickstart.quincy", "tier": 15, "name": "Storm of Arrows", "remove": true}''', "json")}
<p>Adds, changes or removes an ability by name in every state that includes the upgrade (<code>tier</code> 0: every state;
on a hero, <code>tier</code> is the level). <code>from</code> copies an existing ability; <code>custom_tag</code> makes it a
scripted ability that calls <code>on_ability</code>. See <a href="/docs/heroes/#abilities">Heroes &amp; crosspaths</a>.</p>

<h2 id="crosspath"><code>crosspath</code></h2>
{code('''{"op": "crosspath", "tower": "quickstart.dart", "high": 2}
{"op": "crosspath", "tower": "quickstart.dart", "paths": 3, "high": 3, "above": 2,
 "states": {"550": "500"}}''', "json")}
<p>Sets a tower's crosspath rule (the game's is 2 paths, 1 of them above tier 2) and fills in the states the rule newly allows.
See <a href="/docs/heroes/#crosspaths">Heroes &amp; crosspaths</a>.</p>

<h2 id="upgrade-rules"><code>upgrade_rules</code> and <code>generate_tiers</code></h2>
{code('''{"op": "upgrade_rules", "max_paths": 3, "max_above": 3}
{"op": "generate_tiers"}''', "json")}
<p><code>upgrade_rules</code> changes which upgrade combinations every non-hero tower may buy, and <code>generate_tiers</code>
builds the states those combinations need by merging existing ones. See
<a href="/docs/heroes/#upgrade-rules">Heroes &amp; crosspaths</a>.</p>

<h2 id="copy"><code>copy</code></h2>
<p><code>{{"op": "copy", "from": &lt;pointer&gt;, "path": &lt;pointer&gt;}}</code> copies an existing native definition to another
existing path. The SDK's <a href="/docs/python-sdk/#templates">projectile templates</a> use it, so you rarely write it by hand.</p>

<h2 id="arrays"><code>insert</code> and <code>remove</code></h2>
<p>Change arrays, including attacks, weapons, abilities and round groups. Values must match native data types; adding an
array entry doesn't create a new native behaviour type.</p>

<h2 id="menu"><code>menu</code></h2>
{code('''{"op": "menu", "page": "MainMenuUI",
 "path": "<node path from ui/prefabs/MainMenuUI.json>", "text": "Hello"}''', "json")}
<p>Changes an existing frontend node's <code>text</code> or <code>visible</code> state when that scene loads. <code>page</code>
is the prefab filename without <code>.json</code>; paths are relative to the node hierarchy in your local
<code>ui/prefabs</code> export. Values the game updates dynamically may overwrite a load-time edit.</p>

<h2 id="text"><code>text</code></h2>
{code('''{"op": "text", "entries": {"Sharper Darts Description": "Darts fly farther and hit harder."}}''', "json")}
<p>Adds or overrides localization text keys that the game's menus and HUD look up (names, and
<code>&lt;Name&gt; Description</code> for upgrade descriptions). Later entries replace earlier ones for the same key. At most
512 entries; a key is up to 128 characters, a value up to 1024, neither with control characters. The SDK writes it with
<code>mod.text({{...}})</code>, and <a href="/docs/upgrades/"><code>tower.upgrade(description=...)</code></a> adds the
description key for you.</p>

<h2 id="round-set"><code>round_set</code></h2>
{code('''{"op": "round_set", "id": "quickstart.rounds", "base": "DefaultRoundSet"}
{"op": "set", "path": "/round_sets/quickstart.rounds/0/0/count", "value": 30}
{"op": "mode", "id": "quickstart.long", "base": "Medium", "patch": {"round_set": "quickstart.rounds"}}''', "json")}
<p>Clones a round set under a new <code>id</code> (letters, digits and <code>._-</code>, at most 96 characters; not
<code>DefaultRoundSet</code>, and not one that already exists). <code>base</code> is <code>DefaultRoundSet</code>, the
plain <code>rounds</code> list, or another round set. The copy is independent: <code>set</code> edits at
<code>/round_sets/&lt;id&gt;/...</code> change only it. A mode picks a set by name with its <code>round_set</code> field,
and a challenge by its round sets. There is no SDK helper yet: append the op by hand with
<code>mod.manifest["content"].append(dict(op="round_set", id=..., base=...))</code>. At most 256 round sets in all.</p>

<h2 id="map"><code>map</code></h2>
{code('''{"op": "map", "id": "my-mod-arena",
 "definition": {"name": "Arena", "difficulty": 0, "model": "mod:my-mod/arena",
   "data": {"path": [[-150, 0], [150, 0]],
            "areas": [{"type": 2, "points": [[-150, -116], [150, -116], [150, 116], [-150, 116]]}],
            "terrain": {"min": [-150, -116], "max": [150, 116]}}}}''', "json")}
<p>Registers a playable map. It joins the map list of the game's map selection (under the difficulty group
<code>difficulty</code>, 0 to 3) while the mod is enabled. Fields of <code>definition</code>:</p>
{table(["Field", "Meaning"], [
    ["<code>id</code> (on the op)", "Must start with your mod's id and a hyphen (<code>my-mod-arena</code>); a map with another prefix is ignored. Duplicate ids are refused"],
    ["<code>name</code>", "Display name, 1 to 80 characters, no control characters"],
    ["<code>difficulty</code>", "0 to 3, the map's group in the selection"],
    ["<code>model</code>", "A <a href='/docs/models/'>custom model</a> asset (<code>mod:my-mod/arena</code>) that draws the map. It must be a baked model with a <code>meta.json</code>, and a <code>preview.png</code> next to it, which is also the terrain picture; without both the map is left out (a note is printed)"],
    ["<code>data</code>", "The map's geometry, in the shape of the game's own map data: <code>path</code> (2 to 2048 points, at most 20,000 units long), <code>areas</code> (1 to 128 placement polygons: <code>type</code> 0 to 5 with 0 track, 1 water, 2 land, 3 unplaceable, <code>points</code> of 3 to 512 vertices, optional <code>holes</code> (up to 32), <code>height</code>, <code>blockers</code> as [x, y, radius]), <code>terrain</code> (<code>min</code> / <code>max</code>, required, inside the 300 by 232 arena: x within -150 to 150, y within -116 to 116), and optionally <code>paths</code> (up to 32 tracks, each with <code>id</code>, <code>active</code>, <code>points</code>, optional <code>points_z</code>, <code>speeds</code>, <code>entry</code> / <code>exit</code> ids, with at least one active)"],
])}
<p>Every coordinate must be finite and within 1000 units, and a map has at most 8192 polygon vertices. The checks run when the
mod loads, and a map that fails is refused with the reason. A bad map that slips through falls back to the normal map data.
In the Python SDK, <code>mod.map(id, name, difficulty, model, data)</code> writes it (the op's ID is <code>&lt;mod id&gt;-&lt;id&gt;</code>; <code>model</code> is the folder name under <code>assets/</code>). The native quick caches
(<code>quick</code>, <code>quick_rot</code>) can't be supplied: give control points. There is no map editor or import of
game map files in the mod API, and the baked model that draws the map is yours to make (see
<a href="/docs/models/">Custom models</a>).</p>
<p>A worked map: <a href="{GH}/tree/main/tools/mod_examples/versus-lanes">versus-lanes</a> ships <strong>Twin Lanes</strong>, two
mirrored tracks (ids 1 and 2, both active, bloons entering at the left) with an unplaceable strip between them.
<code>map/make_map.py</code> (Python standard library only) writes <code>map/twin-lanes.json</code> (the <code>data</code>) and
<code>assets/twin-lanes/</code> (a ground quad's <code>meta.json</code>, <code>verts.bin</code>, <code>idx.bin</code> and a drawn
<code>preview.png</code> that is both its texture and the terrain picture); <code>mod.py</code> adds it with <code>mod.map(...)</code>.
Notes from building it: leave out a full-arena land polygon (the game puts its own base land under every map, and the first area over a
point decides, so a land polygon listed first would win over your unplaceable areas); the tracks' polygons keep towers off the lanes.
Play it by enabling the mod and opening a private co-op room on <em>Twin Lanes</em>.</p>
""")

page("python-sdk", "Content API", "Python SDK",
     "The authoring helpers modsdk.py gives your build script.",
     f"""
<p>The SDK runner supplies <code>Mod</code> to your script; keep your instance named <code>mod</code>. Every helper just
emits content operations, so anything here can also be written as raw JSON.</p>

{versioned(["Helper", "Does"], [
    ["<code>Mod(id, name, version=\"1.0.0\", description=\"\", api_version=1)</code>", "Starts a mod; pass <code>api_version=2</code> for <a href='/docs/api2/'>API 2</a>"],
    ["<code>mod.tower(name, base, **patch)</code>", "Clones a tower; returns a handle"],
    ["<code>mod.existing_tower(id)</code>", "Handle for a native tower (for <code>.shop</code>, <code>.stats</code>, <code>.upgrade</code>)"],
    ["<code>tower.projectile(**fields)</code>", "Edits a weapon's projectile (or takes a template)"],
    ["<code>tower.weapon(rate=…)</code>", "Edits a weapon; <code>rate</code> is seconds between shots"],
    ["<code>tower.stats(**fields)</code>", "Edits the tower definition"],
    ["<code>tower.upgrade(path, tier, …)</code>", "Edits one upgrade and its later states (a hero: <code>xp=</code> too)"],
    ["<code>tower.add_tier(path, tier, name=, cost=, ...)</code>", "Adds a consecutive tier from 6 to 9 to an existing path. Buy it in-game and view it in the same row in Upgrades."],
    ["<code>tower.hero_level(level, …)</code>", "Edits a <a href='/docs/heroes/#levels'>hero's level</a> and every later one"],
    ["<code>tower.xp_scale(scale)</code>", "A hero's xp curve speed"],
    ["<code>tower.edit_ability(name, tier=, path=, copy_from=, …)</code>", "Adds or changes an <a href='/docs/heroes/#abilities'>ability</a>"],
    ["<code>tower.remove_ability(name, tier=, path=)</code>", "Removes an ability"],
    ["<code>tower.ability(tiers=, name=, cooldown=30.0, custom_tag=None, icon=None, upgrade=None, between_rounds=False, ready=False)</code>", "Adds a scripted or native ability entry to each upgrade tier key in <code>tiers</code> (such as <code>['040', '050']</code>)"],
    ["<code>tower.crosspath(paths=, high=, above=, states=)</code>", "Sets the tower's <a href='/docs/heroes/#crosspaths'>crosspath rule</a>"],
    ["<code>tower.shop(before|after|index, category, visible)</code>", "Places the tower in the shop"],
    ["<code>tower.model(name)</code>", "Uses a custom baked model"],
    ["<code>mod.projectile(name, base_tower, **fields)</code>", "Reusable projectile template"],
    ["<code>mod.bloon(name, base, **patch)</code>", "Clones a bloon"],
    ["<code>mod.mode(name, base, **patch)</code>", "Clones a mode"],
    ["<code>mod.all_modes(**patch)</code>", "Patches every mode so far"],
    ["<code>mod.set(path, value)</code>", "Raw JSON Pointer write"],
    ["<code>mod.insert(path, index, value)</code> / <code>mod.remove(path, index)</code>", "Array edits"],
    ["<code>mod.raise_limit(tower, field, to, has=None, when=None)</code>", "Lifts a limit (<code>raise</code>): <code>field</code> becomes at least <code>to</code> in every state of the tower, wherever <code>has</code> is found; <code>when</code> takes a 0 to 1 setting as a switch"],
    ["<code>mod.menu(page, path, text=…, visible=…)</code>", "Menu node edit"],
    ["<code>mod.setting(name, label, default=, min=, max=, step=1, description=None, section=None)</code>", "A <a href='#settings'>number setting</a> of your own on the Mods screen; returns the reference to use where content takes a number"],
    ["<code>mod.upgrade_rules(max_paths=, above_tier=, max_above=, max_total=, power_pro=, towers=)</code>", "<a href='/docs/heroes/#upgrade-rules'>Which upgrade combinations</a> every non-hero tower may buy"],
    ["<code>mod.generate_tiers(towers=, max_total=, path_priority=, …)</code>", "Builds the <a href='/docs/heroes/#generate-tiers'>crosspath states</a> the game lacks"],
    ["<code>mod.map(id, name, difficulty, model, data)</code>", "A playable <a href='/docs/content/#map'>map</a> (ID <code>&lt;mod id&gt;-&lt;id&gt;</code>); <code>model</code> is a baked folder under <code>assets/</code> with a <code>preview.png</code>"],
    ["<code>mod.model(name)</code>", "Reference to a baked model in your assets"],
    ["<code>mod.asset_png(rel)</code>", "Reference (<code>mod:&lt;id&gt;/&lt;rel&gt;</code>) to a PNG under <code>assets/</code>, such as <code>icons/portal.png</code>; an error if it is missing"],
    ["<code>mod.text({key: text, …})</code>", "Adds or overrides text keys (tower names, upgrade titles, <code>&lt;Name&gt; Description</code>): a <a href='/docs/content/#text'><code>text</code> operation</a>"],
    ["@rhai <code>mod.script(name, file=…, tick_interval=…, present=None)</code>", "<code>present=</code> adds a <a href='/docs/presentation-rhai/#rhai'>presentation module</a> (a <code>.rhai</code> file with <code>on_frame(dt)</code>, run on each player's machine every frame; API 2). The script feeds it with <code>publish(blob)</code> and <code>to_present(blob)</code>"],
    ["@wasm <code>mod.wasm_script(name, file=…, tick_interval=60, present=None)</code>", "Adds a compiled <a href='/docs/wasm/'>Rust (WebAssembly) script</a> (API 2). <code>present=</code> is its <a href='/docs/presentation/'>presentation module</a>: a second <code>.wasm</code> build with <code>on_frame</code>, or Rhai source (<code>.rhai</code>, at most 32 KiB) defining <code>on_frame(dt)</code>"],
    ["<code>mod.shader_hook(target, fragment, about=None)</code>", "A <a href='/docs/shaders/'>GLSL fragment hook</a> for <code>sprites</code>, <code>particles</code>, <code>map</code>, <code>post</code> or <code>models</code> (API 2)"],
    ["<code>mod.shader_data(name, width, height=1, filter=None)</code>", "Declares a <a href='/docs/shader-data/#data'>data texture</a> the hooks read and the script's presentation module fills; needs a <code>shader_hook</code> first (API 2)"],
    ["<code>mod.shader_uniform(name)</code>", "Declares a vec4 uniform the hooks read and the presentation module sets; at most 8 (API 2)"],
    ["<code>mod.status(id, on=…, duration=…, …)</code>", "Declares a <a href='/docs/statuses/'>status</a> (API 2)"],
    ["<code>mod.spawn_template(name, from_, **overrides)</code>", "Declares a <a href='/docs/projectiles/'>projectile template</a> (API 2)"],
    ["<code>mod.input(claim_keys=(), claim_mouse=(), mouse_move=False)</code>", "<a href='/docs/input/#claims'>Claims keys and buttons</a>, and asks for mouse moves (API 2)"],
    ["<code>mod.icon_file(rel, source=None)</code>", "Lists an <a href='/docs/visuals/#icons'>icon PNG</a> (API 2)"],
], ('mod.status', 'icon_file', 'wasm_script', 'shader_', 'spawn_template', 'mod.input'))}

<h2 id="defaults">Tiers, attacks and weapons</h2>
<p>Projectile and weapon helpers default to tier <code>000</code>, attack 0 and weapon 0. Pass <code>tier="100"</code>,
<code>attack=</code> or <code>weapon=</code> to edit others. Upgraded tiers keep their inherited values unless you edit them too.</p>
{code('''dart = mod.tower("dart", base="DartMonkey", cost=100)
dart.projectile(damage=3, pierce=4)               # base tier
# after the first top-path upgrade
dart.projectile(tier="100", damage=4)
dart.weapon(rate=0.5)''', "python")}

<h2 id="settings">Settings, upgrade rules and generated tiers</h2>
<p><code>mod.setting</code> adds a number the player picks on the Mods screen and returns a reference to it. Pass that
reference wherever content takes a number: a <code>mod.set</code> value, or a limit of <code>mod.upgrade_rules</code> and
<code>mod.generate_tiers</code>. This is a small three-path crosspathing mod with a player-set cap:</p>
{code('''mod = Mod("open-paths", "Open Paths", description="Upgrade all three paths.")

cap = mod.setting("max_tiers", "Max Tiers", default=15, min=7, max=15,
                  description="The most upgrades one tower can have in all three paths.")

# Every non-hero tower: three paths, all of them past tier 2, up to the cap.
mod.upgrade_rules(max_paths=3, max_above=3, max_total=cap,
                  power_pro={"max_total": 9},                 # Powers Pro towers stop at 3-3-3
                  towers={"BeastHandler": {"max_paths": 2}})  # one tower's own limits
# Build the states the game lacks (5-5-3, ...) by merging the ones it has.
mod.generate_tiers(max_total=cap)''', "python")}
<p>The SDK checks names, ranges and that <code>default</code> sits on a <code>step</code> from <code>min</code>, so a mistake
stops the build with a message. A mod sets <code>upgrade_rules</code> once and has at most 16 settings of its own. The fields
are explained on <a href="/docs/manifest/#settings">Manifest &amp; folders</a> and
<a href="/docs/heroes/#upgrade-rules">Heroes &amp; crosspaths</a>.</p>

<h2 id="templates">Projectile templates</h2>
{code('''bomb = mod.projectile("big-bomb", base_tower="BombShooter", damage=10)
dart.projectile(bomb, pierce=30)''', "python")}
<p>A template copies the complete native projectile, including its behaviour models, then applies your overrides.
Projectiles are compiled native data attached to weapons; they aren't Python objects or callbacks during play.</p>
""")

page("upgrades", "Content API", "Upgrades",
     "Editing individual upgrades, their prices, stats, projectiles and models.",
     f"""
{code('''tower.upgrade(0, 1, cost=150,
    stats={"range": 40},
    weapon={"rate": 0.5},
    projectile={"damage": 5, "pierce": 5, "display": mod.model("bolt")},
    model="robot-upgraded")''', "python")}

<h2 id="extra-tiers">Add a tier to an existing tower</h2>
{code('''mod = Mod("extra-darts", "Extra Darts")
mod.existing_tower("DartMonkey").add_tier(
    0, 6, name="Master Spikes", cost=4000,
    description="Throws tougher spikes.",
    stats={"range": 80}, projectile={"damage": 25},
)''', "python")}
<p>Add tiers in order from 6 to 9. They inherit the previous tier's models and available crosspaths.
The existing Upgrades rows shrink to fit all the cards. These upgrades use the tower's three paths.</p>

<h2 id="rules">How upgrade edits apply</h2>
<ul>
  <li>Paths are 0–2 and tiers 1-5 plus added tiers 6-9. A hero has one path: its levels (1–20 for the game's heroes) are tiers of path 0; see
  <a href="/docs/heroes/#levels">Heroes &amp; crosspaths</a>.</li>
  <li>The edit sets the purchase price and the resulting tier states, including later tiers and crosspaths.</li>
  <li>Values are absolute replacements: write lower tiers first, then higher tiers to override them.</li>
  <li><code>stats</code> edits native tower-tier fields, <code>weapon</code> the primary weapon, and <code>projectile</code> that weapon's projectile.</li>
  <li>Unknown fields fail validation rather than being silently ignored.</li>
  <li>A model swap uses the exported muzzle and release time.</li>
</ul>

<h2 id="replace">Replacing a projectile completely</h2>
{code('''bomb = mod.projectile("grenade", base_tower="BombShooter", damage=10)
tower.upgrade(0, 2, projectile=bomb)''', "python")}
<p>A template copies the whole native projectile configuration, behaviours included, before your overrides.
A plain dict keeps any behaviours you don't mention.</p>
<p>Secondary weapons and other attacks can be edited through explicit <code>set</code>/<code>copy</code> paths or per-tier
<code>tower.weapon</code>/<code>tower.projectile</code> calls.</p>
<p>Which combinations a tower may buy is its <a href="/docs/heroes/#crosspaths">crosspath rule</a>, which a mod can change.</p>
{note("Fourth upgrade paths aren't supported: the engine and upgrade screen store exactly three paths.", "warn")}
""")
page("heroes", "Content API", "Heroes & crosspaths",
     "Hero levels, xp curves and abilities; crosspath rules; and the commands that level and upgrade towers.",
     f"""
<p>Heroes are towers whose upgrades are levels: one path, level 1 to the hero's last (20 for the game's heroes). Everything
below works on a hero you cloned with <code>mod.tower("my-hero", base="Quincy")</code>, or on a native one. A clone joins the hero
list rather than the shop.</p>

<h2 id="levels">Levels and the xp curve</h2>
{code('''quincy = mod.tower("quincy-plus", base="Quincy")
quincy.hero_level(10, xp=4000, name="Veteran", stats={"range": 60})   # level 10 and every later one
quincy.hero_level(1, stats={"range": 50})                             # level 1 = every level
quincy.xp_scale(1.5)                                                  # xp gained x 1.5''', "python")}
<ul>
  <li><code>tower.hero_level(level, …)</code> is <code>tower.upgrade(0, level, …)</code>: the edit applies to that level's state and
  every later one, levels 10–20 included. It takes the same <code>stats</code>, <code>weapon</code> and <code>projectile</code>
  edits as an <a href="/docs/upgrades/">upgrade</a>.</li>
  <li>A level is priced by its xp, not a cash cost: pass <code>xp=</code> (a hero's <code>cost</code> is refused). The price in cash is
  the xp still needed times the hero's <code>cost_per_xp</code> (<code>/tower_tiers/&lt;hero&gt;/hero/cost_per_xp</code>), at least 11.</li>
  <li><code>name</code> renames both the level and its upgrade.</li>
  <li><code>xp_scale</code> is the game's own xp multiplier for that hero. Monkey Knowledge's bonus stacks with it.</li>
</ul>

<h2 id="abilities">Abilities</h2>
{code('''quincy.edit_ability("Rapid Shot", cooldown=30.0)                         # every state that has it
quincy.remove_ability("Storm of Arrows", tier=15)                         # from level 15 on
quincy.edit_ability("Volley", tier=12, cooldown=50.0, custom_tag="volley")  # new, scripted''', "python")}
<ul>
  <li>An ability is found by <code>name</code> in each state from (<code>path</code>, <code>tier</code>) on; <code>tier=0</code> is every
  state. On a hero <code>tier</code> is the level.</li>
  <li>A change touches only the states that already have the ability; nested objects are merged. A new ability (or one made with
  <code>copy_from</code>, a JSON pointer to any ability) goes into every state that lacks it, so it can also be copied from another tower.</li>
  <li>Fields are the game's ability fields; an unknown one fails the build. <code>custom_tag</code> makes the ability scripted:
  using it calls your script's <code>on_ability</code>, with <code>ctx.event.tower</code>, <code>ability</code> (its name), <code>tag</code> and <code>player</code>.</li>
  <li>Towers other than heroes take the same edit, with <code>path</code> and <code>tier</code> naming the upgrade that grants it.</li>
</ul>

<h2 id="read">Reading a hero</h2>
{table(["Field / helper", "Gives"], [
    ["<code>tower.tier.top</code>", "The hero's level (path 0's tier)"],
    ["<code>tower.hero.xp</code>, <code>tower.hero.next_xp</code>", "Xp toward the next level; the xp it costs (0 at the last level)"],
    ["<code>tower.hero.max_level</code>, <code>tower.hero.xp_scale</code>", "The last level (0 for other towers); the curve's multiplier"],
    ["<code>tower.hero.xp_rate</code>", "Writable, 0–100: this hero's xp gains are multiplied by it (default 1)"],
    ["<code>tower.abilities</code>", "How many abilities the tower has now"],
    ["<code>ability(tower, index)</code>", "<code>#{cooldown_left, cooldown, ready, uses}</code>: seconds; <code>uses</code> this round"],
    ["<code>hero_level_xp(tower, level)</code>", "The xp that level needs (nothing for a level the hero lacks)"],
])}
<p>Fields are read with <code>get(tower_ref(id), "tower.hero.xp")</code> (<a href="/docs/entity-api/">API 2</a>); the helpers are plain calls.</p>
{code(HERO_RS, "rust")}

<h2 id="commands">Commands</h2>
{code('''#{op: "hero_xp", tower: id, amount: 500}                 // as if it earned 500 xp
#{op: "upgrade_tower", tower: id, path: 1}               // the acting player buys the middle path's next tier
#{op: "upgrade_tower", tower: id, path: 1, player: 1}    // player 1's cash, player 1's own tower only''', "rhai")}
<ul>
  <li><code>hero_xp</code> adds xp the way the game does (the hero's <code>xp_scale</code>, Monkey Knowledge and <code>xp_rate</code>
  apply) and levels it up with the level-up's own effects: abilities, sounds, new stats. Not a hero, or gone: nothing happens.</li>
  <li><code>upgrade_tower</code> buys the tower's next upgrade on <code>path</code> (0 top, 1 middle, 2 bottom; a hero's next
  level: 0) as a player would: their cash and discounts, and the tower's crosspath rule. With <code>player</code> it is paid from
  that player's cash and only works on their own tower; without it, from the acting player's. If it can't be bought, nothing happens;
  the <code>next_upgrade(tower, path)</code> helper tells you the cost first (nothing if it can't be bought).</li>
  <li><code>before_upgrade</code> isn't asked for an upgrade your script commanded.</li>
  <li><code>on_tower_upgraded</code> comes once for each upgrade a command makes (and each level a hero gains from xp: path 0,
  cost 0, its owner as the player), right after the callback that sent the command and after its other commands applied.
  The command doesn't return the new level; read it from the event, or from <code>tower.tier.top</code> afterwards.</li>
</ul>

<h2 id="crosspaths">Crosspath rules</h2>
{code('''dart = mod.tower("dart-plus", base="DartMonkey")
dart.crosspath(high=2)                               # two paths may go above tier 2: 5-5-0 is allowed
dart.crosspath(high=2, states={"550": "500"})        # the same, but 5-5-0 copies 5-0-0 instead of 5-2-0''', "python")}
<p>The game lets a tower use two of its paths, and only one of them above tier 2 (so 5-2-0 but not 5-3-0). The rule is
<code>paths</code> (1–3 paths used), <code>high</code> (0–3 of them above <code>above</code>) and <code>above</code> (0–5). A
<code>crosspath</code> edit sets the ones you pass and keeps the rest.</p>
<ul>
  <li>A combination also needs a tier state, which the game pre-bakes. Every combination a new rule allows that has no state
  gets one, copied from <code>states</code> (<code>{{"550": "500"}}</code>: new key → the state it copies) or, if left out, from
  its nearest state: its highest path, the next capped at tier 2 (5-5-0 copies 5-2-0).</li>
  <li>A copy has only its source's effects and draws its source's model. A 5-5-0 copied from 5-2-0 lacks the middle path's tier
  3–5 effects; add them with <code>upgrade</code> or <code>edit_ability</code> calls written after the <code>crosspath</code> call
  (they reach states by their digits, so a 5-5-0 includes the middle path's tier 3–5 upgrades).</li>
  <li>Heroes are refused: their levels are one path.</li>
</ul>
<p>A placed tower can carry its own rule through three writable fields, <code>tower.crosspath.paths</code> (1–3),
<code>tower.crosspath.high</code> (0–3) and <code>tower.crosspath.above</code> (0–5). They override the tower's definition for that
tower, and a hero ignores writes. Since a combination still needs a state, outside a <code>crosspath</code> edit's tower they can only
make the rule stricter.</p>
{note("Three paths and five tiers stay the limit: the engine stores exactly [u8; 3] tiers. A hero can't get levels past its last either.", "warn")}

<h2 id="upgrade-rules">Upgrade rules for every tower</h2>
<p><code>crosspath</code> above changes one tower of your own. The <code>upgrade_rules</code> operation changes which upgrade
combinations <em>every</em> non-hero tower may buy while the mod is enabled:</p>
{code('''{"op": "upgrade_rules", "max_paths": 3, "max_above": 3, "max_total": 15,
 "towers": {"BeastHandler": {"max_paths": 2}}}''', "json")}
{table(["Field", "Meaning", "BTD6", "Range"], [
    ["<code>max_paths</code>", "Paths with at least one upgrade", "2", "1–3"],
    ["<code>above_tier</code>", "The tier a path must pass to count as above", "2", "0–5"],
    ["<code>max_above</code>", "Paths past <code>above_tier</code>", "1", "0–3"],
    ["<code>max_total</code>", "Upgrades across all paths", "no limit", "1–15"],
])}
<ul>
  <li><code>power_pro</code> sets the same fields for Powers Pro towers, and <code>towers</code> for named towers. A tower's own
  limits win, then <code>power_pro</code>, then the top-level fields; a field left out keeps the level below it.</li>
  <li>Heroes keep their own levels.</li>
  <li>Only one enabled mod may set upgrade rules; a second is reported as a conflict.</li>
  <li>A rule only allows an upgrade the game has a state for, so a mod that opens more combinations also needs
  <code>generate_tiers</code> (below) or its own tiers.</li>
</ul>

<h2 id="generate-tiers">Generated crosspath states</h2>
<p>The <code>generate_tiers</code> operation builds the upgrade states the game doesn't have, such as 5-5-3, by merging the
states it does have:</p>
{code('''{"op": "generate_tiers", "max_total": 15,
 "path_priority": {"BombShooter": [2, 1, 0], "default": [0, 2, 1]}}''', "json")}
<ul>
  <li>It fills in every missing three-digit state of each tower in <code>towers</code> (default: every non-hero tower with
  three paths), up to <code>max_total</code> upgrades in all (default 15).</li>
  <li>Each new state is merged from the two existing states it sits between, the same way as the Ultimate Crosspathing mod
  for BTD6: the path ranked first in <code>path_priority</code> keeps its own state, and the other's numbers are added on top.</li>
  <li><code>merge</code> tunes how fields combine and <code>fixes</code> changes the new states afterwards; both are optional. The
  <a href="{GH}/blob/main/mods/README.md#upgrade-rules-and-crosspaths">format reference</a> lists every field.</li>
  <li>A generated state reuses an existing state's model; it gets no new art. States the game can't read after merging are
  left out, so the rules simply don't offer them. Upgrade prices and paragons are unchanged.</li>
</ul>
<p><a href="{GH}/tree/main/mods/ultimate-crosspathing">Ultimate Crosspathing</a> in the repository is the full example: every
path can reach tier 5 at once (up to 5-5-5), with a Max Tiers <a href="/docs/manifest/#settings">setting</a>. To install it,
copy that folder into your Mods folder (Mods → Open Mods Folder), press Reload Mods and switch it on.</p>
{note("Neither operation has a Python SDK helper yet: add them to the manifest's content list as JSON.")}

<h2 id="fusion">Tower fusion</h2>
{code('''mod.fusion(recipes=[{"absorb": "MonkeyAce", "path": 3, "tier": 4, "name": "Spectre Rider", "add": {"shots": 2}}])''', "python")}
{code('''#{op: "fuse_towers", base: a, absorb: b}   // a absorbs b: still one tower, with one attack''', "rhai")}
<p>A <code>fusion</code> edit lets a script fuse towers. Each upgrade of the absorbed tower is compared with the tier before
it, and what it changed is worked into the base's own attack. Custom and changed towers fuse too.</p>
<ul>
  <li><code>fusion_preview(base, absorb)</code> says whether two towers can be fused, why not, and what the base would gain.</li>
  <li><code>fusion_of(tower)</code> lists what a tower has absorbed.</li>
  <li><code>recipes</code> are your own results for single upgrades, and <code>shots_per_second</code> is the limit that keeps
  the frame rate up. The <a href="{GH}/blob/main/mods/README.md#tower-fusion-api_version-2">format reference</a> lists every field.</li>
</ul>
""")

page("bloons-rounds-modes", "Content API", "Bloons, rounds & modes",
     "New bloons, round edits and custom modes.",
     f"""
<h2 id="bloons">Bloons</h2>
{code('mod.bloon("durable-red", base="Red", maxHealth=5)', "python")}
<p>Creates a new bloon using an existing visual. Editable: <code>maxHealth</code>, <code>speed</code>, <code>radius</code>,
<code>children</code>, <code>isCamo</code> and supported native behaviours. Child references must exist and can't form cycles.
New bloons appear in the Sandbox bloon list.</p>

<h2 id="rounds">Rounds</h2>
<p>Use <code>mod.set</code> to replace a round group with one that references your bloon, or
<code>mod.insert</code>/<code>mod.remove</code> to change round group arrays. Event scripts can also queue spawns at runtime
(<a href="/docs/scripts/#commands"><code>spawn</code></a>).</p>

<h2 id="modes">Modes</h2>
{code('''mod.mode("training", base="Medium", cash=2000, lives=300)
mod.all_modes(lives=500)
mod.set("/modes/Medium/cash", 1500)''', "python")}
<p>New modes appear in the custom-mode selector below the ordinary modes. These changes work in ordinary local
games, not just Sandbox; official events keep their own rules.</p>
""")

page("shop", "Content API", "Shop layout",
     "Rearranging, categorising and hiding towers in the shop.",
     f"""
{code('''mod.existing_tower("DartMonkey").shop(after="SniperMonkey", category="military")
robot = mod.tower("robot", base="DartMonkey", cost=300)
robot.shop(before="DartMonkey")
mod.existing_tower("BananaFarm").shop(visible=False)''', "python")}
<ul>
  <li>Give exactly <strong>one</strong> of <code>before</code>, <code>after</code> or zero-based <code>index</code>.</li>
  <li>Categories are <code>primary</code>, <code>military</code>, <code>magic</code> and <code>support</code>.</li>
  <li><code>visible=False</code> hides an entry.</li>
  <li>Both native shop layouts change. Existing mode restrictions still apply.</li>
</ul>
""")

page("menus", "Content API", "Menus",
     "Changing text and visibility of existing frontend nodes.",
     f"""
{code('''# the path is from your ui/prefabs/MainMenuUI.json
mod.menu("MainMenuUI", "<node path>", visible=False)''', "python")}
<ul>
  <li><code>page</code> matches an exported prefab filename, such as <code>MainMenuUI</code>.</li>
  <li><code>path</code> matches the node hierarchy in your local <code>ui/prefabs</code> export.</li>
  <li>Set <code>text</code> or <code>visible</code>; use them separately.</li>
  <li>The edit applies when that scene loads. Values the game updates dynamically may overwrite it.</li>
</ul>
<p>For interactive in-match panels, use <a href="/docs/ui/">custom UI</a> from an event script instead.
Arbitrary new frontend screens aren't implemented yet.</p>
""")

# ---------------------------------------------------------------- Assets

page("models", "Assets", "Custom models",
     "Original meshes and animations for towers and projectiles.",
     f"""
<h2 id="template">Start from the template</h2>
{code('''python tools/mod_model.py template mods/throwbot
python tools/modsdk.py build mods/throwbot/mod.py''', "shell")}
<p>Enable Throwbot and start a new game: a blue animated robot with a gold custom projectile and a release socket.
Everything in it is original art; no game art is included.</p>

<h2 id="use">Use a model</h2>
{code('''mod = Mod("my-mod", "My mod")
tower = mod.tower("robot", base="DartMonkey")
tower.model("robot")
tower.projectile(display=mod.model("bolt"), damage=3, pierce=4)''', "python")}
<p>Put baked models in <code>mods/my-mod/assets/robot/</code> and <code>assets/bolt/</code>; the folder name must match the mod ID.
<code>tower.model</code> reads the baked socket and applies the primary muzzle and release lead to every inherited upgrade tier.
Secondary weapons keep their original sockets.</p>

<h2 id="obj">Import an OBJ mesh</h2>
{code("""python tools/mod_model.py import robot.obj --texture atlas.png \\
    --out mods/my-mod/assets/robot --muzzle 4 8 6 --release 0.15""", "shell")}
<ul>
  <li>Y up, +Z forward, feet at the origin, in game units (the starter is about 14 units tall).</li>
  <li><code>--muzzle X HEIGHT FORWARD</code> is the hand/barrel release point; <code>--release</code> is seconds into Attack.</li>
  <li>Add <code>--attack frame01.obj frame02.obj …</code> (identical topology and face order) to bake a throw, and <code>--fps</code> for the sample rate.</li>
  <li>Without attack frames, the model aims and fires but has no throwing motion.</li>
</ul>

<h2 id="blender">Bake a rigged Blender animation</h2>
{code("""blender --background robot.blend --python tools/blender_mod_model.py -- \\
    --out mods/my-mod/assets/robot --idle 1 60 --attack 61 90 \\
    --release 70 --texture atlas.png""", "shell")}
<ul>
  <li>Blender is Z up, −Y forward.</li>
  <li>Add an Empty named <code>Muzzle</code>, parented to the throwing hand or barrel.</li>
  <li>Put the meshes to export in a collection named <code>RustTD6</code>.</li>
  <li>Rigs and modifiers are baked into vertex poses. Use one PNG atlas; Blender material shaders aren't imported. Keep topology stable.</li>
</ul>

{note("At most 60,000 split vertices, 600 frames per clip and 128 MiB of uncompressed poses per model. Lower-poly models and fewer samples load faster.", "warn")}
<p>Blender and Python never run during gameplay; meshes and poses go through the native renderer. Models don't add
simulation behaviour: the cloned tower and weapon supply targeting and projectile rules. Custom models travel with
co-op rooms: players who choose Download get the host's <code>assets/</code> files, checked against their hashes. To
share a mod's art, name its folder after its ID.</p>
""")

# ---------------------------------------------------------------- Scripting

page("scripts", "Scripting", "Event scripts",
     "Real running code: Rhai callbacks that react to the match and return commands.",
     f"""
[[rhai]]
<p>Rhai is a small embedded language with functions, loops, conditions, arrays and maps. Embed a script from your
build script, and it compiles once when a match loads. Scripts can also be <a href="/docs/wasm/">written in Rust</a>.</p>
{code('mod.script("mechanics", file="mechanics.rhai", tick_interval=60)', "python")}
<p>Screen text, a camera, looks and shader data are written by a per-machine <a href="/docs/presentation/">presentation
module</a>, which can be a Rhai file too: <code>mod.script("name", file="mechanics.rhai", present="present.rhai")</code> (API 2).
Your script sends it numbers with <code>publish(blob)</code> (the latest one wins) and <code>to_present(blob)</code> (messages, after the step),
and it sends yours back as <code>on_message</code> events. A Wasm script can have one too.</p>
[[/]]
[[wasm]]
<p>A script can be a compiled WebAssembly module, written in Rust and added from your build script with
<code>mod.wasm_script</code>. It has the same hooks, commands and limits as a Rhai script; see
<a href="/docs/wasm/">WebAssembly mods</a> for the tools.</p>
{code('''mod.wasm_script(
    "mechanics",
    file="target/wasm32-unknown-unknown/release/mechanics.wasm",
    tick_interval=60)''', "python")}
[[/]]

<h2 id="first">Your first script</h2>
{code('''fn on_new_game(ctx) { this.reward = 100; [] }
fn on_round_end(ctx) {
    if ctx.sandbox { return []; }
    this.reward += 10;
    [#{op: "cash", amount: this.reward}]
}''', "rhai")}
{code(SCRIPT_FIRST_RS, "rust")}
[[rhai]]
<p>Define only the callbacks you need. Each receives <code>ctx</code> and returns an array of commands.
<code>this</code> is a per-script, per-match map for your state (not a save file). Top-level statements don't run;
put helpers in functions, and call ones that use state as <code>this.helper(ctx)</code> so <code>this</code> stays bound.</p>
[[/]]
[[wasm]]
<p>Define only the hooks you need, each an exported <code>extern "C" fn()</code> with the same name as the Rhai callback and
no <code>ctx</code> argument. State lives in <code>static</code> atomics, not <code>this</code>, and helpers are ordinary
Rust functions. A hook reads the match with <code>ctx::cash()</code>, <code>ctx::round()</code> and the like, or any
field by number with <code>num</code> and <code>event_text</code>, and sends commands with
<code>cmd::…().send()</code> (see <a href="/docs/wasm/#read">Reading and answering</a>).</p>
[[/]]

<h2 id="hooks">Hooks</h2>
{versioned(["Callback", "Runs"], [
    ["<code>on_new_game</code>", "When the match starts"],
    ["<code>on_round_start</code> / <code>on_round_end</code>", "At each round boundary"],
    ["<code>on_tower_placed</code>", "After a placement; <code>ctx.event</code> is the tower snapshot"],
    ["<code>on_tower_sold</code>", "After a sale; <code>ctx.event</code> is the pre-removal snapshot"],
    ["<code>on_towers_changed</code>", "When the tower list changes"],
    ["<code>on_pop</code>", "Once per simulation step, aggregating that step's pops"],
    ["<code>on_tick</code>", "Every <code>tick_interval</code> simulation steps (60 per simulated second)"],
    ["<code>on_query</code>", "When an <a href='/docs/entities/'>inspect</a> request is answered"],
    ["<code>on_hit</code>, <code>before_leak</code>", "On <a href='/docs/events/'>each hit, and before a leak</a>"],
    ["<code>on_bloon_spawn</code>, <code>on_bloon_layer</code>, <code>on_bloon_gone</code>", "<a href='/docs/events/'>Bloon lifecycle</a>"],
    ["<code>on_projectile_spawn</code>, <code>on_projectile_end</code>", "<a href='/docs/events/'>Projectile lifecycle</a>"],
    ["<code>on_timer</code>", "When a <a href='/docs/entity-api/#data'>timer</a> is due"],
    ["<code>on_status_tick</code>, <code>on_status_end</code>", "<a href='/docs/statuses/#events'>Statuses</a>"],
    ["<code>on_key</code>, <code>on_mouse</code>", "A player's <a href='/docs/input/'>key and mouse events</a>, at the next step"],
    ["<code>on_tower_upgraded</code>, <code>on_set_point</code>, <code>on_ability</code>", "After an upgrade (also each hero level from xp, and your <code>upgrade_tower</code>s), a target-point change, and an <a href='/docs/heroes/#abilities'>ability</a> use"],
    ["<code>on_map_pick</code>", "A player answered a <a href='#more-commands'><code>pick_map</code></a>: <code>ctx.event</code> is <code>tag</code>, <code>x</code>, <code>y</code>, <code>player</code>"],
    ["<code>on_match_start</code>", "Once, before the first step (<a href='/docs/versus/#players'>Players &amp; versus</a>)"],
    ["<code>on_player_left</code>", "After a co-op player has left (<a href='/docs/versus/#players'>Players &amp; versus</a>)"],
    ["<code>on_message</code>", "A message sent by a player's <a href='/docs/presentation/'>presentation module</a> (<code>frame::send</code>), in order, at the same step for every player; untrusted bytes, so check them"],
    ["<code>before_fire</code>, <code>before_place</code>, <code>before_upgrade</code>, <code>before_sell</code>, <code>before_ability</code>, <code>before_round_start</code>, <code>before_player_left</code>", "<a href='/docs/entities/'>Interceptors</a> that can cancel or change what is about to happen (the last three: <a href='/docs/versus/'>Players &amp; versus</a>)"],
], ('on_hit', 'before_leak', 'on_bloon', 'on_projectile', 'on_timer', 'on_status', 'on_key', 'on_match_start', 'on_player_left', 'on_message', 'before_ability'))}

<p>Hooks from <code>on_timer</code> down need API 2: an API 1 script keeps a function of that name uncalled. No callbacks run while paused, except explicit UI actions.</p>

<h2 id="ctx">The <code>ctx</code> snapshot</h2>
<p data-doc-lang="wasm">In Rust these are <code>ctx::cash()</code>, <code>ctx::lives()</code>, <code>ctx::round()</code>,
<code>ctx::tick()</code>, <code>ctx::popped()</code>, <code>ctx::tower_count()</code>, <code>ctx::bloon_count()</code> and
<code>ctx::sandbox()</code>, all returning numbers (a boolean is 0 or 1).
<code>event</code> fields are read by number, such as <code>event::x()</code> or <code>num(fields::id::EVENT_COST)</code>.</p>
{table(["Field", "Meaning"], [
    ["<code>cash</code>", "Current cash"],
    ["<code>lives</code>", "Current lives"],
    ["<code>round</code>", "Completed rounds"],
    ["<code>tick</code>", "Simulation step"],
    ["<code>popped</code>", "Pops (in <code>on_pop</code>, this step's)"],
    ["<code>tower_count</code>, <code>bloon_count</code>", "Live counts"],
    ["<code>sandbox</code>", "Whether this is a Sandbox match"],
    ["<code>event</code>", "Hook-specific data, when present"],
])}

<h2 id="commands">Commands</h2>
<p>All of these work from API 1.<span data-doc-api="2"> API 2 also has <a href="/docs/entity-api/">direct calls</a>.</span></p>
<p data-doc-lang="wasm">In Rust each command has a typed builder in <code>cmd</code>, queued with <code>send</code>; it goes by number, not
by name (<a href="/docs/fields/#commands">the ids</a>). Numbers go
as their bytes (a whole number also fills an integer field); <code>map</code> / <code>list</code> open nested values and
<code>end</code> closes them. The same commands:</p>
{code(COMMANDS_RS, "rust")}
{code('''#{op: "cash", amount: 100}                       // add (negative subtracts)
// set; doesn't revive an ended game
#{op: "lives", value: 200}
#{op: "spawn", name: "Blue", count: 30, spacing: 0.2}
#{op: "clear_bloons"}
#{op: "reset_cooldowns"}
#{op: "popup", title: "Hello", body: "Your message"}
#{op: "ui", widget: #{id: "panel", tree: node,
                     actions: #{"Button": "on_click"}, modal: true}}
#{op: "remove_ui", id: "panel"}
#{op: "inspect", query: #{kind: "towers", offset: 0, limit: 8, tag: "list"}}
#{op: "entity_patch", patch: #{kind: "bloons", id: b.id, layer: b.layer,
                              fields: #{hp: 50}}}
#{op: "damage_bloon", id: b.id, layer: b.layer, amount: 5}
#{op: "listen", event: "before_fire", enabled: true}
#{op: "hero_xp", tower: id, amount: 500}
#{op: "upgrade_tower", tower: id, path: 1, player: 1}''', "rhai")}
<p><code>hero_xp</code> and <code>upgrade_tower</code> are described under <a href="/docs/heroes/#commands">Heroes &amp; crosspaths</a>.</p>

<h2 id="more-commands">More commands</h2>
<p>The rest of the command list:</p>
{table(["Command", "Fields", "Does"], [
    ["<code>transform_bloon</code> (Rust <code>cmd::transform_bloon(id, bloon).layer(l)</code>)", "<code>id</code>, optional <code>layer</code>, <code>bloon</code>: a bloon type name", "Turns that bloon into the named type, keeping its share of health (scaled by the two types' maximum, rounded, at least 1). A missing bloon, or a layer that doesn't match, is ignored; an unknown type name makes the batch invalid"],
    ["<code>pick_map</code> (<code>cmd::pick_map(tag).prompt(p).player(n)</code>)", "<code>tag</code> (1 to 128 characters of letters, digits and <code>._-:</code>), optional <code>prompt</code> (up to 160 characters), optional <code>player</code>", "Asks a player to click a spot on the map. The answer comes to <code>on_map_pick</code> with <code>ctx.event</code> of <code>tag</code>, <code>x</code>, <code>y</code>, <code>player</code>. Without <code>player</code> it is asked of everyone and the first answer counts; Escape dismisses it on that computer. See <a href='/docs/versus/#own'>Players &amp; versus</a>"],
    ["<code>cancel_pick</code> (<code>cmd::cancel_pick()</code>)", "optional <code>player</code>", "Cancels the pending pick (with <code>player</code>, only that player's)"],
    ["<code>prop</code>, <code>remove_prop</code>, <code>spawn_effect</code>", "", "3D props and particle effects: <a href='/docs/visuals/#effects'>Visuals</a>; this machine only, from the presentation module: <a href='/docs/presentation-effects/#effects'>Presentation</a>"],
    ["<code>place_tower</code>, <code>end_match</code>, <code>cash</code> with <code>player</code>", "", "<a href='/docs/versus/'>Players &amp; versus</a>"],
    ["<code>camera</code>, <code>camera_reset</code>, <code>pointer_lock</code>", "", "<a href='/docs/camera/'>Camera</a>"],
    ["<code>swarm</code>, <code>spawn_at</code>, <code>summon</code>, <code>move_tower</code>, <code>use_abilities</code>, <code>start_round</code>, <code>freeze</code>", "",
     "Towers that walk and bloons that come after them: <a href='#roaming'>Roaming matches</a>"],
])}
{code('''#{op: "transform_bloon", id: b.id, layer: b.layer, bloon: "Red"}
#{op: "pick_map", tag: "place_portal", prompt: "Click on a track"}
// the answer, later:
fn on_map_pick(ctx) { [#{op: "popup", title: "Picked", body: ctx.event.tag}] }''', "rhai")}
<p>Commands in one callback are validated together before any apply. An invalid batch or an over-budget script disables
that script for the match.</p>
<p>To see what a script is doing, say it: <code>print("cash " + ctx.cash)</code> in Rhai or <code>log(...)</code> in Rust
writes a line for you and changes nothing in the match. <a href="/docs/wasm/#debugging">Debugging</a> says where the
lines show.</p>

<h2 id="roaming">Roaming matches</h2>
{code('''#{op: "swarm", towers: [leader, friend], touch: 1.0, spacing: 0.9, wrap: 238.0}
#{op: "spawn_at", name: "Blue", pos: [150.0, 40.0]}
#{op: "move_tower", tower: leader, pos: [x, y]}''', "rhai")}
<p>With a <code>swarm</code> on, bloons leave the track and walk to the nearest of your towers, and one that touches a tower leaks
there. The screen goes along with the first tower, so a match can take place on ground much bigger than one screen.</p>
<ul>
  <li><code>move_tower</code> a little every step makes a tower walk; a look with <code>lift</code> and <code>squash</code>
  (Rust <code>Look::new().hop(lift, squash)</code>) makes it hop.</li>
  <li><code>spawn_at</code> sends a bloon from anywhere and <code>summon</code> adds a tower for nothing.</li>
  <li><code>freeze</code> stops the match while the player chooses something; <code>use_abilities</code> and
  <code>start_round</code> press those buttons.</li>
  <li><code>stick_keys</code> in the manifest's <code>input</code> gives a controller's left stick to four of your keys.</li>
  <li>The track still has to wind over the whole screen, for towers to find bloons by. The
  <a href="{GH}/blob/main/mods/README.md#roaming-matches-api_version-2">format reference</a> has every field and limit.</li>
</ul>

<h2 id="math">Math</h2>
<p>Rhai's trig, log and power functions are replaced by ones that give the same bits on every player, so co-op
stays in step. Angles are in radians; <code>PI()</code>, <code>sqrt</code>, <code>abs</code>, <code>floor</code> and the rest are Rhai's own.</p>
{table(["Function", "Result"], [
    ["<code>sin(x)</code>, <code>cos(x)</code>, <code>tan(x)</code>", "Sine, cosine, tangent"],
    ["<code>asin(x)</code>, <code>acos(x)</code>, <code>atan(x)</code>", "Their inverses"],
    ["<code>atan(y, x)</code>", "The angle of the point (x, y), as atan2"],
    ["<code>sinh(x)</code>, <code>cosh(x)</code>, <code>tanh(x)</code>, <code>asinh(x)</code>, <code>acosh(x)</code>, <code>atanh(x)</code>", "Hyperbolic functions and their inverses"],
    ["<code>exp(x)</code>, <code>ln(x)</code>, <code>log(x)</code>", "e to the x, natural log, base-10 log"],
    ["<code>log(x, base)</code>", "Log in any base"],
    ["<code>hypot(x, y)</code>", "The length of (x, y), without overflow"],
    ["<code>x ** y</code>, <code>x **= y</code>", "x to the power y"],
])}
<p>Wasm modules get <code>rtd6_mod::sqrt</code> (see <a href="/docs/wasm/#limits">WebAssembly mods</a>).</p>

<h2 id="limits">Limits</h2>
{table(["Limit", "Value"], [
    ["@rhai Operations per callback", "30,000"],
    ["@rhai Operations per simulation tick (each script)", "100,000"],
    ["@rhai Call depth", "16"],
    ["Commands per callback", "512"],
    ["Persistent <code>this</code> state", "64 KiB"],
    ["Script source", "32 KiB (inside the manifest)"],
    ["Callback output", "256 KiB"],
    ["@wasm Wasm module, memory, fuel", "See <a href='/docs/wasm/#limits'>WebAssembly mods</a>"],
])}
{note("Scripts have no filesystem, network, process or clock APIs. In co-op they run inside the shared simulation on every player, and a widget button runs its event for everyone on behalf of the player who pressed it.", "warn")}
""")

page("ui", "Scripting", "Custom UI",
     "Native panels, buttons and popups created and owned by your script.",
     f"""
{code('''fn on_new_game(ctx) {
    // this.panel() is your own helper that returns a node tree.
    [#{op: "ui", widget: #{
        id: "panel",
        tree: this.panel(),
        actions: #{"Body/Button": "on_click"},
        modal: true
    }}]
}
fn on_click(ctx) {
    [#{op: "cash", amount: 500}, #{op: "remove_ui", id: "panel"}]
}''', "rhai")}
{code(UI_RS, "rust")}

<h2 id="tree">The tree format</h2>
<p>Widgets use the same <code>name</code> / <code>active</code> / <code>rect</code> / <code>comps</code> / <code>children</code>
shape as the game's exported UI. Text, images, buttons, masks, anchoring and layout groups render through the native
UI renderer.</p>
<ul>
  <li>Rect coordinates are in a 3840 × 2160 reference canvas with Y up; anchors adapt to the viewport.</li>
  <li>Bind paths <strong>relative to the widget root</strong> to your own <span data-doc-lang="rhai">one-argument functions</span><span data-doc-lang="wasm">exported <code>extern "C" fn()</code> hooks</span>. An empty path binds the root itself.</li>
  <li data-doc-lang="rhai">Your action callback receives <code>ctx</code>, can change <code>this</code>, update its UI and return game commands.</li>
  <li data-doc-lang="wasm">Your action hook can change its statics, update its UI and send game commands with <code>command</code>.</li>
  <li>Send the same widget <code>id</code> again to replace it; <code>remove_ui</code> removes it.</li>
  <li>The topmost modal widget owns input. Native OK popups block the UI and map underneath.</li>
  <li>Trees rebuild only when they change.</li>
</ul>

<h2 id="widget-fields">Widget fields</h2>
<p>Every field of the <code>widget</code> map (Rust: the <code>ui</code> builder). Any other field makes the batch invalid.</p>
{table(["Field", "Default", "Does"], [
    ["<code>id</code>", "(required)", "1 to 64 characters. The same id again replaces the widget; <code>remove_ui</code> removes it"],
    ["<code>tree</code>", "(required)", "The node tree above: at most 128 nodes, 12 deep, each with a <code>name</code> (1 to 96 characters, no <code>/</code>)"],
    ["<code>actions</code>", "none", "Node path (relative to the root) to the hook its button calls; at most 32"],
    ["<code>modal</code>", "<code>false</code>", "While it shows, it takes all input (for its player only, with <code>player</code>)"],
    ["<code>player</code>", "everyone", "API 2, co-op: shown only to this slot (0 to 3), and only that player's presses count. See <a href='/docs/versus/'>Players &amp; versus</a>"],
    ["<code>tower_types</code>", "any", "Shown only while one of these tower types (ids such as <code>\"DartMonkey\"</code>) is selected. Its buttons' hooks get <code>ctx.event.tower</code> (the selected tower's id) and <code>ctx.event.player</code>; in co-op only the tower's owner can press them"],
    ["<code>hide_lives</code>", "<code>false</code>", "Hides the game's own lives readout while the widget shows, so the widget can draw its own"],
    ["<code>hide_round</code>", "<code>false</code>", "Hides the game's own round readout while the widget shows"],
    ["<code>bloon_tray</code>", "<code>false</code>", "Co-op with separate wallets (not Sandbox): drawn inside the shop tray the bloon button opens, instead of on the map view. It can't also be <code>modal</code> or have <code>tower_types</code>"],
])}

{table(["Limit", "Value"], [
    ["Active widgets", "64"],
    ["Nodes per widget", "128"],
    ["Tree depth", "12 levels"],
    ["Action bindings", "32"],
])}
{note("Runtime UI targets in-match overlays. To change existing frontend pages, use <a href='/docs/menus/'>menu edits</a>; arbitrary new frontend screens are still pending.")}
""")

page("entities", "Scripting", "Entities & hooks",
     "Inspect live towers, bloons and projectiles, edit them by ID, and intercept native behaviour.",
     f"""
<p>These work with <code>api_version</code> 1 and 2. When nothing listens, the native path is
unchanged: no entity snapshots or script calls are made.</p>
<p data-doc-api="2"><a href="/docs/entity-api/">API 2</a> adds a more direct way: read and change one entity by reference, keep your
own data on it, and get query results at once.</p>

<h2 id="inspect">Inspect live entities</h2>
{code('''fn on_new_game(ctx) {
    [#{op: "inspect",
       query: #{kind: "towers", offset: 0, limit: 8, tag: "my-list"}}]
}
fn on_query(ctx) {
    for tower in ctx.event.items {
        // tower.id is a stable entity ID, not an array index.
    }
    []
}''', "rhai")}
{code(INSPECT_RS, "rust")}
<ul>
  <li>Kinds: <code>towers</code>, <code>bloons</code>, <code>projectiles</code>.</li>
  <li>Responses arrive through the requesting script's <code>on_query</code> at a simulation boundary, with <code>kind</code>, <code>tag</code>, <code>offset</code>, <code>total</code> and <code>items</code>.</li>
  <li>Pages hold 1–128 items. At most eight queries are serviced per step, with up to 64 pending.</li>
  <li>Paging uses current storage order, so entities can appear, disappear or reorder between pages. Deduplicate by ID.</li>
</ul>

<h2 id="snapshots">Snapshot fields</h2>
{table(["Kind", "Fields"], [
    ["Tower", "<code>id</code>, <code>tower</code> (definition ID), <code>position</code>, <code>tiers</code>, <code>pops</code>, <code>damage</code>, <code>target</code>, <code>point</code>"],
    ["Bloon", "<code>id</code>, <code>layer</code>, <code>bloon</code> (definition ID), <code>hp</code>, <code>position</code>, <code>distance</code>, <code>path</code>"],
    ["Projectile", "<code>id</code>, <code>owner</code> (tower ID or 0), <code>position</code>, <code>velocity</code>, <code>damage</code>, <code>pierce</code>, <code>remaining</code>"],
])}
<p>Positions are native world coordinates. Projectile velocity is world units per step; <code>remaining</code> is seconds.
Position and remaining can be null for native infinities.</p>

<h2 id="helpers">Read helpers</h2>
<p>Calls that answer at once inside a callback, with no round trip. They never change the match.
A missing entity, a bad argument or a path the map lacks gives <code>()</code> in Rhai and <code>None</code> in Rust.</p>
{table(["Rhai", "Rust (<code>helpers</code>)", "Returns"], cols=("rhai", "wasm", None), rows=[
    ["<code>track_count()</code>", "<code>track::count()</code> or <code>helpers::track_count()</code>", "How many tracks the map has"],
    ["<code>track_info(path)</code>", "<code>helpers::track_info(path: u32)</code>", "<code>#{path, length, spawn_dist, leak_dist}</code>: the track's length, and where bloons come on and leave"],
    ["<code>point_at(path, distance)</code>", "<code>helpers::point_at(path: u32, distance: f64) -&gt; Option&lt;PointAt&gt;</code>", "<code>#{x, y, heading}</code>: the point <code>distance</code> along that track (clamped to its length) and its heading"],
    ["<code>closest_point(x, y)</code>", "<code>track::closest(x, y)</code> or <code>helpers::closest_point(x, y)</code>", "<code>#{path, distance, x, y, heading, dist_to_track}</code>: the nearest track point"],
    ["<code>query_bloons_near(x, y, radius, limit)</code>", "(<code>Query</code>, below)", "Up to <code>limit</code> (at most 256) bloon snapshots within <code>radius</code>"],
    ["<code>query_bloons(offset, limit)</code>, <code>query_towers(offset, limit)</code>", "(<code>Query</code>)", "A page of snapshots at once, at most 256 (the order of the match's list, as in <code>inspect</code>)"],
    ["<code>query_tower(id)</code>", "(<code>Query</code>)", "One tower's snapshot, or <code>()</code> if it is gone"],
    ["<code>has_mod_tag(bloon_id, tag)</code>", "(no Rust helper; <code>bloon_has_tag</code> tests the game's own tags, not these)", "Whether the bloon (by its <code>id</code>, any layer) carries a timed tag your mod added with <code>tag_add</code> that has not run out"],
    ["<code>ability(tower, index)</code>", "<code>helpers::ability(tower: f64, index: u32) -&gt; Option&lt;Ability&gt;</code>", "<code>#{cooldown_left, cooldown, ready, uses}</code>: seconds left, the full cooldown, whether it can be used now, and its uses this round"],
    ["<code>hero_level_xp(tower, level)</code>", "<code>helpers::hero_level_xp(tower: f64, level: u8) -&gt; Option&lt;f64&gt;</code>", "The xp that hero needs for that level; nothing for a level it lacks"],
    ["<code>next_upgrade(tower, path)</code>", "<code>helpers::next_upgrade(tower: f64, path: u32) -&gt; Option&lt;f64&gt;</code>", "What the tower's next upgrade on <code>path</code> (0 to 2) costs now; nothing if it has none or the crosspath rule forbids it"],
    ["<code>players()</code>, <code>player_count()</code>, <code>cash_of(slot)</code>", "<code>players::mask()</code>, <code>count()</code>, <code>cash_of(slot)</code>", "<a href='/docs/versus/#players'>Players &amp; versus</a>"],
])}

<h2 id="patch">Edit by ID</h2>
{code('''#{op: "entity_patch", patch: #{kind: "bloons", id: b.id, layer: b.layer,
                              fields: #{hp: 50}}}
#{op: "entity_patch", patch: #{kind: "projectiles", id: p.id,
    fields: #{damage: 10, pierce: 20, remaining: 2.0, velocity: [1.0, 0.0]}}}
#{op: "entity_patch", patch: #{kind: "towers", id: t.id,
                              fields: #{target: "Strong"}}}
#{op: "damage_bloon", id: b.id, layer: b.layer, amount: 5}''', "rhai")}
{code(PATCH_RS, "rust")}
<ul>
  <li>HP edits set positive current HP directly. Use <code>damage_bloon</code> for real damage: child spawning, cash, pops and damage hooks. It runs at the next simulation boundary and doesn't credit a tower.</li>
  <li><code>layer</code> is optional but recommended: a first child can reuse its parent's object ID with a new layer ID.</li>
  <li>Tower targets: First, Last, Close, Strong or Point, when that tower allows them. <code>point: [x, y]</code> moves a point target.</li>
  <li>Missing entities and mismatched layers are ignored. IDs are per match.</li>
  <li>Projectile movement controllers can overwrite velocity changes.</li>
</ul>

<h2 id="intercept">Change or cancel native behaviour</h2>
<p data-doc-lang="rhai">Interceptors return a <strong>map</strong> (event callbacks return arrays):</p>
<p data-doc-lang="wasm">An interceptor sets its decision with <code>decide::cancel()</code>, <code>decide::damage(v)</code>,
<code>decide::count(n)</code> and the like (event hooks send commands instead):</p>
{code('''fn before_damage(ctx) {
    if ctx.event.bloon.bloon == "Red" { return #{cancel: true}; }
    #{damage: ctx.event.damage * 2}
}
fn before_fire(ctx) { #{damage: ctx.event.damage * 2, count: 3} }
fn before_place(ctx) { #{cancel: ctx.event.tower == "BananaFarm"} }
fn before_sell(ctx) { #{cancel: ctx.event.tower == "DartMonkey"} }
fn before_upgrade(ctx) { #{cancel: ctx.event.paragon} }''', "rhai")}
{code(INTERCEPT_RS, "rust")}
{table(["Interceptor", "Event", "Can return"], [
    ["<code>before_damage</code>", "<code>bloon</code> snapshot, <code>damage</code>", "<code>damage</code> (rounded to native integer), <code>cancel</code>"],
    ["<code>before_fire</code>", "<code>owner</code>, <code>position</code>, <code>direction</code> (radians), <code>count</code>, <code>damage</code>, <code>speed</code>, <code>pierce</code>, <code>tiers</code>", "any of those, or <code>cancel</code>"],
    ["<code>before_place</code>", "<code>tower</code>, <code>position</code>, <code>cost</code>", "<code>cancel</code>"],
    ["<code>before_sell</code>", "tower snapshot", "<code>cancel</code>"],
    ["<code>before_upgrade</code>", "<code>tower</code>, <code>paragon</code>, <code>path</code>/<code>cost</code> or <code>extra</code>", "<code>cancel</code>"],
])}
<ul>
  <li><span data-doc-lang="rhai">An empty map <code>#{{}}</code> keeps native behaviour. <code>cancel: true</code></span><span data-doc-lang="wasm">Making no decision keeps native behaviour. <code>decide::cancel()</code></span> stops later scripts for that action.</li>
  <li>Scripts compose in stable order; later scripts see earlier overrides.</li>
  <li>Interceptors can read <code>ctx</code> and update <code>this</code>, but can't return game commands.</li>
  <li><code>before_damage</code> runs once per top-level health hit, not for child overflow. Cancelling prevents health loss only, not other hit effects or pierce use. Whole-bloon destruction that bypasses health damage doesn't enter it.</li>
  <li><code>before_fire</code> also sees emitted sub-projectiles. Cancelling doesn't refund the cooldown.</li>
  <li>Forced dependent cleanup when a parent tower is sold bypasses child sell vetoes.</li>
</ul>

<h2 id="listen">Turn hooks on and off</h2>
{code('''fn on_toggle(ctx) {
    this.enabled = !this.enabled;
    [#{op: "listen", event: "before_fire", enabled: this.enabled}]
}
// Apply the last shield charge, then stop receiving damage callbacks:
fn before_damage(ctx) { #{cancel: true, unsubscribe: true} }''', "rhai")}
{code(LISTEN_RS, "rust")}
<p>All declared callbacks start subscribed. <code>listen</code> pauses or resumes one of your own callbacks after the
current one, keeping state and widgets. An interceptor can return <code>unsubscribe: true</code> to mute only itself
after its decision. When nobody listens, the native hook skips script execution and snapshots entirely.</p>
""")

page("entity-api", "Scripting", "References, data & timers",
     "References to bloons, towers and projectiles, your own data and timers on them, and queries.",
     f"""
<p>A <strong>reference</strong> is a number naming one bloon, tower or projectile; <code>0</code> means none. Events
hand you one as <code>ctx.event.ref</code>, queries return them, and <code>bloon_ref(id)</code>,
<code>tower_ref(id)</code> and <code>projectile_ref(id)</code> make them from IDs (<code>ref_id(r)</code> and
<code>ref_kind(r)</code> go back). A bloon is gone once its health is 0.</p>

<h2 id="calls">Calls</h2>
{table(["Rhai", "Rust (<code>entity::</code>)", "Takes effect"], cols=("rhai", "wasm"), rows=[
    ["<code>get(r, \"bloon.hp\")</code>: a number, or <code>()</code>", "<code>get(r, field)</code>: <code>Option&lt;f64&gt;</code>", "Reads now"],
    ["<code>set(r, \"bloon.hp\", 5)</code>, or with a <code>layer</code>", "<code>set(r, field, v)</code>, <code>set_on_layer</code>", "Queued"],
    ["<code>damage(r, amount, \"tag\", credit)</code>, or with a <code>layer</code>", "<code>damage</code>, <code>damage_on_layer</code>", "Queued"],
    ["<code>data(r)</code>: a blob, or <code>()</code>", "<code>data(r, &amp;mut buf)</code>: <code>Option&lt;usize&gt;</code>", "Now"],
    ["<code>set_data(r, blob)</code>", "<code>set_data(r, &amp;bytes)</code>", "Now"],
    ["<code>timer(r, \"name\", ticks)</code>", "<code>timer(r, name, ticks)</code>", "Now"],
    ["<code>query(#{…})</code>: array of references, or <code>()</code>", "<code>Query::bloons()….run(&amp;mut out)</code>", "Now"],
])}
<p>The writing calls return <code>0</code> (done or queued), <code>1</code> (the entity is gone) or <code>2</code>
(refused: unknown field, value out of range, too many timers). Queued calls apply in call order at the next
simulation boundary: right after <code>on_tick</code>, or at the start of the next step for calls made during a step.
<code>layer</code> refuses the change if the bloon has since moved to another layer.</p>

<h2 id="fields">Fields</h2>
{table(["Kind", "Read only", "Can also be set"], [
    ["Bloon (<code>bloon.</code>)", "<code>id</code>, <code>layer</code>, <code>fortified</code>, <code>regrow</code>, <code>is_moab</code>, <code>ref</code>, <code>properties</code> (the bits native immunity checks, as a query's <code>has</code>), <code>lead</code>, <code>black</code>, <code>white</code>, <code>zebra</code>, <code>purple</code>, <code>frozen</code> (0 or 1)", "<code>hp</code>, <code>x</code>, <code>y</code>, <code>distance</code>, <code>path</code>, <code>hold</code> (0 or 1), <code>camo</code> (only to 0, removing camo from its children too)"],
    ["Tower (<code>tower.</code>)", "<code>id</code>, <code>x</code>, <code>y</code>, <code>tier.top</code>, <code>tier.middle</code>, <code>tier.bottom</code>, <code>pops</code>", "<code>target</code> (0 First, 1 Last, 2 Close, 3 Strong, 4 Point; reads -1 for other modes), <code>point.x</code>, <code>point.y</code>"],
    ["Projectile (<code>projectile.</code>)", "<code>id</code>, <code>owner</code>, <code>x</code>, <code>y</code>", "<code>velocity.x</code>, <code>velocity.y</code>, <code>damage</code>, <code>pierce</code>, <code>remaining</code> (seconds)"],
])}
<p data-doc-lang="wasm">In Rust, turn a name into an ID once with the <code>fields!</code> macro, as the <a href="#example">example</a> does.</p>

<h2 id="data">Data and timers</h2>
<ul>
  <li><strong>Data:</strong> up to 512 bytes per entity per mod. Writing nothing removes it.</li>
  <li><strong>Timers:</strong> up to 8 names (32 bytes each) per entity per mod, 1–10,000,000 simulation steps ahead (60 per second). <code>0</code> cancels; setting a name again moves it.</li>
  <li>A due timer runs <code>on_timer(ctx)</code> at the start of a step, with <code>ctx.event</code> holding <code>ref</code>, <code>kind</code>, <code>id</code> and <code>name</code>. It fires once.</li>
  <li>A bloon's children copy its data and timers. A tower keeps them through upgrades. Projectiles made by a projectile copy them.</li>
  <li>Your mod only sees its own data and timers.</li>
</ul>
{code(TIMER_RHAI, "rhai")}
{code(TIMER_RS, "rust")}

<h2 id="queries">Queries</h2>
{code('let near = query(#{kind: "bloon", circle: [x, y, 40.0], limit: 8});', "rhai")}
{code(QUERY_RS, "rust")}
{table(["Key", "Meaning"], [
    ["<code>kind</code>", "<code>\"bloon\"</code>, <code>\"tower\"</code> or <code>\"projectile\"</code> (required)"],
    ["<code>limit</code>", "1–256 (required in Rhai; Rust defaults to the size of your array)"],
    ["<code>circle</code>", "<code>[x, y, radius]</code>"],
    ["<code>path</code>", "Bloons only: <code>[path, from, to]</code> along a track. Give at most one of <code>circle</code> and <code>path</code>."],
    ["<code>has</code>, <code>lacks</code>", "Bloons only, as bits: 1 lead, 2 black, 4 white, 8 purple, 16 frozen, 32 camo, 64 fortified, 128 regrow, 256 MOAB-class"],
    ["<code>name</code>", "Bloon or tower type, such as <code>\"Red\"</code> or <code>\"MonkeyVillage\"</code>"],
    ["<code>tag</code>", "Bloons only: a game or mod tag"],
    ["<code>status</code>", "Bloons or towers with a <a href='/docs/statuses/'>status</a>"],
    ["<code>exclude</code>", "A reference to leave out"],
])}
<p>With a circle, results are nearest first. Otherwise bloons furthest along the track come first, and towers and
projectiles are ordered by ID.</p>

<h2 id="example">Example: war drums</h2>
<p>Twice a second, every Monkey Village gives the towers around it a status (the Rust version is the
<a href="{GH}/tree/main/tools/mod_examples/war-drums">War Drums</a> example mod).</p>
{code(DRUMS_RHAI, "rhai")}
{code(DRUMS_RS, "rust")}

<h2 id="limits">Limits</h2>
<ul>
  <li><code>damage</code> takes 0–1,000,000,000 and goes through the normal damage path (children, cash, hooks). <code>credit</code> is a tower reference (or 0) that gets the pops; <code>before_damage</code> sees the tag as <code>ctx.event.tag</code>.</li>
  <li>At most 4096 queued calls per step, shared by all mods; the rest are dropped, the same way for every co-op player.</li>
  <li>Searching costs budget: each lookup or query candidate is 10 fuel in Wasm, and one operation per 16 in Rhai. See <a href="/docs/scripts/#limits">script limits</a>.</li>
  <li>A Rust <code>Query</code> is built in a 192-byte buffer; if long names overflow it, <code>run</code> returns <code>None</code>.</li>
</ul>
""")

page("events", "Scripting", "Events & damage",
     "Hits, leaks, spawns and ends, and the source of damage.",
     f"""
<p>To receive an event, define a function with its name (in Rust, export it). Events nobody listens to cost next to
nothing.</p>

<h2 id="list">Events</h2>
{table(["Event", "When", "<code>ctx.event</code>"], [
    ["<code>on_hit</code>", "Every hit that lands (immune bloons excluded), after <code>before_damage</code> and before the damage", "<code>ref</code>, <code>bloon</code>, <code>damage</code>, <code>status_only</code>, <code>tag</code>, <code>source</code>"],
    ["<code>before_leak</code>", "A bloon is about to cost lives", "<code>ref</code>, <code>bloon</code>, <code>lives</code>"],
    ["<code>on_bloon_spawn</code>", "A bloon was made, children included", "<code>ref</code>, <code>id</code>, <code>layer</code>, <code>bloon</code>, <code>x</code>, <code>y</code>"],
    ["<code>on_bloon_layer</code>", "The same bloon dropped a layer or regrew", "<code>ref</code>, <code>id</code>, <code>layer</code>, <code>from_layer</code>, <code>bloon</code>, <code>from_bloon</code>"],
    ["<code>on_bloon_gone</code>", "Popped, leaked or removed", "<code>ref</code>, <code>id</code>, <code>layer</code>, <code>bloon</code>, <code>x</code>, <code>y</code>, <code>reason</code>, <code>source</code> (popped only)"],
    ["<code>on_projectile_spawn</code>", "A projectile was made", "<code>ref</code>, <code>id</code>, <code>x</code>, <code>y</code>, <code>source</code> (if known)"],
    ["<code>on_projectile_end</code>", "A projectile left the game", "<code>ref</code>, <code>id</code>, <code>reason</code>: <code>pierce</code>, <code>expired</code> or <code>removed</code>"],
])}
<p>Also: <code>on_timer</code> (<a href="/docs/entity-api/#data">timers</a>), and <code>on_status_tick</code> and
<code>on_status_end</code> (<a href="/docs/statuses/#events">statuses</a>).</p>

<h2 id="return">What to return</h2>
<ul>
  <li><code>on_hit</code> returns nothing. A Rhai function gives back its last value even after a semicolon, so end it with <code>()</code>; returning a call's result switches the script off. It can't change the damage; use <code>before_damage</code> for that. It runs once per hit, even when the damage is cancelled or 0 (<code>damage</code> is what the bloon will take).</li>
  <li><code>before_leak</code> may return <code>#{{lives: n}}</code> or <code>#{{cancel: true}}</code> (no lives lost), or nothing.</li>
  <li>The spawn, layer, gone and end events return a list of <a href="/docs/scripts/#commands">commands</a>, like other event callbacks.</li>
  <li>Hit hooks return no commands. To spawn bloons or effects (<code>spawn</code>, <code>spawn_effect</code>) or pay cash because of a hit, note it (script state, <code>set_data</code> or a 1-tick <code>timer</code>) and send the commands from <code>on_tick</code>, <code>on_timer</code> or a lifecycle event: they apply at the next tick boundary, never mid-pass. Visual calls (<code>show</code>, <code>float_text</code>) from a hit hook show at once.</li>
</ul>
{code(LEAK_RHAI, "rhai")}
{code(LEAK_RS, "rust")}
<p data-doc-lang="wasm">This is the <a href="{GH}/tree/main/tools/mod_examples/leak-insurance">Leak Insurance</a> example.</p>
<p><code>on_hit</code> and <code>before_leak</code> run where they happen, in the middle of a step. The spawn, layer,
gone and end events run together at the end of the step. If a step's script budget is nearly spent, events are
skipped, not saved for later.</p>

<h2 id="source">Who did it: the source</h2>
<p><code>ctx.event.source</code> (also in <code>before_damage</code>):</p>
{table(["Field", "Meaning"], [
    ["<code>attacker</code>", "The tower that made the attack (a sub-tower is itself)"],
    ["<code>tower</code>", "The tower that gets the credit"],
    ["<code>definition</code>, <code>tiers</code>, <code>paragon</code>", "That tower's type and upgrades when the attack was made, so they survive it being sold"],
    ["<code>cause</code>", "<code>attack</code>, <code>ability</code>, <code>damage_over_time</code>, <code>status</code> or <code>mod</code>"],
    ["<code>projectile</code>", "The projectile, as a reference"],
])}
<p data-doc-lang="wasm">Rust reads these with <code>events::cause()</code>, <code>attacker()</code>, <code>tower()</code>,
<code>projectile()</code>, <code>tiers()</code> and <code>paragon()</code>, and the entity with
<code>entity::event_ref()</code>.</p>

<h2 id="leaks">Leaks</h2>
<p>A leak goes <code>before_leak</code> (change the lives it costs, or cancel it), then the game's own Mana Shield
(Monkey Knowledge; scripts can't change it), then lives. A leak the Mana Shield holds costs no lives but is still
leak damage; one <code>before_leak</code> cancels is not.</p>

""")

page("statuses", "Scripting", "Statuses",
     "Poison, slows and auras you declare once and the game counts down for you.",
     f"""
<p>A status goes on bloons or towers. You declare it in your build script; a script only puts it on. The game handles
duration, stacks, tick damage and stat changes without running your code.</p>

<h2 id="declare">Declare it</h2>
{code(STATUS_PY, "python")}
{table(["Setting", "Rules"], [
    ["id", "1–32 of <code>a-z 0-9 _ -</code>; at most 32 statuses per mod"],
    ["<code>on</code>", "<code>\"bloon\"</code> or <code>\"tower\"</code>"],
    ["<code>duration</code>", "Seconds, above 0 and at most 3600"],
    ["<code>max_stacks</code>", "1–1000 (default 1)"],
    ["<code>reapply</code>", "What happens if it is already on (<a href='#reapply'>below</a>)"],
    ["<code>tick</code>", "Seconds between ticks: 0 for none (default), else 1/60–3600"],
    ["<code>tick_damage_per_stack</code>", "Bloons: 0–1,000,000 damage per tick, times the stacks"],
    ["<code>inherit</code>", "Bloons: children keep it, with the time left"],
    ["<code>immune</code>", "Bloons that never take it: <code>lead</code>, <code>black</code>, <code>white</code>, <code>purple</code>, <code>frozen</code>, <code>camo</code>, <code>fortified</code>, <code>regrow</code>, <code>moab</code>"],
    ["<code>modify</code>, <code>per_stack</code>", "Stat changes (<a href='#modify'>below</a>)"],
    ["<code>visual</code>", "How it looks (<a href='/docs/visuals/'>Visuals</a>)"],
])}

<h2 id="reapply">Applying it again</h2>
{table(["<code>reapply</code>", "Stacks", "Time left"], [
    ["<code>refresh</code> (default)", "The larger of old and new", "The new duration"],
    ["<code>add_refresh</code>", "Added, up to <code>max_stacks</code>", "The new duration"],
    ["<code>longest</code>", "The larger", "The longer"],
    ["<code>ignore</code>", "Unchanged", "Unchanged"],
])}
<p>Applying again never moves the next tick.</p>

<h2 id="modify">Stat changes</h2>
{table(["On", "Key", "Effect"], [
    ["Bloon", "<code>speed</code>", "Multiplier, 0–10"],
    ["Bloon", "<code>damage_taken_add</code>, <code>damage_taken_mult</code>", "A hit that does damage becomes (damage + add) × mult, rounded"],
    ["Tower", "<code>range</code>", "Multiplier, 0.01–10"],
    ["Tower", "<code>rate</code>", "Multiplies every weapon's cooldown, 0.01–100: below 1 attacks faster"],
    ["Tower", "<code>damage</code>, <code>pierce</code>", "Multipliers, 0–100, for the projectiles it fires"],
])}
<p>Several statuses multiply together, and tower changes apply after the game's own buffs. Normally
<code>modify</code> counts once however many stacks there are; with <code>per_stack=True</code> each multiplier
compounds (0.9 at 3 stacks is 0.729) and <code>damage_taken_add</code> is multiplied by the stacks.</p>
{note("Tower statuses don't change damage-over-time ticks, powers or cash, and don't pass to sub-towers or pets (give them the status themselves).", "warn")}

<h2 id="use">Use it from a script</h2>
{table(["Rhai", "Rust (<code>status::</code>)"], cols=("rhai", "wasm"), rows=[
    ["<code>apply(r, \"poison\", stacks)</code>", "<code>apply(r, id, stacks, 0.0, 0)</code>"],
    ["<code>apply(r, \"poison\", stacks, seconds, source)</code>", "<code>apply(r, id, stacks, secs, source)</code>"],
    ["<code>remove(r, \"poison\")</code>", "<code>remove(r, id)</code>"],
    ["<code>status(r, \"poison\")</code>: <code>#{stacks, time, source}</code> or <code>()</code>", "<code>stacks</code>, <code>time_left</code>, <code>source</code>"],
])}
<p>These take effect at once. <code>seconds</code> 0 means the declared duration (3600 at most), and
<code>source</code> is the tower credited with its damage, or 0. <code>apply</code> returns <code>0</code> done,
<code>1</code> gone, <code>2</code> refused, <code>3</code> immune or <code>4</code> full (an entity holds 16 of your
statuses). You can read another mod's status as <code>"othermod:poison"</code>, but not change it.</p>

<h2 id="events">Ticks and ends</h2>
<p>Optionally, <code>on_status_tick</code> and <code>on_status_end</code> tell your mod about its own statuses.
<code>ctx.event</code> has <code>ref</code>, <code>kind</code>, <code>id</code>, <code>status</code>,
<code>stacks</code> and <code>source</code>, plus <code>damage</code> for ticks and <code>reason</code>
(<code>expired</code> or <code>removed</code>) for ends. Statuses on a popped bloon or sold tower just disappear,
with no event. A tower keeps its statuses through upgrades.</p>
<p>Complete examples: <a href="{GH}/tree/main/tools/mod_examples/stacking-poison">Stacking Poison</a> and
<a href="{GH}/tree/main/tools/mod_examples/war-drums">War Drums</a>.</p>
""")

page("visuals", "Scripting", "Visuals",
     "Tints, icons, bars, effects and floating text. They never change how the game plays.",
     f"""
<h2 id="status">On a status</h2>
<p>Give a status a <code>visual</code> and it is drawn for as long as the status is on:</p>
{table(["Key", "Value"], [
    ["<code>tint</code>", "<code>\"#rrggbb\"</code>, multiplied into the bloon's or tower's colours"],
    ["<code>icon</code>", "One of your <a href='#icons'>icons</a>, shown above it"],
    ["<code>bar</code>", "<code>\"stacks\"</code> (out of <code>max_stacks</code>) or <code>\"time\"</code> (left of the duration)"],
    ["<code>color</code>", "Colour of the bar and effect"],
    ["<code>effect</code>", "<code>\"ring\"</code> (a pulsing circle) or <code>\"sparkle\"</code> (orbiting dots)"],
])}

<h2 id="script">From a script</h2>
<p data-doc-lang="wasm"><strong>Wasm:</strong> prefer the <a href="/docs/presentation/">presentation module</a>:
<code>frame::show</code>, <code>hide</code> and <code>float_text</code> run on this machine each frame, with no lockstep delay (and a shader's
<code>slot</code> stays in step with the data the same module writes). The sim calls below still work. <strong>Rhai</strong> sim scripts, and a status's
<code>visual</code> above, stay as they are: they have no presentation module.</p>
<p data-doc-lang="rhai">A Rhai sim script shows looks with these calls. (Its <a href="/docs/presentation/">presentation module</a> can do it instead,
with no lockstep delay.)</p>
{table(["Rhai", "Rust (<code>visual::</code>)"], cols=("rhai", "wasm"), rows=[
    ["<code>show(r, #{tint, icon, bar, color, effect, seconds})</code>", "<code>Look::new().tint(0x80ff80).bar(0.5).seconds(2.0).show(r)</code>"],
    ["<code>hide(r)</code>", "<code>hide(r)</code>"],
    ["<code>float_text(r, \"text\", \"#ff4040\")</code>", "<code>float_text(r, \"text\", 0xff4040)</code>"],
])}
<ul>
  <li><code>show</code> replaces your mod's previous look on that entity. Here <code>bar</code> is a fill from 0 to 1. With no <code>seconds</code>, or 0, it lasts until <code>hide</code> or the entity is gone.</li>
  <li><code>float_text</code> (48 characters at most) rises from the entity for a second.</li>
  <li>With several looks at once, tints are averaged and up to 4 icons and 3 bars are drawn. The 4096 looks and 128 texts at once are shared equally by the loaded mods: past its share, a mod's new looks aren't kept and its new text replaces its oldest, never another mod's.</li>
</ul>

<h2 id="effects">Effects and props (sim commands)</h2>
<p>These are sim commands. A <a href="/docs/presentation-effects/#effects">presentation module has its own</a> <code>spawn_effect</code>,
<code>prop</code> and <code>remove_prop</code> that do the same on this machine only.</p>
{table(["Command", "Fields", "Does"], [
    ["<code>#{op: \"spawn_effect\", pos: [x, y], fx: \"...\", scale: 1.0}</code> (Rust <code>cmd::spawn_effect([x, y], fx).scale(s)</code>)", "<code>pos</code> on the map, <code>fx</code> the name of an existing native particle effect, <code>scale</code> (default 1)", "Plays that effect on the map"],
    ["<code>#{op: \"prop\", id, asset, pos: [x, y, z], rot: 0.0, scale: 1.0, anim: \"\", visible: true}</code> (Rust <code>cmd::prop(id, asset, pos)</code>)", "<code>id</code> your name for it, <code>asset</code> a <a href=\"/docs/models/\">custom model</a> (<code>mod:my-mod/portal</code>), <code>rot</code> and <code>scale</code>, <code>anim</code> an animation name", "Places or moves a 3D prop (at most 256); the same <code>id</code> updates it"],
    ["<code>#{op: \"remove_prop\", id}</code> (Rust <code>cmd::remove_prop(id)</code>)", "<code>id</code>", "Removes it"],
])}
<p>They go through the commands every other sim command does, so in co-op they happen in lockstep for everyone and are part of the
game's state (the props are in the checksum and a rejoin snapshot). For something only this player should see, use the presentation
module's <a href="/docs/presentation-effects/#effects">counterparts</a>; for a look on an entity, <code>show</code> above.</p>

<h2 id="projectiles">Projectiles</h2>
<p>A projectile accepts only <code>tint</code> and <code>seconds</code>. Anything it creates, such as splits or
explosions, isn't tinted; tint those in <code>on_projectile_spawn</code>.</p>
{note("Particle effects (trails, glows), parts drawn with the game's own effect shaders, model outlines, lightning, beams and orbiting glaives are not tinted.", "warn")}

<h2 id="icons">Icons</h2>
<p>Icons are your own PNGs, at most 256 × 256 pixels and 256 KiB, 32 per mod. Put them at
<code>assets/&lt;folder&gt;/&lt;name&gt;.png</code> in a mod folder named after its ID:</p>
{code('mod.icon_file("icons/poison.png")   # assets/icons/poison.png', "python")}
<p>A mod with a missing or unreadable icon doesn't load. Co-op rooms send icons with the mod.</p>
""")

# ---------------------------------------------------------------- Playing

page("projectiles", "Scripting", "Projectiles",
     "Road spikes, mines, explosions or your own projectile, wherever a script puts them.",
     f"""
<p>A script can put a projectile anywhere on the map. Each one comes from a template in your manifest, which starts from
one of the game's projectiles and may change its fields.</p>

<h2 id="templates">Templates</h2>
{code(PROJ_PY, "python")}
{table(["Setting", "Rules"], [
    ["name", "1–64 of <code>A-Z a-z 0-9 _ - .</code>; at most 64 templates per mod"],
    ["<code>from_</code>", "A Power's projectile (<code>RoadSpikes</code>, <code>GlueTrap</code>, <code>MoabMine</code>, <code>CamoTrap</code>, <code>CashDrop</code>) or a JSON pointer to a projectile under <code>/tower_tiers/</code>, <code>/heroes/</code> or <code>/power_projectiles/</code>"],
    ["overrides", "Fields merged into it. Each must already exist on it: a misspelt one stops the mod loading, as does a wrong type"],
])}
<p>There are no templates written from scratch: a projectile has over a hundred fields, so you always start from the game's own.</p>

<h2 id="spawn">Spawn one</h2>
{table(["Rhai", "Rust", "Does"], cols=("rhai", "wasm"), rows=[
    ["<code>spawn_projectile(name, x, y, dir)</code>", "<code>projectile::spawn(name, x, y, dir)</code>", "Your template at (x, y), facing <code>dir</code> radians. Pops are credited to no one."],
    ["<code>spawn_projectile(name, x, y, dir, tower)</code>", "<code>projectile::spawn_for(name, x, y, dir, tower)</code>", "The same, its pops credited to that tower (a reference)."],
])}
<p>It returns the projectile's reference, or 0 if refused. It is made as soon as your event has run, before anything else
happens, so the reference is exact and you can use it straight away: <code>set</code>, <code>set_data</code>, <code>timer</code>,
<code>show</code> and <code>float_text</code> work in the same hook, and <code>get</code> answers its id, owner and position
(its other fields from the next hook). The damage it does has cause <code>mod</code>, as does what it makes (an explosion, children).</p>
<ul>
  <li><strong>Not from hit hooks</strong> (<code>before_damage</code>, <code>on_hit</code>, <code>before_fire</code>,
  <code>before_leak</code>): they run in the middle of the game's update, where nothing can be made, so they return 0. Note the
  hit (script state or a 1-tick <code>timer</code>) and spawn from <code>on_timer</code>, <code>on_tick</code> or a lifecycle event.</li>
  <li>A mod's projectile doesn't go through <code>before_fire</code>. Afterwards it is a normal projectile:
  <code>on_projectile_spawn</code>, <code>on_projectile_end</code>, children, timers.</li>
  <li>Limits, all mods together and the same for every player: 64 spawns per step, 512 mod-made projectiles alive.</li>
  <li>Positions are map units (|x|, |y| at most 2000; the map is about 300 x 235 around 0, 0). Only your own mod's templates.</li>
</ul>

<h2 id="example">Example: trap bloons</h2>
<p><a href="{GH}/tree/main/tools/mod_examples/trap-bloons">Trap Bloons</a> adds a Spike Bloon that leaves road spikes where it
pops and a Bomb Bloon that explodes like a bomb (the Rust version is the example mod; the Rhai one does the same):</p>
{code(TRAP_RHAI, "rhai")}
{code(TRAP_RS, "rust")}
""")

page("input", "Scripting", "Keys & mouse",
     "A player's key presses, clicks, mouse moves and scrolling, in every player's copy of your script.",
     f"""
<p>Export <code>on_key</code> or <code>on_mouse</code> and your script gets the player's keyboard and mouse during a match.
Scripts change the game, so the events go through the same path as any other player action: in co-op every player's copy
of your script gets every player's events, in the same order, at the same simulation step, each stamped with its player.
Nothing is captured while no loaded script has either hook.</p>

<h2 id="events">The events</h2>
{table(["Field", "on_key", "on_mouse"], [
    ["<code>player</code>", "yes", "yes: the co-op slot (0 in single player)"],
    ["<code>action</code>", "<code>down</code>, <code>up</code>, <code>repeat</code> (held)", "<code>down</code>, <code>up</code>, <code>move</code>, <code>wheel</code>"],
    ["<code>key</code>, <code>code</code>", "the key's name and number (<a href='#keys'>below</a>)", "-"],
    ["<code>button</code>", "-", "<code>left</code>, <code>right</code>, <code>middle</code> (down / up; empty for move and wheel)"],
    ["<code>shift</code>, <code>ctrl</code>, <code>alt</code>, <code>meta</code>, <code>mods</code>", "held modifiers (and as bits 1, 2, 4, 8)", "the same (not on moves)"],
    ["<code>x</code>, <code>y</code>", "-", "map position (0, 0 when not over the map)"],
    ["<code>over_map</code>", "-", "true over the map, false over the game's HUD or off the ground"],
    ["<code>screen_x</code>, <code>screen_y</code>", "-", "window position in pixels"],
    ["<code>wheel_x</code>, <code>wheel_y</code>", "-", "the scroll (wheel only)"],
    ["<code>dx</code>, <code>dy</code>", "-", "moves: the pointer's movement since the last move, in pixels (raw while the <a href='/docs/camera/#lock'>pointer is locked</a>)"],
    ["<code>look_yaw</code>, <code>look_pitch</code>", "the player's <a href='/docs/camera/#look'>camera look</a> (0 without one)", "the same"],
    ["<code>dropped</code>", "events of this player's batch dropped past the limits", "the same"],
])}
{table(["Rhai", "Rust"], cols=("rhai", "wasm"), rows=[
    ["<code>ctx.event.key</code>, <code>ctx.event.action</code>…", "<code>input::key()</code> (a <code>KEY_*</code> code), <code>input::action()</code> (<code>DOWN</code>, <code>UP</code>, <code>REPEAT</code>, <code>MOVE</code>, <code>WHEEL</code>)"],
    ["<code>ctx.event.button</code>", "<code>input::button()</code>: <code>Some(LEFT / RIGHT / MIDDLE)</code>, <code>None</code> for moves and the wheel"],
    ["<code>ctx.event.x</code>, <code>ctx.event.over_map</code>", "<code>input::mouse_x()</code>, <code>mouse_y()</code>, <code>over_map()</code>, <code>screen_x()</code>, <code>screen_y()</code>"],
    ["<code>ctx.event.shift</code>…", "<code>input::shift()</code>, <code>ctrl()</code>, <code>alt()</code>, <code>meta()</code>, <code>mods()</code>"],
    ["<code>ctx.event.player</code>, <code>ctx.event.dropped</code>", "<code>input::player()</code>, <code>input::dropped()</code>, <code>wheel_x()</code>, <code>wheel_y()</code>"],
    ["<code>ctx.event.dx</code>, <code>ctx.event.look_yaw</code>…", "<code>input::dx()</code>, <code>dy()</code>, <code>look_yaw()</code>, <code>look_pitch()</code>"],
])}

<h2 id="timing">When they arrive</h2>
<ul>
  <li>A player's events since their last send are one batch: key and button events in the order they happened, then one
  <code>move</code> with the last position, then one <code>wheel</code> with the scrolling added up.</li>
  <li>The batch reaches your hooks at the next simulation step boundary: in single player before the frame's steps, in
  co-op when the batch's frame starts (a player sends at most 10 a second). So a hook can't stop the game's own handling
  of that key or click: <a href='#claims'>claim</a> it instead.</li>
  <li>Mouse moves go only to mods whose manifest asks for them (<code>mouse_move</code>).</li>
  <li>Only while the game window has focus, during a match, with no menu, popup or text field open. There is no text input
  and no clipboard: keys only.</li>
  <li>Each event is one call of your hook (Wasm fuel or the Rhai operation budget, as any hook).</li>
</ul>

<h2 id="claims">Claiming keys and buttons</h2>
{code(INPUT_PY, "python")}
<p>A claimed key isn't the game's during a match (B no longer picks up a Heli Pilot), and its events go to your mod only.
A claimed <code>right</code> or <code>middle</code> button is yours while the mouse is over the map. Never claimable:
Escape, Enter, Num Enter, F1–F6, F11, the modifier keys, the left button (placing and selecting towers); a player's own
pause key still pauses. If two enabled mods claim the same key, the one higher in the Mods list has it, and the other's
card says so.</p>

<h2 id="held">Keys held, in the presentation module</h2>
<p>A script's <a href="/docs/presentation/">presentation module</a> reads which keys this machine holds <em>now</em>, every rendered frame:
Rust <code>frame::key_held(code)</code>, Rhai <code>key_held(code)</code> (codes as in <a href="#keys">Keys</a>). It needs no claim and sends nothing
to the game or the other players, so it is for cosmetic input only (a local camera, a held-key effect); anything that must change the game still goes
through <code>on_key</code> in the sim module. It reads the 75 keys the game lets a mod claim; the 18 reserved keys (Escape, Enter, F1–F6, F11, the
modifiers) always read as not held. It reads nothing while a menu is open, the window is out of focus, or the game is over.</p>
<p><strong>Reading a key does not take it from the game.</strong> An unclaimed key still triggers the game's own hotkey; only a
<a href="#claims">claimed</a> key stops being the game's. To use a key as your own, claim it, even if you only poll it.</p>

<h2 id="keys">Keys</h2>
<p>Physical keys, named for a US layout. Rust: <code>input::KEY_A</code>, <code>KEY_0</code>, <code>KEY_F1</code>,
<code>KEY_PAGE_UP</code>, <code>KEY_NUM5</code>, <code>KEY_LEFT_SHIFT</code>…</p>
{table(["Names", "Codes"], [
    ["<code>A</code>–<code>Z</code>", "1–26"],
    ["<code>0</code>–<code>9</code>", "30–39"],
    ["<code>F1</code>–<code>F12</code>", "41–52"],
    ["<code>Space</code> <code>Enter</code> <code>Tab</code> <code>Backspace</code> <code>Escape</code> <code>Insert</code> <code>Delete</code> <code>Home</code> <code>End</code> <code>PageUp</code> <code>PageDown</code>", "60–70"],
    ["<code>Up</code> <code>Down</code> <code>Left</code> <code>Right</code>", "71–74"],
    ["<code>Minus</code> <code>Equal</code> <code>Comma</code> <code>Period</code> <code>Slash</code> <code>Semicolon</code> <code>Apostrophe</code> <code>LeftBracket</code> <code>RightBracket</code> <code>Backslash</code> <code>Grave</code>", "80–90"],
    ["<code>Num0</code>–<code>Num9</code>, <code>NumEnter</code>", "100–110"],
    ["<code>LeftShift</code> <code>RightShift</code> <code>LeftCtrl</code> <code>RightCtrl</code> <code>LeftAlt</code> <code>RightAlt</code> <code>LeftMeta</code> <code>RightMeta</code>", "120–127"],
])}
<p>Other keys aren't delivered. The window system reports no extra mouse buttons.</p>

<h2 id="example">Example: spike drop</h2>
<p><a href="{GH}/tree/main/tools/mod_examples/spike-drop">Spike Drop</a>: press B over the map to drop road spikes under the
mouse, once a second per player (the Rust version is the example mod; the Rhai one does the same).</p>
{code(INPUT_RHAI, "rhai")}
{code(INPUT_RS, "rust")}
""")

SHADER_ERRORS = """
sprites shader not used: shaders/tint.glsl:12: while loops are not allowed
sprites shader not used: graphics driver: ERROR: 0:2: Use of undeclared identifier 'glow'
"""

GLOW_MANIFEST = """
"shaders": {
  "targets": { "sprites": { "fragment": "shaders/glow.glsl" } },
  "data": [{ "name": "glow", "size": [256, 1] }],
  "uniforms": ["Glow"]
}
"""
GLOW_GLSL = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "mod_examples", "status-glow", "assets", "shaders", "glow.glsl"), encoding="utf-8").read()
GLOW_SIM = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "mod_examples", "status-glow", "sim", "src", "lib.rs"), encoding="utf-8").read()
CAMERA_PRESENT_RS = """
#![no_std]
use rtd6_mod::{input, present::frame};

static mut ON: bool = false;

#[unsafe(no_mangle)]
pub extern "C" fn on_frame(_dt: f64) {
    let on = unsafe { &mut *core::ptr::addr_of_mut!(ON) };
    let held = frame::key_held(input::KEY_C);
    if held && !*on { frame::pointer_lock(true); }
    if held { frame::camera([0.0, 40.0, 0.0], None, None, 70.0, true); }
    else if *on { frame::camera_reset(); frame::pointer_lock(false); }
    *on = held;
}
"""

GLOW_PRESENT = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "mod_examples", "status-glow", "present", "src", "lib.rs"), encoding="utf-8").read()

SHADER_SAMPLES = {t: open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "shader_samples", f"{t}.glsl"), encoding="utf-8").read()
                  for t in ("sprites", "particles", "map", "models", "post")}  # checked by mod_shaders' website_shader_samples_pass_the_check

SHADER_GLSL = """
// assets/shaders/tint.glsl
vec4 rtd6_fragment(vec4 stock) {
    vec3 warm = stock.rgb * vec3(1.10, 0.96, 0.82);
    float edge = length(rtd6_world.xz / vec2(150.0, 115.0));
    float shade = 1.0 - 0.4 * smoothstep(0.45, 1.1, edge);
    return vec4(warm * shade, stock.a);
}
"""

VERSUS_RHAI = """
// Two players, two lanes: player 0 builds on the left and defends track 0, player 1 the right
// and track 1. Lives are the mod's own.
fn on_match_start(ctx) { this.lives = [100, 100]; [] }
fn before_place(ctx) { #{cancel: (ctx.event.position[0] < 0.0) != (ctx.event.player == 0)} }
fn before_fire(ctx) {
    if ctx.event.target != () && ctx.event.path != ctx.event.player { return #{skip: true}; }
    #{}
}
fn before_leak(ctx) {
    if ctx.event.path < 2 { this.lives[ctx.event.path] -= 1; }
    #{cancel: true}
}
fn on_round_end(ctx) { [#{op: "cash", amount: 200}] }
"""

VERSUS_END_RHAI = """
// Each player's own send button; the match ends when someone's lives run out.
fn on_match_start(ctx) {
    let out = [];
    for p in ctx.event.players {
        out.push(#{op: "ui", widget: #{id: `send${p}`, player: p, actions: #{"": "send"},
            tree: #{name: "Send", active: true, children: []}}});
    }
    out
}
fn send(ctx) {   // only the panel's player can press it: ctx.player is that player
    [#{op: "cash", amount: -25, player: ctx.player}, #{op: "spawn", name: "Red", count: 8, spacing: 0.3, path: 1 - ctx.player}]
}
fn before_leak(ctx) { this.loser = ctx.event.path; #{cancel: true} }   // a leak on your lane (track = slot) loses
fn on_tick(ctx) {
    if this.loser != () && !this.ended { this.ended = true; return [#{op: "end_match", losers: [this.loser]}]; }
    []
}
fn on_player_left(ctx) { [#{op: "end_match", winners: ctx.event.players}] }
"""

VERSUS_END_RS = """
use core::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use rtd6_mod::{ctx, decide, events, players, cmd};
static LOSER: AtomicI32 = AtomicI32::new(-1);
static ENDED: AtomicBool = AtomicBool::new(false);

#[unsafe(no_mangle)]
pub extern "C" fn send() {
    let p = ctx::player();
    cmd::cash(-25.0).player(p as u8).send();
    cmd::spawn("Red", 8, 0.3).path(1 - p as u8).send();
}
#[unsafe(no_mangle)]
pub extern "C" fn before_leak() { LOSER.store(events::path(), Relaxed); decide::cancel(); }
#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let loser = LOSER.load(Relaxed);
    if loser >= 0 && !ENDED.swap(true, Relaxed) { players::end_match(players::mask() & !(1 << loser)); }
}
#[unsafe(no_mangle)]
pub extern "C" fn on_player_left() { players::end_match(players::mask()); }
"""

VERSUS_RS = """
// Two players, two lanes: player 0 builds on the left and defends track 0, player 1 the right
// and track 1. Lives are the mod's own.
use core::sync::atomic::{AtomicI32, Ordering::Relaxed};
use rtd6_mod::{decide, entity, event, events, cmd};

static LIVES: [AtomicI32; 2] = [AtomicI32::new(100), AtomicI32::new(100)];

#[unsafe(no_mangle)]
pub extern "C" fn before_place() {
    let left = event::x() < 0.0;
    if left != (events::player() == 0) { decide::cancel(); }
}
#[unsafe(no_mangle)]
pub extern "C" fn before_fire() {
    if entity::event_ref() != 0 && events::path() != events::player() { decide::skip(); }
}
#[unsafe(no_mangle)]
pub extern "C" fn before_leak() {
    if let Some(l) = LIVES.get(events::path() as usize) { l.fetch_sub(1, Relaxed); }
    decide::cancel();
}
#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() { cmd::cash(200.0).send(); }
"""

page("versus", "Scripting", "Players & versus",
     "Who did what in co-op, each player's cash, sending bloons down a lane, holding back abilities and rounds, each player's own panel, and ending the match.",
     f"""
<p>For mods where co-op players play against each other: a Battles-style versus on one map, each player defending
a lane. Everything here runs in the shared simulation, so every player's copy of your script sees the same values;
a script never knows which player is the local one. A player is a co-op slot, 0 to 3; in single player always 0.</p>

<h2 id="who">Who did it</h2>
<p><code>ctx.player</code> (every hook; Rust <code>ctx::player()</code>) is the player whose action is running: placing,
upgrading, selling, an ability, a widget button, a map pick, starting a round, input. Work the step does on its own
(<code>on_tick</code>, timers, round end, pops, leaks, auto start) has -1 in co-op.</p>
{table(["Event", "ctx.event.player"], [
    ["<code>on_round_start</code>, <code>on_round_end</code>, <code>on_pop</code>, <code>on_towers_changed</code>, widget buttons", "the same as <code>ctx.player</code>"],
    ["<code>before_place</code>, <code>before_upgrade</code>, <code>on_tower_upgraded</code>, <code>on_set_point</code>, <code>on_ability</code>, <code>on_map_pick</code>, tower widgets", "the acting player (for a hero's xp levels and the upgrades of <code>hero_xp</code> / <code>upgrade_tower</code> commands: the tower's owner, or the command's <code>player</code>)"],
    ["<code>on_tower_placed</code>, <code>on_tower_sold</code>, <code>before_sell</code>, tower queries", "the tower's owner (the snapshot's <code>player</code>)"],
    ["<code>before_fire</code>, <code>on_status_tick</code>, <code>on_status_end</code>", "the tower's owner"],
    ["<code>on_key</code>, <code>on_mouse</code>", "the player whose input it is"],
])}
<p>A tower's owner is <code>get(r, "tower.player")</code>; a hit's <code>source.player</code> is its tower's owner (Rust
<code>events::source_player()</code>). Bloon events carry the bloon's track as <code>path</code> (<code>before_leak</code>,
<code>on_bloon_spawn</code>, <code>on_bloon_layer</code>, <code>on_bloon_gone</code>; Rust <code>events::path()</code>).</p>

<h2 id="players">Players and leaving</h2>
{table(["Rhai", "Rust"], cols=("rhai", "wasm"), rows=[
    ["<code>players()</code>: the filled slots", "<code>players::mask()</code>: a bit per slot"],
    ["<code>player_count()</code>", "<code>players::count()</code>"],
    ["<code>cash_of(slot)</code>: <code>()</code> for a slot not in the match", "<code>players::cash_of(slot)</code>: <code>None</code> then"],
])}
{table(["Event", "When", "ctx.event", "May return"], [
    ["<code>on_match_start</code>", "once, before the first step (in co-op the players are known by then)", "<code>player</code>, <code>players</code>", "commands"],
    ["<code>before_player_left</code>", "a player is leaving (quit, timed out, desync)", "<code>player</code>, <code>players</code> (those left)", "<code>#{cancel: true}</code>"],
    ["<code>on_player_left</code>", "after", "<code>player</code>, <code>players</code>", "commands"],
])}
<p>By default the leaver's towers are dealt out to the others and their cash split among them, as in the game.
Cancelling <code>before_player_left</code> stops that: their towers stay theirs (still attacking, nobody can sell or upgrade
them) and their cash goes with them.</p>

<h2 id="cash">Cash per player</h2>
<p><code>#{{op: "cash", amount: 100, player: 1}}</code> pays that player (negative takes, down to 0). Without
<code>player</code> the acting player gets it; with no action running in co-op (<code>on_tick</code>, <code>on_round_end</code>,
timers) it's split evenly among the players.</p>

<h2 id="spawn">Sending bloons down a lane</h2>
<p><code>#{{op: "spawn", name: "Red", count: 10, spacing: 0.5, path: 1}}</code> puts them on track 1 (see
<code>track_count()</code>); <code>camo</code>, <code>regrow</code> and <code>fortified</code> pick the variant. Native rounds keep
alternating over the map's spawn tracks; for the same waves on every lane, change the rounds (an empty round set, or hold
them with <code>before_round_start</code> as the example below does) and spawn each wave on each lane's track.</p>
<p><code>#{{op: "place_tower", tower: "DartMonkey", pos: [x, y], player: 1}}</code> buys a tower for that player, as they
would: from their cash (refused if they can't pay, or can't build there), and it's theirs. Refund it with
<code>cash</code> to make it free. A mod's own placement doesn't go through <code>before_place</code> or
<code>on_tower_placed</code>.</p>

<h2 id="lanes">Lanes: before_fire</h2>
<p><code>before_fire</code> also has <code>player</code>, <code>target</code> (the aimed bloon's reference, <code>()</code> for none;
Rust <code>entity::event_ref()</code>) and <code>path</code> (its track). Return <code>#{{skip: true}}</code> (Rust
<code>decide::skip()</code>) to pass over that bloon: no emission, the cooldown comes back, and the tower's targeting leaves the
bloon out while it lives, so it takes its next candidate a step later. Up to 32 skipped bloons per tower; skipping one
again (targeting that doesn't use the list) or past 32 costs the cooldown like <code>cancel</code>.
<code>#{{target: r}}</code> (Rust <code>decide::target(r)</code>) aims the emission at bloon <code>r</code> instead.</p>
{note("Splash, auras and other area effects still hit every lane: keep a versus map's lanes apart.", "warn")}

<h2 id="hold">Holding back abilities and rounds</h2>
{table(["Interceptor", "When", "ctx.event"], [
    ["<code>before_ability</code>", "a player uses a ready ability (not abilities that go off by themselves)", "<code>player</code>, <code>tower</code>, <code>ability</code>, <code>index</code>, <code>x</code>/<code>y</code>, <code>target</code>"],
    ["<code>before_round_start</code>", "a round is about to start, by hand or auto start", "<code>player</code> (-1 for auto start in co-op), <code>round</code>"],
])}
<p>Both take <code>#{{cancel: true}}</code>. A cancelled round start also holds auto start until a round is started by hand.</p>

<h2 id="own">Each player's own panel, popup and pick</h2>
<p>A widget (<code>ui</code>), <code>popup</code> or <code>pick_map</code> with <code>player: 1</code> shows only to that player.
The list of widgets is still the same for everyone (the script is shared); only what each player sees differs. Only
that player can press its buttons, so <code>ctx.player</code> in its handler is always them, and only they can answer the
pick. A modal widget blocks only its player. Without <code>player</code>, everyone sees it, as before.
<code>#{{op: "cancel_pick", player: 1}}</code> cancels just that player's pick.</p>

<h2 id="end">Ending the match</h2>
<p><code>#{{op: "end_match", winners: [1]}}</code> ends the match: those players see their Victory screen, every other player
their Defeat screen. Or <code>winner: 1</code>, or <code>losers: [0]</code> (everyone else wins); with none of them everyone
loses. Single player: <code>winners: [0]</code> is a win. Only the first one counts. The game stops (no Continue, Freeplay
or Restart), and a match a mod ended records no result on the player's profile and pays no Monkey Money. Rust:
<code>players::end_match(mask)</code> (winners as bits). Hit hooks (<code>before_leak</code>) can't send commands: note the loss
there and end the match from <code>on_tick</code> or <code>on_bloon_gone</code>.</p>
<p>When a player leaves, <code>on_player_left</code> is the place to hand the others the win. That covers a host quitting
on purpose too: another player takes over the match and the old host's leave reaches the script (within about ten
seconds).</p>
{code(VERSUS_END_RHAI, "rhai")}
{code(VERSUS_END_RS, "rust")}

<h2 id="example">Examples</h2>
<p><a href="/docs/versus-examples/">Versus examples</a> has a two-lane sample in Rhai and Rust, and walks through Versus Lanes, a finished
two-player match built from everything on this page.</p>
""")

page("versus-examples", "Scripting", "Versus examples",
     "A two-lane versus sample in Rhai and Rust, and Versus Lanes, a whole two-player match mod.",
     f"""
<p class="lead">Worked examples for <a href="/docs/versus/">Players &amp; versus</a>.</p>

<h2 id="example">Example: two lanes</h2>
{code(VERSUS_RHAI, "rhai")}
{code(VERSUS_RS, "rust")}
<h2 id="versus-lanes">A whole mod: Versus Lanes</h2>
<p><a href="{GH}/tree/main/tools/mod_examples/versus-lanes">versus-lanes</a> is a finished two-player match built from
everything on this page (Rhai <code>lanes.rhai</code>, Rust <code>src/lib.rs</code>, the same rules in both). Each player defends one
lane and attacks the other, on the mod's own map, Twin Lanes. Round buttons are off: the mod runs the match itself.</p>
<ul>
  <li><strong>Lives.</strong> 100 each, the mod's own (<code>before_leak</code> cancels the shared ones). The first player to run out
  loses; if both run out in the same second, the one with more lives left wins. A player who leaves hands the other the win.</li>
  <li><strong>Waves.</strong> Every 20 seconds the same wave goes down both lanes. There are 16 set waves, one of them camo and one
  regrow, then Ceramic and MOAB waves that keep growing and turn fortified.</li>
  <li><strong>Income.</strong> Every 6 seconds each player is paid their income, which starts at $60.</li>
  <li><strong>Sends.</strong> A button sends bloons down the other lane for a price and raises the sender's income for the rest of
  the match. The other player's panel says what is coming.</li>
  <li><strong>No-leak bonus.</strong> A wave stopped without losing a life pays $20 plus $10 per wave gone, at most $300, when the
  next wave starts.</li>
  <li><strong>Buying lives.</strong> Ten lives for $400, then $600, $800 and so on.</li>
  <li><strong>Sides.</strong> A tower can only go on its owner's side (<code>before_place</code>) and only fires at its owner's lane
  (<code>before_fire</code> with <code>skip</code>).</li>
  <li><strong>The panel.</strong> Each player has their own: lives for both players, income, bloons sent and lives leaked, the next
  wave and its countdown, the send buttons, and a line for what just happened. It stays up with the result when the match ends.</li>
</ul>
{table(["Send", "Price", "Income", "Unlocks"], [
    ["8 Red", "$25", "+$1", "from the start"],
    ["6 Blue", "$40", "+$2", "from the start"],
    ["6 Green", "$60", "+$3", "after wave 1"],
    ["6 Yellow", "$100", "+$5", "after wave 2"],
    ["6 Pink", "$150", "+$7", "after wave 3"],
    ["6 Camo Green", "$130", "+$4", "after wave 4"],
    ["4 Lead", "$220", "+$8", "after wave 5"],
    ["8 Regrow Yellow", "$240", "+$7", "after wave 6"],
    ["5 Rainbow", "$450", "+$12", "after wave 7"],
    ["4 Ceramic", "$900", "+$15", "after wave 9"],
    ["1 MOAB", "$1500", "none", "after wave 11"],
    ["1 Fortified MOAB", "$2800", "none", "after wave 14"],
])}
<p>To play it, build the example, enable Versus Lanes on the Mods screen, open a private co-op room, pick
<strong>Twin Lanes</strong> in the map list (under Beginner) and start with a second player. The example's
<a href="{GH}/blob/main/tools/mod_examples/versus-lanes/README.md">README</a> has the build and install steps.</p>
<p>Twin Lanes is a <a href="/docs/content/#map"><code>map</code> operation</a> too: <code>map/make_map.py</code> writes its geometry (two
mirrored tracks, a neutral unplaceable strip between them) and its baked ground model from a script.</p>
{note("The prices and waves are first guesses and the match is checked by automated tests only: nobody has played a full match with them yet.")}
""")

page("camera", "Scripting", "Camera",
     "Your own world camera: anywhere, any direction, a mouse look and a pointer lock.",
     f"""
<p>A script can replace the game's camera with its own: a perspective view from any point, in any direction, smoothly
moved each step or snapped. In look mode the game turns the view with the mouse every frame and hands the result back to
your script as input; a pointer lock hides and grabs the mouse for first-person controls. The camera is never part of
the game state, so each co-op player can have their own. Two things set it:</p>
<ul>
  <li><strong>The presentation module</strong> (<a href="/docs/presentation/">presentation module</a>, with a Rhai or Wasm sim): <code>frame::camera</code>, <code>eye</code>,
  <code>camera_reset</code> and <code>pointer_lock</code> set <em>this machine's</em> camera every rendered frame. No lockstep, no blend, no
  co-op delay. While it is set it replaces the sim camera for that player. <strong>Prefer it</strong> for a camera one player drives.</li>
  <li><strong>The sim module or a Rhai script</strong>: the <code>camera</code> command below, once per step, in lockstep. Use it for a camera
  shared by every player (a cutscene: <code>player</code> left out). The mouse look it uses comes back as <code>look_yaw</code> / <code>look_pitch</code> input, for a script that
  must stay in step in co-op.</li>
</ul>

<h2 id="present">From the presentation module</h2>
<p>Local to the player: <code>frame::camera(eye, yaw, pitch, fov, mouse_look)</code> (degrees; <code>None</code> keeps the current yaw or pitch;
<code>mouse_look</code> lets the mouse turn it, read back with <code>frame::look()</code>) sets the camera, <code>frame::eye(x, y, z)</code> moves only the eye for
this frame, <code>camera_reset()</code> ends it, <code>pointer_lock(on)</code> grabs the mouse (Escape frees it). The last call in a frame wins.
Eye and angles are as in the table below. Hold C for a mouse-look camera above the map's centre:</p>
{code(CAMERA_PRESENT_RS, "rust")}

<h2 id="command">The camera command (sim)</h2>
{code(CAMERA_CMD_RHAI, "rhai")}
{code(CAMERA_CMD_RS, "rust")}
{table(["Field", "Default", "Meaning"], [
    ["<code>eye</code>", "required", "<code>[x, height, y]</code>: the map position (the <code>x</code> / <code>y</code> every other position uses) and the height above the ground"],
    ["<code>yaw</code>", "the view's", "degrees: 0 looks up the map (toward +y, up the screen in the normal view), 90 to the right (+x), -90 to the left"],
    ["<code>pitch</code>", "the view's", "degrees, positive looks up; -89 to 89"],
    ["<code>fov</code>", "60", "vertical field of view, 20 to 120 degrees"],
    ["<code>near</code>, <code>far</code>", "1, 5000", "clip distances (near 0.01 to 100, far up to 20000)"],
    ["<code>player</code>", "everyone", "a co-op slot: only that player's view"],
    ["<code>blend_ticks</code>", "1", "steps to move from the current view to this one; 0 snaps. One command a step with 1 is smooth (a step behind)"],
    ["<code>mode</code>", "<code>fixed</code>", "<code>look</code>: <a href='#look'>mouse look</a>"],
    ["<code>sensitivity</code>, <code>pitch_min</code>, <code>pitch_max</code>", "0.15, -89, 89", "look mode: degrees a pixel, and the pitch's range"],
])}
<p>The forward direction is (sin yaw · cos pitch, sin pitch, cos yaw · cos pitch) in (x, height, y). The eye is kept within
1000 of the map's centre and -100 to 2000 high; other numbers are clamped to their ranges, but a NaN or infinite one, or a
player past 3, is an invalid command (the script is disabled, as for any). <code>#{{op: "camera_reset"}}</code>
(<code>camera::reset(None)</code>) brings back the normal camera; so does disabling the script or a new match. While a mod camera
is active the pause menu has a <strong>Reset camera</strong> button: the normal view until your next <code>camera</code>.</p>

<h2 id="look">Mouse look</h2>
<p>With <code>mode: "look"</code> the game turns the view by the mouse every frame (right turns right, up looks up), whatever
the game speed, even paused; not while a menu, popup or text field is open. A <code>camera</code> command with
<code>yaw</code> / <code>pitch</code> snaps the look; leave them out to move only the eye (send the eye every step, not the
look). The player's look also comes back to every player's copy of the script as input, so scripts can use it and stay
in step in co-op:</p>
{table(["Hook", "Rhai", "Rust"], cols=(None, "rhai", "wasm"), rows=[
    ["<code>on_key</code>, <code>on_mouse</code>", "<code>ctx.event.look_yaw</code>, <code>look_pitch</code>: the event's player's", "<code>input::look_yaw()</code>, <code>look_pitch()</code>"],
    ["<code>on_tick</code>", "<code>ctx.event.looks[player]</code> (<code>[yaw, pitch]</code>), <code>ctx.event.look_yaw</code>: player 0's (single player: the player)", "<code>input::look(player)</code>, <code>input::look_yaw()</code>"],
])}
<p>The look arrives like key events: with the player's next input batch (single player: each frame; co-op: at most 10 a
second), applied before that batch's events. <code>on_tick</code>'s event has the looks once any player has sent one
(before that it is empty, as without a camera).</p>

<h2 id="lock">Pointer lock</h2>
<p><code>#{{op: "pointer_lock", on: true}}</code> (<code>camera::pointer_lock(true, None)</code>) grabs and hides the mouse
during the match: moves then carry the raw movement (<code>dx</code>, <code>dy</code>) and clicks land at the centre of the
map view (placing a tower, selecting, picking). It is let go whenever a menu, popup, text field or modal UI opens, or the
window loses focus, and taken again after. <strong>Escape always lets it go</strong>, until your script sends
<code>pointer_lock</code> on again (for example on a click). <code>player</code> picks one co-op player, as for the camera.</p>
<p>Platforms: macOS hides the cursor and detaches it from the mouse; Windows keeps it inside the window and reads raw
input; Linux (X11) grabs the pointer with raw motion; Wayland locks it where the compositor offers pointer constraints and
relative motion (without them there is no movement while locked).</p>

<h2 id="drawing">What changes on screen</h2>
<ul>
  <li>The map, towers, bloons and effects are drawn from your camera. Bloon and pop sprites face the camera; projectile
  sprites turn about their direction to face it; MOABs and props stand on their real spot.</li>
  <li>Clicking, placing towers, range circles and the input events' map positions follow your camera. A click on the sky
  (or past the edge of the world) is not on the map.</li>
  <li>The HUD stays as it is.</li>
</ul>

<h2 id="example">Example: orbit camera</h2>
<p><a href="{GH}/tree/main/tools/mod_examples/orbit-camera">Orbit Camera</a>: press C for an orbit around the map, again
for a mouse look from the map's edge with the pointer locked, again for the normal view; each co-op player has their own
(the Rust version is the example mod; the Rhai one does the same). It uses the per-step <code>camera</code> command, so its view
is a lockstep batch behind your mouse in co-op; with a presentation module the same camera would be local
(<a href="{GH}/tree/main/tools/mod_examples/first-person">First Person</a> does that).</p>
{code(CAMERA_RHAI, "rhai")}
{code(CAMERA_RS, "rust")}
""")

page("presentation", "Scripting", "Presentation layer",
     "A second module per script, Rust (Wasm) or Rhai, that runs on each player's machine every frame, for what must not lag co-op.",
     f"""
<p class="lead">A script can have a separate <strong>presentation module</strong>: Rust compiled to Wasm, or <strong>Rhai source</strong>, that runs on each
player's own machine, every rendered frame, outside the co-op lockstep. Use it for what must not wait for the
players' input to reconcile: a first-person camera, shader data, screen text, looks on entities. It never changes the
game: it is not in the checksum, a rejoin snapshot or a save.</p>
{note("API 2 only. The script it belongs to (its <em>sim</em> module) may be Rhai or Rust + Wasm, and the presentation module itself may be Rust or <a href=\"#rhai\">Rhai source</a>: any pairing works, and a Rhai presentation module needs no second Rust build.", "note")}
<p data-doc-lang="rhai">For a Rhai script: a <em>presentation module</em> is a <code>.rhai</code> file with <code>on_frame(dt)</code>, attached with
<code>mod.script(name, file=…, present="present.rhai")</code> (<a href="/docs/presentation-rhai/">Presentation in Rhai</a> has the example and every call). The script
hands it data with <code>publish(blob)</code> and <code>to_present(blob)</code>, and it answers with <code>send(blob)</code>, which arrives in the script's
<code>on_message(ctx)</code> as <code>ctx.event.data</code>.</p>

<h2 id="module">The module</h2>
{code(PRESENT_PY, "python")}
<ul>
  <li>One hook, <code>on_frame(dt: f64)</code>. No <code>init</code>: set up on the first frame.</li>
  <li>It may import <strong>only</strong> the reads below (the Wasm import module <code>rtd6_present</code>), and the sim module may
  import none of them. The wrong import is refused when the module loads, naming it.</li>
  <li>1 MiB file, 8 MiB memory, 200,000 fuel a frame (1,000,000 to load it: data segments and a start function). A trap or an exhausted budget stops only that module (<a href="/docs/troubleshooting/#presentation">Troubleshooting</a>). Every number is under <a href="#limits">Limits</a>.</li>
  <li>Share the code both modules must agree on (movement, say) in a plain crate both depend on.</li>
</ul>
{code(PRESENT_RS, "rust")}

<h2 id="rhai">Rhai instead of Wasm</h2>
<p>The presentation module may be Rhai source (a <code>.rhai</code> file defining <code>on_frame(dt)</code>) instead of a Wasm file.
Its functions and limits are on <a href="/docs/presentation-rhai/">Presentation in Rhai</a>.</p>

<h2 id="api">What it can use</h2>
<p>The test: if something is in the co-op checksum, a rejoin snapshot, or can be read back by the sim, it is the sim module's.
Everything else is the presentation module's.</p>
<p>The module talks to the game through a <strong>block in its own memory</strong> (<code>rtd6_present()</code>, exported by the SDK).
Before <code>on_frame</code> the host writes the frame, the keys, the published buffer and the sim's messages there; after it the host
takes what the module wrote there. So nearly everything below is a few loads and stores, with <strong>no host call</strong>: a call costs the
time of 40 to 260 instructions. Only reading the game is still a call.</p>
{table(["Calls", "What", "Cost in the module"], [
    ["<code>frame::dt / time / look / slot / steps_per_second / screen / published_tick</code>, <code>key_held(code)</code>", "This frame, this machine's clock, live keys and look", "A load each"],
    ["<code>frame::published_bytes()</code>, <code>published(&amp;mut buf)</code>", "The sim's last <code>publish</code>; copied in only when it changes", "A load, in place"],
    ["<code>frame::messages()</code>, <code>recv(&amp;mut buf)</code>", "The sim's <code>to_present</code> messages since the last frame", "A load each, in place"],
    ["<code>frame::send(bytes)</code>, <code>send_with(n, |buf| ...)</code>", "Messages for the sim (below)", "Reserve, write in place, commit: about a dozen instructions"],
    ["<code>frame::overlay_text(x, y, text, rgb, size)</code>", "Screen text this frame (64 a frame)", "A record in the command array"],
    ["<code>frame::show</code>, <code>hide</code>, <code>float_text</code>", "<a href=\"/docs/visuals/\">Looks</a> and floating text on entities; fire and forget", "A record"],
    ["<code>frame::spawn_effect</code>, <code>prop</code>, <code>remove_prop</code>", "A <a href=\"#effects\">native particle effect and 3D props</a> on this machine only (the cosmetic twins of the sim's commands of the same names)", "A record"],
    ["<code>frame::camera</code>, <code>eye</code>", "This machine's <a href=\"/docs/camera/\">camera</a>, the last call wins; while it is set it replaces the sim module's for this player", "Its stores"],
    ["<code>frame::camera_reset</code>, <code>pointer_lock</code>", "End the camera, grab the pointer", "A record"],
    ["<code>shader::Data::texel / flush</code>, <code>shader::uniform</code>", "The mod's <a href=\"/docs/shader-data/#data\">shader data</a>, written only here, in place; the host copies the dirty texel range after the frame", "A store a texel, the range in about ten stores"],
    ["<code>frame::field</code>, <code>entity_get</code>, <code>status_stacks</code>, <code>status_time_left</code>, <code>query</code>, <code>query_rows</code>, <code>helper</code>", "Reads of the game as this machine has it between steps (the sim's calls of those names, read only)", "A host call (10 to 30 ns): one <code>query_rows</code> beats many <code>entity_get</code>s, and the sim's <code>publish</code> beats both"],
])}
<p>The buffers are fixed: the published buffer 16 KiB, the inbox 8 KiB, 16 messages of 256 bytes, 16 KiB of commands a frame
(<code>FULL</code> past that). The host checks every pointer, length and count in the block each frame; a block that lies about itself
(a length past its buffer, an unknown command) stops the module like a trap. <code>shader_id</code> is the one other import, for setup
(<code>Data::flush(name)</code> calls it once).</p>
<p>What it reads is not what the sim agrees on (another player's machine may be a step ahead), so nothing it reads may
decide anything. Whatever the game should do goes to the sim module as a message. Entity writes, commands, timers, statuses,
damage and spawns stay the sim module's.</p>

<h2 id="effects">Effects, props and messages</h2>
<p>A presentation module can show effects and props on this machine only, and trade messages with the sim module. Both are on
<a href="/docs/presentation-effects/">Presentation: effects and messages</a>.</p>

<h2 id="limits">Limits</h2>
{table(["What", "Limit"], [
    ["Module file / memory", "Wasm: 1 MiB / 8 MiB. Rhai source: 32 KiB"],
    ["Work a frame", "Wasm: 200,000 fuel. Rhai: 5,000 operations. Loading a Wasm module (data segments and a start function): 1,000,000 fuel. Past it, only that module stops"],
    ["Screen text (<code>overlay_text</code>)", "64 a frame (<code>FULL</code> past that); at most 128 bytes each, no control characters, size 4 to 200, finite position; a refused text is skipped"],
    ["Floating text (<code>float_text</code>)", "At most 48 characters, no control characters, not empty; longer text is dropped"],
    ["Effects and props (<code>spawn_effect</code>, <code>prop</code>, <code>remove_prop</code>)", "32 effects and 64 prop calls a frame (<code>FULL</code> past that); sim and presentation props together at most 256; refused like the sim's (see <a href=\"#effects\">above</a>)"],
    ["Camera calls (<code>camera</code>, <code>camera_reset</code>, <code>pointer_lock</code>)", "16 a frame together; past that <code>FULL</code>. The eye stays within the <a href=\"/docs/camera/\">camera's</a> box"],
    ["Messages to the sim (<code>send</code>)", "256 bytes each, 16 a batch; <code>frame::dropped()</code> (Rust) is how many of the last frame's did not fit"],
    ["Messages from the sim (<code>to_present</code>)", "A module's inbox holds 64 unread ones; the oldest are dropped"],
    ["Shader writes", "64 KiB of texels a frame; more are skipped (a Rhai call returns 2)"],
])}

<h2 id="shaders">Shader data has one writer</h2>
<p>Data textures and uniforms are written by the presentation module only. The sim module and Rhai have no <code>shader_*</code>
calls: a texture written from a sim hook arrives a lockstep batch late in co-op, which showed as lag. The manifest's
<code>shaders</code>, the shader hooks and a look's <code>slot</code> work as before; a Rhai mod can declare and read a texture in its
GLSL but cannot fill it. Because only one module writes a texture, there is no ownership to hand over.</p>

<h2 id="example">Example</h2>
<p><code>tools/mod_examples/predict-walk/</code>: a sim module, a presentation module and a shared crate for the movement both must
agree on. The presentation module predicts the player's walk locally and sends it as messages; the sim applies it and publishes
the position, so the camera never snaps. Design notes: <code>docs/dev/research/mod-presentation-layer.md</code>.</p>
<p><code>tools/mod_examples/first-person/</code> (and its twin <code>first-person-rhai</code>, whose presentation module is Rhai): a
Minecraft-style first person. The sim module owns the game state: the blocks (props), road spikes under ground
blocks, cash and each player's camera settings. The presentation module predicts the player's own walk with the sim's own
<code>step</code> and sets the eye, sends the walk as messages, locks the pointer, draws the hotbar, crosshair and what the crosshair
is on, and sets the glass shader's <code>Look</code> uniform to this machine's own view. It also uses <code>prop</code> for the players' bodies (the other
players' where the sim has them, and yours only in the game's own camera: the eye walks ahead of the sim, so a body the sim drew would fill the view when you walk
backward) and a white frame on
the block in sight (<code>prop</code> again; the Rhai twin has no frame, its ray does not fit 5,000 operations) and <code>spawn_effect</code> (dust where a block is
placed, a crate break where one is mined, on the sim's <code>to_present</code> message that every machine gets), both for this machine only.
Clicks and the wheel stay the sim's input events: a presentation module sees keys, not mouse buttons.</p>
""")

page("presentation-rhai", "Scripting", "Presentation in Rhai",
     "A presentation module written as Rhai source instead of Wasm: its functions, what differs, and its limits.",
     f"""
<p class="lead">The Rhai form of a <a href="/docs/presentation/">presentation module</a>, for small things without a second Rust build.</p>

<h2 id="rhai">Rhai instead of Wasm</h2>
<p>The presentation module may be Rhai source (a <code>.rhai</code> file defining <code>on_frame(dt)</code>) instead of a Wasm file:
<code>present="present.rhai"</code>. Use it for small things, such as text, a few texels or a camera nudge, without a second Rust build.
It has its own Rhai engine with only the presentation calls, so the sim module's calls (<code>set</code>, <code>damage</code>, <code>apply</code>, ...) do not exist
in it. <code>this</code> keeps its state between frames.</p>
{code(PRESENT_RHAI, "rhai")}
{table(["Rust", "Rhai"], [
    ["<code>frame::dt / time / ...</code>, <code>key_held(code)</code>", "<code>frame(field)</code> (the number of the field, 0 = dt), <code>key_held(code)</code>"],
    ["<code>entity_get</code>, <code>status_*</code>, <code>query</code>, <code>helper</code>", "<code>get</code>, <code>status</code>, <code>query</code> and the helpers (<code>players()</code>, <code>query_bloons_near</code>, ...) as in the sim's Rhai"],
    ["<code>show</code>, <code>hide</code>, <code>float_text</code>, <code>camera</code>, <code>camera_reset</code>, <code>pointer_lock</code>, <code>eye</code>", "The same names; <code>camera(x, y, z, yaw, pitch, fov, look)</code> takes <code>()</code> for a yaw or pitch to keep"],
    ["<code>overlay_text</code>", "<code>overlay_text(x, y, text, rgb, size)</code>"],
    ["<code>frame::spawn_effect(pos, fx, scale)</code>, <code>frame::prop(id, asset, pos).rot().scale().anim().visible().send()</code>, <code>frame::remove_prop(id)</code>", "<code>spawn_effect(x, z, fx, scale)</code>, <code>prop(id, asset, x, y, z, rot, scale, anim, visible)</code>, <code>remove_prop(id)</code>"],
    ["<code>shader::Data::texel</code>, <code>bytes_mut</code>, <code>flush</code>, <code>shader::uniform</code> (the one raw import is <code>shader_id</code>)", "<code>shader_texel(name, index, r, g, b, a)</code>, <code>shader_texels(name, first, blob)</code>, <code>shader_uniform(name, x, y, z, w)</code> by declared name (they mark the texels for upload)"],
    ["<code>frame::send</code>, <code>frame::recv</code>, <code>frame::published</code>", "<code>send(blob)</code>, <code>recv()</code>, <code>published()</code>: a blob, or <code>()</code> if there is none"],
])}
<p>Each call returns 0 when done, 2 when refused and 3 when full, like the Rust ones. <code>frame(field)</code> takes the field's number:
0 <code>dt</code>, 1 <code>time</code> (this machine's clock), 2 look yaw, 3 look pitch, 4 the player's co-op slot, 5 the tick of the last
<code>publish</code>, 6 steps a second, 7 and 8 the screen's width and height. A field with no value (no look, nothing published) and any number outside 0 to 8
read as NaN. <code>overlay_text</code> is refused (2) unless the position and size are finite, the size is 4 to 200, and the text is at most 128 bytes with no control characters.
There is no <code>frame::dropped()</code> in Rhai. It is about 8 to 10 times slower than Wasm, still a fraction of a percent of a frame:
a 33-call frame took about 9 microseconds against a 16.7 millisecond frame. The budget is <strong>5,000 operations a frame</strong>
(reads of entities count more); past it the module stops, as a Wasm one does. 32 KiB of source at most.</p>
""")

page("presentation-effects", "Scripting", "Presentation: effects and messages",
     "Effects and props only this player sees, and messages between a script's presentation module and its sim module.",
     f"""
<p class="lead">Two things a <a href="/docs/presentation/">presentation module</a> does beside drawing text and moving the camera.</p>

<h2 id="effects">Effects and props, this machine only</h2>
<p>The sim's <code>spawn_effect</code>, <code>prop</code> and <code>remove_prop</code> (<a href="/docs/visuals/#effects">Visuals</a>) change the game and happen for every
player a batch late. A presentation module has the same three, for what only this player should see (a placement puff where a block
goes, a frame on the block the crosshair is on): they play or draw on this machine at once and are never in the checksum, a snapshot or
<code>game.place_fx</code>.</p>
{table(["Rust", "Rhai", "Does"], [
    ["<code>frame::spawn_effect([x, z], fx, scale)</code>", "<code>spawn_effect(x, z, fx, scale)</code>", "Plays the native particle effect <code>fx</code> (an existing effect's name, 1 to 96 bytes) on the ground at <code>x, z</code>, scale 0.01 to 20. One-shot: it plays once, here"],
    ["<code>frame::prop(id, asset, [x, y, z])</code> then <code>.rot(deg)</code>, <code>.scale(s)</code>, <code>.anim(name)</code>, <code>.visible(b)</code> and <code>.send()</code>", "<code>prop(id, asset, x, y, z, rot, scale, anim, visible)</code>", "Places or moves this module's own 3D prop <code>id</code> (1 to 64 bytes of letters, digits and <code>._-:</code>). <code>asset</code> must be a mod model (<code>mod:my-mod/frame</code>, <a href=\"/docs/models/\">Models</a>); position within 2000, scale 0 to 50. It stays until removed"],
    ["<code>frame::remove_prop(id)</code>", "<code>remove_prop(id)</code>", "Removes it"],
])}
<p>A presentation module's props are its own: <code>sel</code> here and <code>sel</code> in the sim module are two props and never collide. They are removed when the module
stops (it is unloaded, or it trapped). The sim's props and these share one cap of <strong>256</strong>; a new prop past it is dropped (an existing one can still be moved).
A frame takes at most 64 prop calls and 32 effects (a Rhai call past that returns 3, <code>FULL</code>); a call that breaks a rule (an asset that is not a mod model,
a bad id, a non-finite number, a scale out of range, an empty effect name) is refused with 2 and skipped, as the sim's would be refused. Only
the effect's ground position is used: an effect at a height is not available.</p>

<h2 id="messages">Messages between the two modules</h2>
<p>There is no direct call. Both directions wait for a step, and in co-op for the players' input to reconcile.</p>
{table(["Direction", "Call", "Arrives"], [
    ["Presentation to sim", "<code>frame::send(bytes)</code>: at most 256 bytes, 16 per batch (<code>FULL</code> past that, counted as dropped)", "With this player's next input batch: every player's sim module gets it in <code>on_message</code> (<a href='/docs/scripts/#hooks'>the hook</a>), in order, at the same step (<code>present::message(&amp;mut buf)</code>, the sender <code>input::player()</code>). Untrusted bytes: check everything"],
    ["Sim to presentation", "<code>present::publish(bytes)</code> (Rhai sim: <code>publish(blob)</code>): the latest buffer, at most 16 KiB", "Read with <code>frame::published</code> on a frame after the step"],
    ["Sim to presentation", "<code>present::to_present(bytes)</code> (Rhai sim: <code>to_present(blob)</code>): a queue, 1 KiB each, 16 per hook call, the last 256 kept", "Read with <code>frame::recv</code> on a frame after the step that made it, never inside it"],
])}
{code(PRESENT_SIM_RS, "rust")}
""")


page("shaders", "Scripting", "Shaders",
     "Change how the game world is drawn with a small GLSL function. Never the UI, never the game itself.",
     f"""
<p>A shader mod gives the game a GLSL function. The game keeps its own shader programs and calls your function
where they produce a pixel's colour: <code>stock</code> is what the game would draw, and you return what to draw instead.
Shaders are presentation only. They never change the game, its co-op checksum, saves or replays, and they need no script.</p>

<h2 id="manifest">The manifest</h2>
{code('''mod = Mod("sprite-tint", "Sprite Tint", api_version=2)
mod.shader_hook("sprites", "shaders/tint.glsl",
                about="Tints the game's sprites warm and darkens them towards the edges of the map.")''', "python")}
{code('''"shaders": {
  "about": "Tints the game's sprites warm and darkens them towards the edges of the map.",
  "targets": { "sprites": { "fragment": "shaders/tint.glsl" } }
}''', "json")}
{code(SHADER_GLSL, "glsl")}
{table(["Setting", "Rules"], [
    ["<code>targets</code>", "<code>sprites</code>, <code>particles</code>, <code>map</code>, <code>models</code> or <code>post</code>, each <code>{\"fragment\": file}</code>. Mods supply fragment hooks only: a <code>\"vertex\"</code> entry is refused and the mod doesn't load"],
    ["files", "<code>&lt;folder&gt;/&lt;file&gt;.glsl</code> under <code>assets/</code>, UTF-8. At most 16 KiB per hook, 64 KiB in all. They count in the mod's 10 MiB and travel to co-op players with the rest of <code>assets/</code>"],
    ["<code>about</code>", "One line, at most 200 characters: what the shaders do"],
])}
<p>A bad <code>shaders</code> entry, a missing file or one over its size stops the mod loading. The mod's folder is named after its ID.</p>

<h2 id="targets">Targets</h2>
<p>A target is a <em>role</em> in the game's 3D world pass, such as bloons, towers, the map or the whole frame. Each has its own
function to write and its own inputs: <a href="/docs/shader-targets/">Shader targets</a> lists them all, with a sample for each.</p>

<h2 id="rules">GLSL rules</h2>
<p>Write GLSL ES 1.00 functions, the dialect every platform the game runs on compiles. The game adds
<code>#version</code> and precision itself, and checks every file when a match loads. It refuses:</p>
<ul>
  <li><code>#version</code>, <code>#extension</code>, <code>#include</code>, <code>#pragma</code>, <code>#line</code>
  (<code>#define</code>, <code>#if</code>, <code>#ifdef</code>, <code>#else</code>, <code>#endif</code> work; macros are expanded before the check)</li>
  <li><code>uniform</code>, <code>attribute</code> and <code>varying</code> declarations; <code>while</code> and <code>do</code> loops</li>
  <li><code>texture2DLod</code>, <code>texture2DProj</code>, <code>dFdx</code>, <code>dFdy</code>, <code>fwidth</code></li>
  <li><code>gl_</code> names other than <code>gl_FragCoord</code>, <code>gl_FrontFacing</code>, <code>gl_PointCoord</code>; names starting with <code>_</code></li>
  <li><code>rtd6_</code> names you declare (other than <code>rtd6_fragment</code>) or that your target doesn't have</li>
  <li><code>for</code> loops other than <code>for (int i = A; i &lt; B; i++)</code> with constant bounds: at most 64 iterations,
  256 for loops inside loops, the index not changed inside</li>
  <li>more than 64 texture lookups (a loop body counts once per iteration)</li>
</ul>

<h2 id="switches">On with the mod; the player can turn them off</h2>
<p>A mod's shaders draw while the mod is on. Its list entry carries a <em>Shaders</em> tag (<em>Shaders off</em> when they are off), and its
page in the Mods screen has a <strong>Use its shaders</strong> switch: the player's own choice, kept for the mod across new versions.
That switch is the only control. In co-op each player decides for themselves;
one who turned them off sees the game's own shaders.</p>

<h2 id="errors">When a shader fails</h2>
<p>If the check or the graphics driver's compiler refuses a hook, that target draws the game's own shader and the match
carries on. The reason is in the log, in a message at the top of the screen when the match starts, as a red line on the mod's
list entry, and on its page under <strong>Shader problem</strong> (the source rules are checked there before any match too):</p>
{code(SHADER_ERRORS, "")}
<p>Driver messages count lines in your file. If two enabled mods change the same target, the first in load order keeps it
and the other gets a message. Other co-op players may see something different (their GPU, or a shader failing there).</p>

<h2 id="data">Script data and the clock</h2>
<p>Scripts pass numbers to the shaders through small data textures and uniforms the manifest declares, and every shader can read
the game tick. Both are on <a href="/docs/shader-data/">Shader data</a>, with the Status Glow example.</p>

<h2 id="slow">Too slow: the stall dialog</h2>
<p>If 15 frames in a row take over 200 ms, mostly waiting for the graphics card, while a mod shader draws, that mod's
<strong>Use its shaders</strong> switch is turned off at once (the match goes on with the other mods' shaders, no restart) and a dialog
names it: <strong>Disable all mod shaders</strong> (every mod's switch off) or <strong>Keep playing</strong>. If the game stops responding
altogether, the next launch turns every mod's shaders off and says which mod was drawing; the player turns them back on one mod at a
time on its page.</p>

<h2 id="example">Example</h2>
<p><a href="{GH}/tree/main/tools/mod_examples/sprite-tint">Sprite Tint</a> is the mod above: bloons, projectiles and effects
look warmer and darker towards the map's edges.</p>
<p><a href="{GH}/tree/main/tools/mod_examples/world-look">World Look</a> uses the other targets: an evening grade on the map and models,
warmer effects, and a vignette on the world view.</p>

""")

page("shader-targets", "Scripting", "Shader targets",
     "Every target a shader mod can hook, the function to write for it, what it is given, and a sample for each.",
     f"""
<p class="lead">The targets a <a href="/docs/shaders/">shader mod</a> can name in its manifest.</p>

<h2 id="targets">Targets</h2>
<p>A target is a <em>role</em> in the game's 3D world pass: every draw path of it (streamed and cached map, CPU-posed and instanced
models, every particle blend) gets your hook, so one object never looks different by path. Your function only changes the colour
of pixels the game already draws with that role; it can't move or add geometry, and it can't change the blending or depth
of the draw (the table below). One mod per target: the first enabled mod in load order keeps it.</p>
{table(["Target", "Draws", "Blending", "Depth", "Defines"], [
    ["<a href='#t-sprites'><code>sprites</code></a>", "Bloons, projectile sprites, pops, beams, the map's transparent parts", "Alpha (smooth transparency), or additive with <code>RTD6_ADDITIVE</code> 1", "Tested, not written", "<code>RTD6_ADDITIVE</code>"],
    ["<a href='#t-particles'><code>particles</code></a>", "Particle effects: particles, trails, their sprites and mesh parts", "Alpha, additive or premultiplied (<code>RTD6_BLEND</code>)", "Tested; written only by mesh parts", "<code>RTD6_BLEND</code>, <code>RTD6_PARTICLE_ADD</code>, <code>RTD6_PARTICLE_MESH</code>"],
    ["<a href='#t-map'><code>map</code></a>", "The map's solid parts and props", "None: opaque, alpha is ignored (cut-outs with <code>discard</code>)", "Tested and written", "none"],
    ["<a href='#t-models'><code>models</code></a>", "Towers, heroes, MOAB-class bloons", "None: opaque, alpha is ignored", "Tested and written", "none"],
    ["<a href='#t-post'><code>post</code></a>", "The finished world view, once per frame", "None: opaque, alpha is ignored", "None (a flat copy to the screen)", "none"],
])}
{note("Never changed by any target: the HUD, all text, every menu and the Mods screen, the mod overlay (icons, bars, floating text), the 3D worlds behind the menus (they always draw stock), model outlines, the map's backdrop gradient, everything the game draws with its own translated effect shaders (water, waterfalls, god rays and some effect parts), and projectile models drawn as 3D meshes.", "warn")}

<h3 id="inputs">Inputs</h3>
<p>Every hook is <code>vec4 rtd6_fragment(vec4 stock)</code>: <code>stock</code> is the colour the game would draw at that pixel,
and you return what to draw instead. A hook may also use:</p>
{table(["Input", "What it is", "sprites", "particles", "map", "models", "post"], [
    ["<code>Texture</code>", "The draw's texture (sampler2D), for your own <code>texture2D</code> lookups. In <code>post</code> it is the world view", "yes", "yes", "yes", "yes", "yes"],
    ["<code>rtd6_uv</code>", "The pixel's texture coordinate (vec2). In <code>post</code>: its place in the world view, 0–1", "yes", "yes", "yes", "yes", "yes"],
    ["<code>rtd6_color</code>", "The vertex colour (vec4), already part of <code>stock</code>. For sprites: tint, fade and a mod's tint", "yes", "yes", "yes", "yes", "no"],
    ["<code>rtd6_world</code>", "The pixel's place on the map (vec3: x, height, z; the map is about 300 × 235 around 0, 0)", "yes", "yes", "yes", "no", "no"],
    ["<code>rtd6_slot</code>", "The data-texture slot this bloon's look gave it, from the mod that owns the <code>sprites</code> hook (float, -1 none)", "yes", "no", "no", "no", "no"],
    ["<code>rtd6_kind</code>", "1 for a bloon whose look set a slot, else 0 (float)", "yes", "no", "no", "no", "no"],
    ["<code>rtd6_tint</code>", "The effect material's tint colour (vec4, the <code>Tint</code> uniform)", "no", "yes", "no", "no", "no"],
    ["<code>rtd6_normal</code>", "The model vertex's normal (vec3), as the mesh carries it", "no", "no", "no", "yes", "no"],
    ["<code>rtd6_texel</code>", "1 / the world view's size in pixels (vec2), for neighbouring lookups", "no", "no", "no", "no", "yes"],
])}
<p>In every target: the clock (<code>rtd6_clock</code>, <code>rtd6_tick()</code>, <code>rtd6_phase(period)</code>, <code>rtd6_real</code>,
<a href="/docs/shader-data/#clock">Shader data</a>), <code>rtd6_screen</code> (pixels), <code>gl_FragCoord</code>, <code>gl_FrontFacing</code>, <code>gl_PointCoord</code>,
the unpack helpers <code>rtd6_byte</code>, <code>rtd6_u16</code>, <code>rtd6_unorm16</code>, <code>rtd6_s8</code>, <code>rtd6_hsv</code>, and your mod's
own <a href="/docs/shader-data/#data">uniforms and data textures</a> by the names the manifest declares (<code>Glow</code>, <code>glow_at(ij)</code>,
<code>glow_slot(i)</code>, <code>glow_uv(uv)</code>; the engine's storage behind them can't be named). <code>RTD6_API</code> is 1: test it with
<code>#if RTD6_API &gt;= 2</code> when later inputs arrive. Any <code>rtd6_</code> name a target doesn't have is refused with the reason.</p>

<h3 id="t-sprites"><code>sprites</code>: bloons, projectiles, pops, beams</h3>
<ul>
  <li><strong>Draws:</strong> bloon sprites and their overlays (glue, ice, bleed, Trophy Store decals); projectiles drawn as sprites,
  including orbiting glaives; pop sprites; beams and glows (additive); the mortar target marker; the map's parts that have a
  transparent standard material (alpha or additive).</li>
  <li><strong>Doesn't draw:</strong> towers, heroes and MOAB-class 3D models (<code>models</code>), particle effects (<code>particles</code>),
  the map's solid parts (<code>map</code>), and water, waterfalls and other parts drawn with the game's own translated shaders.</li>
  <li><strong>Blending:</strong> alpha blended, so the alpha you return gives smooth transparency (0 hides the pixel). With
  <code>RTD6_ADDITIVE</code> 1 (glows, beams, additive map parts) your colour is added to what's behind, scaled by its alpha.</li>
  <li><strong>Depth:</strong> tested against what's already drawn (the map hides sprites under tunnels), never written.</li>
  <li><strong>Slots:</strong> <code>rtd6_slot</code> / <code>rtd6_kind</code> are set only on bloons (drawn as billboards) whose look from
  your own mod's script gave a <code>slot</code> (<a href="/docs/shader-data/#data">Shader data</a>); everything else reads -1 / 0.</li>
</ul>
{code(SHADER_SAMPLES["sprites"], "glsl")}

<h3 id="t-particles"><code>particles</code>: particle effects</h3>
<ul>
  <li><strong>Draws:</strong> every effect the particle player draws with its particle material: particles (billboard, stretched,
  horizontal, mesh), trails, and the effect's own sprites and mesh parts, for example the map's falling leaves.</li>
  <li><strong>Doesn't draw:</strong> effect parts drawn with the game's translated shaders, and sprites drawn outside particle effects
  (<code>sprites</code>).</li>
  <li><strong>Blending</strong> follows the effect's material: <code>RTD6_BLEND</code> 0 alpha, 1 additive (your colour is added, scaled by its
  alpha), 2 premultiplied (colour already multiplied by alpha: scale rgb and alpha together to fade).
  <code>RTD6_PARTICLE_ADD</code> 1: the material adds the particle colour to its texture × tint (Unity's additive colour mode).
  <code>RTD6_PARTICLE_MESH</code> 1: an effect's mesh part (always alpha blended).</li>
  <li><strong>Depth:</strong> tested; mesh parts also write it, nothing else does.</li>
</ul>
{code(SHADER_SAMPLES["particles"], "glsl")}

<h3 id="t-map"><code>map</code>: the map's solid parts</h3>
<ul>
  <li><strong>Draws:</strong> the ground, scenery and props drawn with the standard opaque material, whether streamed or from the
  cached map (while a <code>map</code> hook is on the cached map streams, which costs a little).</li>
  <li><strong>Doesn't draw:</strong> transparent map parts (<code>sprites</code>), water, waterfalls, god rays and other parts drawn with
  the game's translated shaders, and the backdrop gradient.</li>
  <li><strong>Blending:</strong> none. The draw is opaque, so the alpha you return is ignored: you can't make the map see-through,
  only cut holes with <code>discard</code> (the pixel then shows whatever is behind it).</li>
  <li><strong>Depth:</strong> tested and written: sprites behind the map stay hidden.</li>
</ul>
{code(SHADER_SAMPLES["map"], "glsl")}

<h3 id="t-models"><code>models</code>: towers, heroes, MOAB-class bloons</h3>
<ul>
  <li><strong>Draws:</strong> the 3D models of towers, heroes and MOAB-class bloons, on both draw paths (while a <code>models</code> hook
  is on, instanced models are posed on the CPU, which costs a little).</li>
  <li><strong>Doesn't draw:</strong> outlines, model parts drawn with the game's translated shaders, and projectile models.</li>
  <li><strong>Blending:</strong> none; <code>stock</code>'s alpha is 1 and the alpha you return is ignored (<code>discard</code> cuts holes).</li>
  <li><strong>Depth:</strong> tested and written, with each part's face culling unchanged.</li>
</ul>
{code(SHADER_SAMPLES["models"], "glsl")}

<h3 id="t-post"><code>post</code>: the finished world view</h3>
<ul>
  <li><strong>Draws:</strong> one copy of the whole finished 3D world view (everything above, after it's drawn) to its place on the
  screen, once per frame. <code>Texture</code> is that view; read neighbouring pixels with <code>rtd6_uv ± rtd6_texel</code>.</li>
  <li><strong>Doesn't draw:</strong> anything drawn after the world: the mod overlay, the HUD, text and menus are never post-processed.</li>
  <li><strong>Blending:</strong> none: the copy replaces what's on screen, and the alpha you return is ignored.</li>
  <li><strong>Depth:</strong> none. While a <code>post</code> hook is on, the world is drawn offscreen first, without MSAA.</li>
</ul>
{code(SHADER_SAMPLES["post"], "glsl")}
""")

page("shader-data", "Scripting", "Shader data",
     "Data textures, uniforms and slots a script fills for its shaders, the shader clock, and the Status Glow example.",
     f"""
<p class="lead">How a script hands numbers to its <a href="/docs/shaders/">shaders</a>, and the clock every shader can read.</p>

<h2 id="data">Script data: data textures, uniforms and slots</h2>
<p>Scripts pass numbers to the shaders through small textures and uniforms the manifest declares:</p>
{code(GLOW_MANIFEST, "json")}
{table(["Declared", "Rules", "In the hooks"], [
    ["<code>data</code>", "At most 4, RGBA8, each side 1–1024, 4096 texels (16 KiB) in all; <code>filter</code> <code>nearest</code> or <code>linear</code>", "<code>glow_at(vec2 ij)</code>, <code>glow_slot(float i)</code> (row-major), <code>glow_uv(vec2 uv)</code>"],
    ["<code>uniforms</code>", "At most 8 vec4s, zero at start", "By name: <code>Glow.rgb</code>"],
])}
<p>Unpack helpers: <code>rtd6_byte</code>, <code>rtd6_u16(vec2)</code>, <code>rtd6_unorm16(vec2)</code>, <code>rtd6_s8</code>, <code>rtd6_hsv(vec3)</code>.</p>
<p><strong>Only the script's <a href="/docs/presentation/">presentation module</a> writes them</strong> (API 2; Wasm or Rhai source). Neither the sim module
nor a Rhai sim script has shader calls: a texture written from a sim hook would arrive a lockstep batch late in co-op. In the presentation module:</p>
{table(["Rust (<code>shader::</code>)", "Rhai presentation module", "Does"], [
    ["<code>Data::texel(i, [r, g, b, a])</code>", "<code>shader_texel(name, i, r, g, b, a)</code>", "Writes one texel to the staging copy"],
    ["<code>Data::bytes_mut()</code>", "<code>shader_texels(name, first, blob)</code> (RGBA bytes from texel <code>first</code>)", "Writes bytes (all marked)"],
    ["<code>Data::flush(\"glow\")</code>", "(each Rhai write marks its own texels)", "Writes what changed and marks it for upload on the next rendered frame"],
    ["<code>uniform(\"Glow\", [x, y, z, w])</code>", "<code>shader_uniform(name, x, y, z, w)</code>", "Sets a uniform"],
])}
<ul>
  <li>A write only stages bytes and marks the texels; marks merge into one range uploaded once per frame.
  In Rust, <code>Data::flush</code> and <code>shader::uniform</code> return 0 (done) or 2 (refused: not a data texture or uniform of this mod); <code>Data::texel</code> and
  <code>bytes_mut</code> return nothing, and an unknown name, out-of-range or non-finite entry, or more than 64 KiB written in one frame is skipped silently.
  The Rhai calls return 0 or 2 for the same reasons.</li>
  <li>Presentation only: the data never reaches the game, its co-op checksum or saves, and starts zeroed on every match load.</li>
  <li><strong>Slots</strong> (<code>sprites</code>): <code>show(r, #{{slot: i, seconds: 0.2}})</code> / <code>Look::new().slot(i)</code> puts a bloon's
  texel index on its vertices; the hook reads <code>rtd6_slot</code> (-1 none) and <code>rtd6_kind</code> (1 bloon).
  Use the presentation module's <code>frame::show</code> (as the Status Glow example does): a sim <code>show</code> lands in a lockstep batch
  after the texels the presentation module has written, so the slot can point at stale data for a moment. Floating text (<code>float_text</code>) is at most 48 characters, from either.</li>
</ul>

<h2 id="clock">The shader clock</h2>
{table(["Name", "Value"], [
    ["<code>rtd6_clock</code>", "x: tick mod 1800, y: tick div 1800, z: the fraction of the next tick, w: game speed (0 paused)"],
    ["<code>rtd6_tick()</code>, <code>rtd6_phase(period)</code>", "The tick; 0–1 through a period of ticks, without losing precision"],
    ["<code>rtd6_real</code>", "Seconds since the match loaded, mod 1800 (runs while paused)"],
    ["<code>rtd6_screen</code>", "Width, height, 1 / width, 1 / height in pixels"],
])}
<p>Animations on the tick stop while paused and speed up on fast forward. Nothing reads the clock back.</p>

<h2 id="glow">Example: status glow</h2>
<p><a href="{GH}/tree/main/tools/mod_examples/status-glow">Status Glow</a>: tower hits poison bloons, and poisoned bloons glow,
pulsing faster with more stacks. The sim module only poisons; the presentation module (the only place shader
data is written) reads the poisoned bloons every frame and fills the data texture, the uniform and the looks' slots.</p>
{code(GLOW_GLSL, "glsl")}
<div data-doc-lang="wasm">
{code(GLOW_SIM, "rust")}
{code(GLOW_PRESENT, "rust")}
</div>
<p data-doc-lang="rhai">This example is written in Rust (see the Rust + Wasm variant of these docs). The same pairing works with a Rhai sim script: it poisons,
and a Rhai presentation module fills the data with <code>shader_texel</code> and <code>shader_uniform</code>.</p>
""")

page("coop", "Playing", "Co-op",
     "Sharing a mod set in a private room.",
     f"""
<p>In Co-op, choose <strong>Create Match (Mods)</strong>, tick the mods for the match and press <strong>Continue</strong>, then pick the map. Players who join see the list and choose <strong>Download</strong> to play with them (a copy is kept in their mods folder, disabled) or <strong>Leave</strong>.</p>
<ul>
  <li>The host sends hash-checked manifests over the encrypted peer-to-peer connection, even to players who don't have those mods installed.</li>
  <li>Event scripts (Rhai and Wasm), models and icons travel too, and both API versions are accepted. Python build scripts and native code are never sent or run.</li>
  <li>A downloaded copy goes in the player's mods folder, left disabled.</li>
  <li>If every mod in the set is on the reviewed list built into the client (<code>mods/trusted.json</code>, exact versions only), players get it without being asked.</li>
  <li>The set is fixed when the room opens; there's no mods menu in the lobby.</li>
  <li>The normal load barrier checks the compiled starting state.</li>
  <li>All players need the same client build and base game data.</li>
</ul>
{table(["Limit", "Value"], [
    ["Mods per room", "16"],
    ["Manifest text, all mods together (Rhai source included)", "24 KiB (40 KiB encoded)"],
    ["Files in <code>assets/</code> (art, icons, Wasm modules) and pictures, all mods together", "128 files, 32 MiB"],
    ["One mod, manifest plus all its files", "under 10 MiB"],
])}
<p>Official-server interoperability isn't implemented. Use a private RustTD6 room.</p>
""")

page("sharing", "Playing", "Sharing a mod",
     "Pack a mod so someone else can install it, and what never to include.",
     f"""
<h2 id="send">What to send</h2>
<p>Zip your mod's folder. A data or Rhai mod only needs <code>mod.json</code>. A mod is at most 10 MiB in all: the manifest plus everything it ships (its <code>assets/</code> files, models, sounds, Wasm modules, icon and gallery). The online catalogue, the Mods menu and co-op rooms all refuse a mod of 10 MiB or more.</p>
{table(["File", "Needed?"], [
    ["<code>mod.json</code>", "Yes. The built manifest is the mod; Rhai scripts are embedded in it."],
    ["<code>icon.png</code>", "Optional artwork for the Mods menu"],
    ["<code>assets/</code>", "If the mod uses <a href='/docs/models/'>custom models</a>, <a href='/docs/wasm/'>Wasm scripts</a> or <a href='/docs/visuals/#icons'>icons</a>"],
    ["<code>mod.py</code>, <code>.rhai</code> files, Rust source", "Optional. Include them if you want others to edit and rebuild it."],
])}

<h2 id="install">Installing someone else's mod</h2>
<ol class="flow">
  <li>In RustTD6, open <strong>Mods</strong> and press <strong>Open Mods Folder</strong>.</li>
  <li>Unzip the mod so its folder, with <code>mod.json</code> inside, sits in <code>mods/</code>.</li>
  <li>Press <strong>Reload Mods</strong>, switch it on and start a new game.</li>
</ol>

<h2 id="versions">Updates</h2>
<p>Raise the version when you change a mod, for example <code>Mod("round-bonus", "Round Bonus", version="1.1.0")</code>,
rebuild, and send the new folder. Players replace the old folder and press Reload Mods. Keep the same mod ID, or it
installs as a separate mod.</p>

<h2 id="coop">Playing it together</h2>
<p>To play a mod with friends, the host doesn't need to send files by hand: a private co-op room shares its mods,
scripts and art with everyone who joins. See <a href="/docs/coop/">Co-op</a>.</p>

{note("Never include files extracted from BTD6 (textures, models, sounds or data from your install), and never include DLLs. Mods are original work plus edits to the player's own copy of the game.", "warn")}
""")

# ---------------------------------------------------------------- Reference

page("cheat-sheet", "Reference", "Cheat sheet",
     "Every SDK call, script hook and command on one page.",
     f"""
<h2 id="mod">Mod</h2>
{versioned(["Call", "Does"], [
    ["<code>Mod(id, name, version=\"1.0.0\", description=\"\", api_version=1)</code>", "Starts the mod. IDs are lowercase letters, digits, <code>.</code>, <code>_</code> and <code>-</code>."],
    ["<code>mod.tower(name, base=\"DartMonkey\", **stats)</code>", "Clones a tower; returns a tower handle"],
    ["<code>mod.existing_tower(id)</code>", "A handle on a game tower, without cloning it"],
    ["<code>mod.bloon(name, base=\"Red\", **fields)</code>", "Clones a bloon"],
    ["<code>mod.mode(name, base=\"Medium\", **fields)</code>", "Adds a custom mode"],
    ["<code>mod.all_modes(**fields)</code>", "Changes every mode"],
    ["<code>mod.projectile(name, base_tower=, base_tier=, **fields)</code>", "A projectile template to give towers"],
    ["<code>mod.script(name, source | file=, tick_interval=60, present=None)</code>", "Embeds an event script; <code>present=</code> (API 2) is its <a href='/docs/presentation/'>presentation module</a>"],
    ["@wasm <code>mod.wasm_script(name, file=, tick_interval=60, present=None)</code>", "Adds a <a href='/docs/wasm/'>Wasm script</a>; <code>present=</code> is its <a href='/docs/presentation/'>presentation module</a> (<code>.wasm</code>, or <code>.rhai</code> source)"],
    ["<code>mod.status(id, on=, duration=, …)</code>, <code>mod.icon_file(rel)</code>", "<a href='/docs/statuses/'>Statuses</a> and icons"],
    ["<code>mod.spawn_template(name, from_, **overrides)</code>", "A <a href='/docs/projectiles/'>projectile template</a> scripts spawn"],
    ["<code>mod.input(claim_keys=, claim_mouse=, mouse_move=False)</code>", "<a href='/docs/input/#claims'>Claims keys and buttons</a>"],
    ["<code>mod.shader_hook(target, fragment, about=None)</code>", "A <a href='/docs/shaders/'>GLSL fragment hook</a>"],
    ["<code>mod.shader_data(name, width, height=1, filter=None)</code>, <code>mod.shader_uniform(name)</code>", "A <a href='/docs/shader-data/#data'>data texture</a> and a vec4 uniform the presentation module writes"],
    ["<code>mod.text({key: text})</code>", "Adds or overrides text keys"],
    ["<code>mod.asset_png(rel)</code>", "Reference to a PNG under <code>assets/</code> (<code>mod:&lt;id&gt;/&lt;rel&gt;</code>)"],
    ["<code>mod.menu(page, path, text=, visible=)</code>", "Changes a menu node's text or visibility"],
    ["<code>mod.map(id, name, difficulty, model, data)</code>", "Registers a playable map (<a href='/docs/content/#map'>docs</a>)"],
    ["<code>mod.set</code> / <code>insert</code> / <code>remove</code> / <code>copy</code>", "Raw edits by JSON Pointer path"],
], ('mod.status', 'wasm_script', 'spawn_template', 'mod.input', 'shader_'))}

<h2 id="tower">Tower handle</h2>
{versioned(["Call", "Does"], [
    ["<code>.stats(**fields)</code>", "Sets tower fields such as <code>cost</code> or <code>range</code>"],
    ["<code>.weapon(tier=\"000\", attack=0, weapon=0, **fields)</code>", "Sets weapon fields such as <code>rate</code>"],
    ["<code>.projectile(template=None, tier=\"000\", **fields)</code>", "Sets projectile fields such as <code>damage</code>, <code>pierce</code>"],
    ["<code>.upgrade(path, tier, cost=, stats=, weapon=, projectile=, model=)</code>", "Edits an upgrade (paths 0-2, tiers 1-9)"],
    ["<code>.shop(before= | after= | index=, visible=, category=)</code>", "Moves, hides or recategorises it in the shop"],
    ["<code>.model(asset, tiers=None)</code>", "Uses a baked custom model"],
    ["<code>.ability(tiers=, name=, cooldown=30.0, custom_tag=None, icon=None, upgrade=None, between_rounds=False, ready=False)</code>", "Adds an ability entry to each tier key in <code>tiers</code> (<code>['040', '050']</code>)"],
], ())}

<h2 id="hooks">Script hooks</h2>
<p data-doc-lang="rhai">In Rhai a hook is a function that takes <code>ctx</code>: <code>fn on_hit(ctx) {{ … }}</code>.</p>
<p data-doc-lang="wasm">In Rust a hook is an exported function with no arguments: <code>#[unsafe(no_mangle)] pub extern "C" fn on_hit() {{ … }}</code>.
Read the match with <code>ctx::…</code> and <code>num</code>, and decide with <code>decide::…</code>
(<a href="/docs/wasm/#read">the full list</a>).</p>
{table(["Hooks", "API"], [
    ["<code>on_new_game</code>, <code>on_round_start</code>, <code>on_round_end</code>, <code>on_tower_placed</code>, <code>on_tower_sold</code>, <code>on_towers_changed</code>, <code>on_pop</code>, <code>on_tick</code>, <code>on_query</code> (<a href='/docs/scripts/#hooks'>details</a>)", "1"],
    ["<code>before_damage</code>, <code>before_fire</code>, <code>before_place</code>, <code>before_sell</code>, <code>before_upgrade</code> (<a href='/docs/entities/#intercept'>details</a>)", "1"],
    ["<code>on_hit</code>, <code>before_leak</code>, <code>on_bloon_spawn</code>, <code>on_bloon_layer</code>, <code>on_bloon_gone</code>, <code>on_projectile_spawn</code>, <code>on_projectile_end</code>, <code>on_timer</code>, <code>on_status_tick</code>, <code>on_status_end</code> (<a href='/docs/events/'>details</a>)", "2"],
    ["<code>on_key</code>, <code>on_mouse</code> (<a href='/docs/input/'>details</a>)", "2"],
])}

<h2 id="commands">Script commands</h2>
<p data-doc-lang="wasm">Send each with its builder: <code>cmd::popup(title, body).player(1).send()</code>.</p>
{versioned(["Command", "Does"], [
    ["<code>cash</code>", "Adds cash (negative subtracts)"],
    ["<code>lives</code>", "Sets lives"],
    ["<code>spawn</code>", "Sends bloons"],
    ["<code>clear_bloons</code>", "Removes every bloon"],
    ["<code>reset_cooldowns</code>", "Readies every ability"],
    ["<code>popup</code>", "Shows a message"],
    ["<code>ui</code> / <code>remove_ui</code>", "Opens or closes a <a href='/docs/ui/'>custom panel</a>"],
    ["<code>inspect</code>", "Asks for live <a href='/docs/entities/'>entity</a> data"],
    ["<code>entity_patch</code> / <code>damage_bloon</code>", "Edits a live tower, bloon or projectile"],
    ["<code>listen</code>", "Turns a behaviour interceptor on or off"],
    ["<code>hero_xp</code> / <code>upgrade_tower</code>", "Gives a hero xp; buys a tower's next upgrade (<a href='/docs/heroes/#commands'>details</a>)"],
    ["<code>fuse_towers</code>", "One tower <a href='/docs/heroes/#fusion'>absorbs</a> another"],
], ())}

[[api2]]
<h2 id="calls">Script calls</h2>
{table(["Rhai calls", "Rust calls", "For", "API"], [
    ["<code>get</code>, <code>set</code>, <code>damage</code>, <code>query</code>", "<code>entity::get</code>, <code>set</code>, <code>damage</code>, <code>Query</code>", "<a href='/docs/entity-api/'>Entities</a>", "2"],
    ["<code>data</code>, <code>set_data</code>, <code>timer</code>", "<code>entity::data</code>, <code>set_data</code>, <code>timer</code>", "<a href='/docs/entity-api/#data'>Data and timers</a>", "2"],
    ["<code>bloon_ref</code>, <code>tower_ref</code>, <code>projectile_ref</code>, <code>ref_id</code>, <code>ref_kind</code>", "<code>entity::bloon</code>, <code>tower</code>, <code>projectile</code>, <code>id</code>, <code>kind</code>, <code>event_ref</code>", "References", "2"],
    ["<code>apply</code>, <code>remove</code>, <code>status</code>", "<code>status::apply</code>, <code>remove</code>, <code>stacks</code>, <code>time_left</code>, <code>source</code>", "<a href='/docs/statuses/'>Statuses</a>", "2"],
    ["<code>spawn_projectile</code>", "<code>projectile::spawn</code>, <code>spawn_for</code>", "<a href='/docs/projectiles/'>Projectiles</a>", "2"],
    ["<code>show</code>, <code>hide</code>, <code>float_text</code>", "<code>visual::Look::new()…show</code>, <code>hide</code>, <code>float_text</code>", "<a href='/docs/visuals/'>Visuals</a>", "2"],
], cols=("rhai", "wasm"))}
[[/]]

<h2 id="more">Camera, input, presentation and shaders</h2>
{table(["Call", "Does", "Page"], [
    ["<code>#{op: &quot;camera&quot;, eye: [x, height, y], yaw:, pitch:, fov:, blend_ticks:, player:, mode:}</code>, <code>#{op: &quot;camera_reset&quot;}</code>; Rust: <code>Camera::new(eye)….send()</code>, <code>camera::reset</code>, <code>camera::pointer_lock(on, player)</code>", "A world camera from a sim script, in lockstep", "<a href='/docs/camera/'>Camera</a>"],
    ["<code>on_key</code>, <code>on_mouse</code>, <code>mod.input(claim_keys=, claim_mouse=, mouse_move=)</code>", "Keys and mouse, stamped with the player", "<a href='/docs/input/'>Keys &amp; mouse</a>"],
    ["<code>on_frame(dt)</code>, <code>mod.wasm_script(..., present=)</code>; Rust <code>frame::…</code>, Rhai <code>frame(field)</code>, <code>overlay_text</code>, <code>camera</code>, <code>pointer_lock</code>; <code>frame::send</code> and the sim's <code>on_message</code>", "The per-machine presentation module and its messages to the sim", "<a href='/docs/presentation/'>Presentation layer</a>"],
    ["<code>rtd6_fragment(vec4 stock)</code>; Rust <code>shader::Data::texel</code>, <code>bytes_mut</code>, <code>flush</code>, <code>shader::uniform</code>; Rhai <code>shader_texel</code>, <code>shader_texels</code>, <code>shader_uniform</code>", "GLSL hooks, and filling their data from the presentation module", "<a href='/docs/shaders/'>Shaders</a>"],
])}
<p>All of these need API 2; the presentation module and shader data need a Wasm script.</p>

<h2 id="build">Build and reload</h2>
{code('''python tools/modsdk.py build mods/<id>/mod.py
# then in the client: Mods -> Reload Mods -> switch it on -> new game''', "shell")}
{code('''# a Rust script first, in its crate
cargo build --release --target wasm32-unknown-unknown''', "shell", "wasm")}
""")


# ---------------------------------------------------------------- Field reference (from mods/FIELDS.md)

FIELD_HEADS = {5: ["Id", "Name", "Read / write", "API", "What it is"]}


def md_inline(text):
    """One line of FIELDS.md as HTML: escaped, `code` spans and its own <br> kept."""
    parts = [html.escape(t, quote=False) for t in text.split("<br>")]
    return re.sub(r"`([^`]+)`", r"<code>\1</code>", "<br>".join(parts))


def fields_body():
    """mods/FIELDS.md (generated from renderer/src/mod_schema.rs) as a page body, so the site's list is the
    engine's own."""
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "mods", "FIELDS.md"), encoding="utf-8").read().split("\n")
    out, para, rows, head = [], [], [], None
    def flush():
        nonlocal para, rows, head
        if para:
            out.append("<p>" + md_inline(" ".join(para)) + "</p>")
        if head is not None:
            out.append(table(head, rows))
        para, rows, head = [], [], None
    for line in src:
        if line.startswith("<!--") or line.startswith("# "):
            continue
        if line.startswith("## "):
            flush()
            title = line[3:]
            slug = re.sub(r"[^a-z0-9]+", "-", re.sub(r"`[^`]*`|\(.*?\)", "", title).lower()).strip("-")
            out.append(f'<h2 id="{slug}">{md_inline(title)}</h2>')
        elif line.startswith("|"):
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if set("".join(cells)) <= set("-: "):
                continue
            if head is None:
                if para:
                    out.append("<p>" + md_inline(" ".join(para)) + "</p>")
                    para = []
                head = FIELD_HEADS.get(len(cells)) or [c or "What it does" for c in cells]
            else:
                rows.append([md_inline(c) for c in cells])
        elif line.strip():
            if head is not None:
                flush()
            para.append(line.strip())
        else:
            flush()
    flush()
    return "\n".join(out)


# ---------------------------------------------------------------- Rust SDK reference

SDK_EXAMPLES = [
("A tower that hops along", "swarm, spawn_at, move_tower, Look::hop", r'''
use rtd6_mod::{cmd, ctx, entity, fields::id, num, visual::Look};

// The first tower placed walks to the right, and a Red comes after it every two seconds.
static mut LEADER: (u64, f64) = (0, 0.0);

#[unsafe(no_mangle)]
pub extern "C" fn on_tower_placed() {
    if ctx::tower_count() > 1.0 { return; }
    let tower = num(id::EVENT_ID) as u64;
    unsafe { LEADER = (tower, 0.0) };
    cmd::swarm().towers(&[tower]).touch(1.0).wrap(238.0).send();
}

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let (tower, x) = unsafe { LEADER };
    if tower == 0 { return; }
    unsafe { LEADER.1 = x + 0.5 };
    cmd::move_tower(tower, [x, 0.0]).send();
    // Up and down again every 20 steps, taller in the air than on the ground.
    let t = (ctx::tick() as u64 % 20) as f64 / 20.0;
    let up = 4.0 * t * (1.0 - t);
    let _ = Look::new().hop(7.0 * up, 0.85 + 0.3 * up).seconds(0.1).show(entity::tower(tower));
    if ctx::tick() as u64 % 120 == 0 { cmd::spawn_at("Red", [x + 160.0, 60.0]).send(); }
}
'''),
("The match, the hit bloon and the shot", "ctx, bloon, event, decide, root functions", r'''
use rtd6_mod::{bloon, bloon_has_tag, ctx, decide, entity, event, log, sqrt, text};

// Looks a field's id up once, on first use.
rtd6_mod::fields! { BLOON_HP = "bloon.hp" }

// Halve the damage to bloons far down the track while bloons outnumber towers two to one (MOABs
// and bloons tagged "shielded" take full damage).
#[unsafe(no_mangle)]
pub extern "C" fn before_damage() {
    let crowded = ctx::bloon_count() > 2.0 * ctx::tower_count();
    if crowded && bloon::distance() > 500.0 && bloon::is_moab() == 0.0 && !bloon_has_tag("shielded") {
        decide::damage((event::damage() / 2.0).max(1.0));
    }
    // A debug line: the bloon's id, layer, track, health and distance from the map's centre.
    let r = entity::bloon(bloon::id() as u64);
    let hp = entity::get(r, BLOON_HP()).unwrap_or(bloon::hp());
    let from_centre = sqrt(bloon::x() * bloon::x() + bloon::y() * bloon::y());
    log(text::<128>(format_args!("bloon {} layer {} track {} hp {} {} from the centre, {} popped",
        bloon::id() as i64, bloon::layer() as i64, bloon::path() as i64, hp as i64, from_centre as i64,
        ctx::popped() as i64)).as_str());
}

// One more projectile per shot, faster, with more pierce and turned a little; aimed at a camo bloon
// near the tower when there is one.
#[unsafe(no_mangle)]
pub extern "C" fn before_fire() {
    decide::count(event::count() as u32 + 1);
    decide::speed(event::speed() * 1.5);
    decide::pierce(event::pierce() + 1.0);
    decide::direction(event::direction() + 0.1); // radians
    let tower = entity::tower(event::owner() as u64);
    let mut camo = [0; 1];
    let found = entity::Query::bloons().circle(event::x(), event::y(), 60.0).has(entity::CAMO).exclude(tower).limit(1).run(&mut camo);
    if matches!(found, Some(n) if n > 0) { decide::target(camo[0]); }
}
'''),
("Sources, players and tracks", "events, players, track, projectile", r'''
use rtd6_mod::{cmd, events, log, players, projectile, text, track};

// A hit by a tier 5 tower or a paragon pays the tower's owner 1 cash.
#[unsafe(no_mangle)]
pub extern "C" fn on_hit() {
    if events::status_only() || events::cause() != events::ATTACK { return; }
    let owner = events::source_player();
    if owner >= 0 && (events::paragon() || events::tiers().contains(&5)) {
        cmd::cash(1.0).player(owner as u8).send();
    }
    log(text::<96>(format_args!("tower {} projectile {} attacker {}", events::tower(), events::projectile(),
        events::attacker())).as_str());
}

// In co-op, the poorest player gets 100 cash at the end of each round.
#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if players::count() < 2 { return; }
    let poorest = (0..4u8).filter_map(|s| players::cash_of(s).map(|c| (s, c))).min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((slot, _)) = poorest { cmd::cash(100.0).player(slot).send(); }
}

// A popped bloon drops this mod's "Shard" projectile on the track point nearest the map's centre,
// facing along the track, its pops credited to the tower that popped it.
#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_gone() {
    if events::reason() != events::POPPED || track::count() == 0 { return; }
    if let Some(at) = track::closest(0.0, 0.0) {
        projectile::spawn_for("Shard", at.x, at.y, at.heading, events::tower());
    }
}
'''),
("Keys, mouse and the look", "input", r'''
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use rtd6_mod::{input, log, text};

static ZOOM: AtomicU32 = AtomicU32::new(100);

// T (with any modifier) logs which modifiers were held.
#[unsafe(no_mangle)]
pub extern "C" fn on_key() {
    if input::action() != input::DOWN || input::key() != input::KEY_T { return; }
    log(text::<64>(format_args!("mods {:#x}: shift {} ctrl {} alt {} meta {}", input::mods(), input::shift(),
        input::ctrl(), input::alt(), input::meta())).as_str());
}

// The wheel zooms, a right click logs where it landed, moves log the pointer's movement.
#[unsafe(no_mangle)]
pub extern "C" fn on_mouse() {
    match input::action() {
        input::WHEEL => {
            let step = (input::wheel_y() - input::wheel_x()) as i32 * 5;
            let z = (ZOOM.load(Relaxed) as i32 + step).clamp(50, 200);
            ZOOM.store(z as u32, Relaxed);
        }
        input::MOVE => log(text::<64>(format_args!("moved {} {}", input::dx(), input::dy())).as_str()),
        _ if input::button() == Some(input::RIGHT) && input::over_map() => {
            log(text::<96>(format_args!("right click at {} {} (window {} {})", input::mouse_x(), input::mouse_y(),
                input::screen_x(), input::screen_y())).as_str());
        }
        _ => {}
    }
    if input::dropped() > 0 { log("some input events were dropped"); }
}

// Every step: player 0's look, from the event and from the table of all players.
#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let (yaw, pitch) = input::look(0);
    if yaw != input::look_yaw() || pitch != input::look_pitch() { log("look changed during the step"); }
}
'''),
("Commands and specs by number", "Op, Value, Spec, Text", r'''
use rtd6_mod::{cmd, log, text, Op, Spec};

const FX: &str = "YourEffect"; // the name of a particle effect the game has

// The same commands `cmd` builds, written by number (ids from the field reference): what a mod does
// for a command its SDK is too old to have a builder for.
#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    // spawn (13): 10 camo Reds, half a second apart.
    Op::new(13).str(1, "Red").int(2, 10).num(3, 0.5).bool(5, true).send();
    // spawn_effect (10) at (0, 0), and end_match (15) won by players 0 and 1.
    Op::new(10).nums(1, &[0.0, 0.0]).str(2, FX).send();
    if false { Op::new(15).u8s(2, &[0, 1]).send(); }
    // ui (18): a widget, a nested value built in a closure.
    Op::new(18).value(1, |w| w.str("id", "note").map("tree").str("name", "Note")
        .map("rect").ints("size", &[520, 150]).nums("pos", &[-60.0, 40.0]).end()
        .list("children").map("").str("name", "Label").end().end()
        .end()).send();
    // A query spec by hand, as `entity::Query` writes it.
    let mut spec = Spec::new(cmd::spec::QUERY).str(cmd::spec::query::KIND, "bloon")
        .nums(cmd::spec::query::CIRCLE, &[0.0, 0.0, 50.0]).int(cmd::spec::query::LIMIT, 8);
    if spec.bytes().is_none() { log("the query did not fit"); }
    let _look = Spec::new(cmd::spec::LOOK).num(cmd::spec::look::SECONDS, 2.0);
    // Text that may not fit its buffer.
    let line = text::<16>(format_args!("round {} is over", rtd6_mod::ctx::round() as i64));
    if line.cut() { log("cut short:"); }
    log(line.as_str());
}
'''),
("References, data, looks and statuses", "entity, visual, status, camera", r'''
use rtd6_mod::{camera, entity::{self, Query, Ref}, field, status, visual::{self, Look}};

// Every bloon this mod hits more than twice gets a status, a look and some text.
#[unsafe(no_mangle)]
pub extern "C" fn before_damage() {
    let r: Ref = entity::event_ref();
    if entity::kind(r) != entity::BLOON || entity::make(entity::BLOON, entity::id(r)) != r { return; }
    let mut hits = [0u8; 1];
    let n = entity::data(r, &mut hits).unwrap_or(0);
    let count = if n == 1 { hits[0].saturating_add(1) } else { 1 };
    entity::set_data(r, &[count]);
    if count > 2 && entity::properties(r).is_some_and(|p| p & entity::LEAD == 0) {
        status::apply(r, "marked", 1, 0.0, 0);
        Look::new().tint(0x80ff80).color(0xff4040).icon("icons/marked.png").bar(count as f64 / 10.0)
            .effect("ring").seconds(2.0).show(r);
        visual::float_text(r, "Marked!", 0xffff00);
    }
    // Slow the bloon down, but only on the layer it is on now.
    if let Some(layer) = entity::get(r, field("bloon.layer")) {
        entity::set_on_layer(r, field("bloon.distance"), entity::get(r, field("bloon.distance")).unwrap_or(0.0) - 5.0, layer as u64);
        entity::damage_on_layer(r, 1, "mark", 0, layer as u64);
    }
    entity::set(r, field("bloon.hp"), 1.0);
}

// While "marked" ticks: more stacks, more damage; when it ends, take the look off.
#[unsafe(no_mangle)]
pub extern "C" fn on_status_tick() {
    if !status::event_is("marked") { return; }
    let r = entity::event_ref();
    let credit = status::source(r, "marked").unwrap_or(0);
    entity::damage(r, status::event_stacks(), "mark", credit);
    if status::time_left(r, "marked").is_some_and(|t| t < 0.5) && status::stacks(r, "marked") == Some(1) {
        status::remove(r, "marked");
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn on_status_end() {
    if status::event_removed() { visual::hide(entity::event_ref()); }
}

// Queries: projectiles near the centre; bloons in the first 500 units of track 0 tagged "shielded",
// without camo.
#[unsafe(no_mangle)]
pub extern "C" fn on_round_start() {
    let mut out = [0 as Ref; 16];
    let _ = Query::projectiles().circle(0.0, 0.0, 100.0).run(&mut out);
    let _ = Query::bloons().path(0, 0.0, 500.0).lacks(entity::CAMO).tag("shielded").run(&mut out);
    let _ = entity::projectile(1);
    camera::Camera::new([0.0, 400.0, -300.0]).pitch(-50.0).near(2.0).far(3000.0).send();
}
'''),
("The presentation module", "present::frame, shader", r'''
use rtd6_mod::{entity::{Query, Ref}, present::frame, shader};

static mut TRAIL: shader::Data<256> = shader::Data::new();
const FX: &str = "YourEffect"; // the name of a particle effect the game has

#[unsafe(no_mangle)]
pub extern "C" fn on_frame(_dt: f64) {
    let (w, h) = frame::screen();
    let fps_note = if frame::dt() > 0.05 { "slow frame" } else { "" };
    frame::overlay_text(8.0, h - 24.0, fps_note, 0xffffff, 14.0);
    if frame::slot() == 0 && frame::time() < 3.0 { frame::log("presentation module running"); }
    // The sim's published buffer: how old, how big; copy it out if it fits.
    let mut copy = [0u8; 64];
    if let (Some(step), Some(len)) = (frame::published_tick(), frame::published_len()) {
        if len <= copy.len() { frame::published(&mut copy); }
        let _behind = step as f64 / frame::steps_per_second();
    }
    // Messages from the sim, one at a time; a message back to it.
    let mut msg = [0u8; 256];
    while let Some(n) = frame::recv(&mut msg) { if n > msg.len() { break; } }
    if frame::dropped() == 0 { frame::send_with(4, |m| m.copy_from_slice(&(w as u32).to_le_bytes())); }
    // Camera: follow the local look in look mode, else a fixed eye.
    if frame::look().is_none() { frame::eye(0.0, 300.0, -200.0); }
    // Read the game here: field values, rows, read helpers.
    let hp = frame::field("bloon.hp");
    let mut rows = [0.0; 32];
    let n = frame::query_rows(&Query::bloons().limit(8), &[hp], &mut rows).unwrap_or(0);
    for row in rows.chunks(2).take(n.min(16)) {
        let r = row[0] as Ref;
        if frame::entity_get(r, hp).is_some_and(|v| v < 2.0) { frame::float_text(r, "low", 0xff0000); } else { frame::hide(r); }
    }
    let mut out = [0.0; 1];
    if frame::helper(3, &[], &mut out).is_some() && out[0] > 1.0 { frame::spawn_effect([0.0, 0.0], FX, 1.0); }
    // A prop of our own, and one taken away.
    frame::prop("marker", "mod:my-mod/flag", [0.0, 0.0, 0.0]).rot(45.0).scale(2.0).anim("Wave").visible(true).send();
    frame::remove_prop("old-marker");
    // Shader data: two texels packed by hand, then all of it rewritten.
    unsafe {
        let trail = &mut *core::ptr::addr_of_mut!(TRAIL);
        let [a, b] = shader::pack_u16(1234);
        let [c, d] = shader::pack_unorm16(0.5);
        trail.texel(0, [a, b, c, d]);
        trail.bytes_mut()[4..8].copy_from_slice(&[255, 0, 0, 255]);
        trail.flush("trail");
    }
}
'''),
]


def sdk_body():
    """The Rust SDK's public API (tools/modsdk-rs/src/lib.rs, read by website/sdk_api.py) as tables, one per module,
    under compiled examples that call every function at least once (tools/tests/test_sdk_reference.py checks both)."""
    out = ["<h2 id=\"examples\">Examples</h2>",
           "<p>Each example is a whole <code>src/lib.rs</code>; together they call every SDK function on this page "
           "(the guides above have fuller, commented mods). Names like <code>\"YourEffect\"</code> and "
           "<code>\"Shard\"</code> stand for your own effect and projectile template.</p>"]
    for title, covers, src in SDK_EXAMPLES:
        slug = re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")
        out.append(f'<h3 id="ex-{slug}">{html.escape(title)}</h3>\n<p>Uses: {html.escape(covers)}.</p>\n' + code(src, "rust"))
    groups = {}
    for it in sdk_api.items():
        groups.setdefault(it["module"], []).append(it)
    mods = {(it["module"] + "::" if it["module"] else "") + it["name"]: it for it in sdk_api.items() if it["kind"] == "mod"}
    for module, its in groups.items():
        name = "rtd6_mod" + ("::" + module if module else "")
        slug = "mod-" + (module.replace("::", "-") or "root")
        intro = mods.get(module, {}).get("doc", "") if module else "The crate root: commands by number, text, logging and a few reads."
        out.append(f'<h2 id="{slug}"><code>{name}</code></h2>')
        if intro:
            out.append("<p>" + md_inline(intro) + "</p>")
        rows, keys = [], []
        for it in its:
            if it["kind"] == "mod":
                continue
            if it["kind"] == "const" and re.fullmatch(r"The .+ key\.", it["doc"]):
                keys.append(it["name"])
                continue
            if it["kind"] in ("fn", "method"):
                head = (it["owner"] + "::" if it["owner"] else "") + it["sig"][3:]
            else:
                head = {"const": "const ", "struct": "struct ", "type": "type ", "enum": "enum ", "macro": ""}[it["kind"]] + it["name"]
            rows.append(["<code>" + html.escape(head) + "</code>", md_inline(it["doc"])])
        if keys:
            rows.append(["<code>" + html.escape(", ".join(keys)) + "</code>", "Key codes, for <code>key()</code> and <code>frame::key_held</code>."])
        if rows:
            out.append(table(["Item", "What it does"], rows))
    return "\n".join(out)


page("sdk-reference", "Reference", "Rust SDK reference",
     "Every function, type and constant of the rtd6-mod crate, with compiled examples.",
     f"""
<p class="lead">This page is built from the Rust SDK's own source (<code>tools/modsdk-rs/src/lib.rs</code>), so it lists
exactly what your copy of <code>rtd6-mod</code> has. The commands (<code>cmd</code>), read helpers (<code>helpers</code>) and
field ids (<code>fields</code>) are generated from the engine and listed on the <a href="/docs/fields/">Field reference</a>.</p>
<p>Every item has a doc comment (the crate refuses to build without one), and every function is called in one of the
examples below, which are compiled against the SDK.</p>
{sdk_body()}
""")


page("fields", "Reference", "Field reference",
     "Every number a script can read or write on a bloon, tower, projectile or the match, and every command, by name and id.",
     f"""
<p class="lead">This page is built from the engine's own field list, so it always matches the game you have.
Rhai uses the names; Rust (Wasm) has a constant for each in <code>fields::id</code> and typed helpers for most.</p>
<p>The typed helpers are in <code>rtd6_mod::fields::bloon_ref</code>, <code>tower_ref</code> and <code>projectile_ref</code>, named after
the field with the kind left off and dots turned into underscores: <code>tower_ref::point_x(r)</code> reads
<code>tower.point.x</code> (<code>None</code> once the tower is gone), and an "rw" field also has a <code>set_</code> one,
<code>bloon_ref::set_hp(r, 50.0)</code>, queued like <code>entity::set</code>.</p>
<p>The "API" column says which <a href="/docs/api2/">Mod API version</a> a field needs. "rw" fields can be written; a value
outside the range shown is refused.</p>
{fields_body()}
""")

page("examples", "Reference", "Examples & downloads",
     "Complete example mods to copy and learn from.",
     f"""
<h2 id="quickstart">Quick Start</h2>
<p>A tower, a bloon and a mode. <a href="/mods/quickstart.py" download>mod.py</a></p>

<h2 id="throwbot">Throwbot</h2>
<p>An original animated robot tower with a custom projectile.</p>
{code("python tools/mod_model.py template mods/throwbot", "shell")}

<h2 id="ultimate-crosspathing">Ultimate Crosspathing</h2>
<p>A manifest-only mod in the repository, <a href="{GH}/tree/main/mods/ultimate-crosspathing">mods/ultimate-crosspathing</a>:
every path can reach tier 5 at once, up to 5-5-5, with a Max Tiers setting. It shows
<a href="/docs/heroes/#upgrade-rules"><code>upgrade_rules</code></a>, <a href="/docs/heroes/#generate-tiers"><code>generate_tiers</code></a>
and a mod's <a href="/docs/manifest/#settings">own settings</a>. Copy the folder into your Mods folder, press Reload Mods and switch it on.</p>

<h2 id="api2">Rust and API 2 examples</h2>
<p>These are in the repository. They need the <a href="/docs/wasm/#needs">Rust setup</a>.</p>
{table(["Example", "Shows", "API"], [
    [f"<a href='{GH}/tree/main/tools/mod_examples/wasm-shield'>wasm-shield</a>", "A first Rust script: absorb hits, pay each round", "1"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/round-panel'>round-panel</a>", "A HUD overlay: a panel of pop counts with a button each player can use to hide their own copy", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/ricochet'>ricochet</a>", "Projectiles turn to another bloon after a hit: queries, data, setting velocity", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/leak-insurance'>leak-insurance</a>", f"Pops bank points that leaks spend; leaks are capped and pay out; a presentation module shows the points (with a Rhai twin, <a href='{GH}/tree/main/tools/mod_examples/leak-insurance-rhai'>leak-insurance-rhai</a>: Rhai sim and presentation)", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/stacking-poison'>stacking-poison</a>", "A bloon status with ticks, a slow, an icon and a bar", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/war-drums'>war-drums</a>", "A tower aura made of a tower status", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/pop-bounty'>pop-bounty</a>", "Each player is paid for their own towers' pops at round end: a mod written to be co-op safe, with the rules in its comments", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/trap-bloons'>trap-bloons</a>", "New bloons that leave road spikes or explode when popped: projectile templates", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/sprite-tint'>sprite-tint</a>", "A shader-only mod: bloons and effects drawn warmer, darker towards the map's edges", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/world-look'>world-look</a>", "Shaders on the map, models, particles and the world view", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/status-glow'>status-glow</a>", f"Poisoned bloons glow: a sim module poisons, a presentation module writes the shader's data texture, uniform and slots (with a Rhai twin, <a href='{GH}/tree/main/tools/mod_examples/status-glow-rhai'>status-glow-rhai</a>: Rhai sim and presentation, up to 24 glowing bloons)", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/orbit-camera'>orbit-camera</a>", "Press C: an orbit around the map, then a mouse look with the pointer locked; each co-op player has their own view", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/spike-drop'>spike-drop</a>", "Press B over the map to drop road spikes: claimed keys, mouse moves and a projectile template", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/versus-lanes'>versus-lanes</a>", "A whole two-player versus match on its own map, Twin Lanes: a lane each, 16 waves then endless ones, income, 12 sends that unlock, a no-leak bonus and lives to buy (with a Rhai twin; <a href='/docs/versus-examples/#versus-lanes'>the rules</a>)", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/monkey-squad'>monkey-squad</a>", "A whole survivors mode on a big island: towers that hop, bloons from every side, level up cards with real upgrades, a boss", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/predict-walk'>predict-walk</a>", f"A presentation module predicts a walk every frame and sends it to the sim module as messages (with a Rhai twin, <a href='{GH}/tree/main/tools/mod_examples/predict-walk-rhai'>predict-walk-rhai</a>: Rhai sim and presentation)", "2"],
    [f"<a href='{GH}/tree/main/tools/mod_examples/first-person'>first-person</a> and <a href='{GH}/tree/main/tools/mod_examples/first-person-rhai'>first-person-rhai</a>", "Bloons from the player's eye, Minecraft style (blocks, hotbar, road spikes): the sim owns the blocks, the presentation module the eye, the players' bodies, hotbar text and glass shader (Wasm, and with a Rhai presentation module)", "2"],
])}
<p>To build one, from the repository folder (shown for ricochet):</p>
{code("""cargo build --release --target wasm32-unknown-unknown \\
    --manifest-path tools/mod_examples/ricochet/Cargo.toml
python tools/modsdk.py build tools/mod_examples/ricochet/mod.py \\
    --out mods/ricochet/mod.json""", "shell")}

<h2 id="sdk">SDK</h2>
<p>The Python SDK ships with the client at <code>tools/modsdk.py</code>. If your copy lacks a helper described here, use the
<a href="/mods/modsdk.py" download>updated SDK</a>.</p>
<p>After building any example: Mods → Reload Mods → enable it → start a new local match.</p>
""")

page("limits", "Reference", "Limits & roadmap",
     "Every limit in one place, and what isn't implemented yet.",
     f"""
<h2 id="limits">Limits</h2>
{versioned(["What", "Limit"], [
    ["A mod in all: manifest plus resources (art, models, sounds, Wasm modules, icon, gallery)", "under 10 MiB (10,485,760 bytes)"],
    ["Manifest size (inside that)", "4 MiB"],
    ["Content edits per mod", "100,000"],
    ["Installed mod folders", "256"],
    ["Mod ID", "1–64 characters"],
    ["Script source", "32 KiB"],
    ["Scripts per mod", "16"],
    ["A mod's own settings", "16"],
    ["Mod tags per bloon / spawns waiting in the queue", "32 / 100,000"],
    ["@rhai Rhai operations per callback / per script per tick", "30,000 / 100,000"],
    ["Commands per callback", "512"],
    ["@wasm <a href='/docs/wasm/#limits'>Wasm</a> module / memory", "1 MiB / 4 MiB"],
    ["@wasm Wasm fuel per call / per script per step", "1,000,000 / 20,000,000 (+2,000,000 reserve for ticks and timers)"],
    ["API 2 data / timers per entity per mod", "512 bytes / 8"],
    ["API 2 query results / queued changes per step", "256 / 4096"],
    ["Statuses per mod / per entity per mod", "32 / 16 (up to 1000 stacks)"],
    ["Status icons", "32 per mod; 256 × 256 px, 256 KiB each"],
    ["Persistent script state", "64 KiB"],
    ["API 2 input events per player per send (co-op: at most 10 sends a second)", "16 key + 16 button events (more are dropped and counted), 1 move, 1 wheel"],
    ["API 2 claimed keys per mod", "16"],
    ["UI widgets / nodes / depth / bindings", "64 / 128 / 12 / 32"],
    ["Entity query page", "128 items; 8 per step; 64 pending"],
    ["Model", "60,000 vertices; 600 frames per clip; 128 MiB poses"],
    ["Mod icon", "512 × 512 px, 1 MiB"],
    ["API 2 projectile templates per mod", "64"],
    ["API 2 spawned projectiles, all mods together", "64 spawns a step; 512 alive at once (more are refused)"],
    ["API 2 camera eye", "Within 1000 of the map's centre, -100 to 2000 high; pitch -89 to 89; co-op slots 0 to 3"],
    ["API 2 shader hooks / data / uniforms", "16 KiB each and 64 KiB in all / 4 textures, each side 1–1024, 4096 texels in all / 8"],
    ["API 2 presentation module file / memory", "Wasm 1 MiB / 8 MiB; Rhai source 32 KiB"],
    ["API 2 presentation work a frame", "Wasm 200,000 fuel (1,000,000 to load); Rhai 5,000 operations"],
    ["API 2 presentation screen text / floating text", "64 a frame, 128 bytes each, size 4–200 / 48 characters"],
    ["API 2 presentation camera calls a frame", "16"],
    ["API 2 presentation messages to the sim / inbox from the sim", "256 bytes each, 16 a batch / 64 unread, the oldest dropped"],
    ["API 2 presentation shader writes", "64 KiB of texels a frame"],
    ["Co-op room", "16 mods, 24 KiB of manifests in all (separate from the manifest limit above); 128 files, 32 MiB of art across all its mods, each mod still under 10 MiB in all"],
], ('API 2', 'Statuses per', 'Status icons', '@wasm'))}
<p>The <a href="/docs/presentation/#limits">Presentation layer</a> page explains its numbers.</p>

<h2 id="not-yet">Not implemented yet</h2>
<ul>
  <li>Fourth (and further) upgrade paths, tiers above 5, and hero levels past a hero's last (new crosspath combinations copy or merge the game's existing states: <a href="/docs/heroes/#generate-tiers"><code>generate_tiers</code></a>)</li>
  <li>Arbitrary new frontend screens (in-match overlays and menu edits work)</li>
  <li>A map importer or editor. The <a href="/docs/content/#map"><code>map</code> operation</a> registers a playable map from a hand-written definition and a baked model (<code>mod.map(...)</code> in the SDK), but it has not been verified end to end</li>
  <li>Arbitrary new native behaviour types and unrestricted engine writes</li>
  <li>New profile counters</li>
</ul>

<h2 id="direction">Direction</h2>
<p>The goal is a general mod platform: arbitrary upgrade graphs, complete per-upgrade behaviour and art, custom maps
with scripted interactions, custom UI with actions, and co-op sharing of everything a mod needs, all through
documented code APIs that reload safely, with no in-game editor and no per-frame Python or DLL injection.</p>
""")


page("units", "Reference", "Units & coordinates",
     "Time, distance, angle and UI units used across the API.",
     f"""
{table(["Quantity", "Unit"], [
    ["Simulation time", "60 steps per simulated second; <code>tick_interval</code> and <code>ctx.tick</code> count steps"],
    ["Weapon <code>rate</code>", "Seconds between shots"],
    ["@api2 API 2 <code>timer</code>", "Simulation steps"],
    ["Status <code>duration</code>, <code>tick</code>; look <code>seconds</code>", "Seconds"],
    ["Projectile <code>velocity</code>", "World units per step"],
    ["Projectile <code>remaining</code>", "Seconds"],
    ["<code>direction</code> (<code>before_fire</code>)", "Radians"],
    ["Entity <code>position</code>", "Native world coordinates"],
    ["<code>ctx.round</code>", "Completed rounds"],
    ["Upgrade paths / tiers", "Paths 0–2, tiers 1-5 plus added tiers 6-9 (<code>tower.upgrade</code>); tier strings like <code>&quot;100&quot;</code> in helpers. A hero: path 0, tier = level (1–20)"],
    ["Ability <code>cooldown</code>", "Seconds (the <code>ability</code> helper reports seconds too)"],
    ["Spawn <code>spacing</code>", "Seconds between bloons"],
    ["UI rects", "3840 × 2160 reference canvas, Y up"],
    ["Models", "Game units; the starter robot is about 14 units tall"],
])}

<h2 id="axes">Model axes</h2>
{table(["Source", "Up", "Forward", "Origin"], [
    ["OBJ import", "+Y", "+Z", "Feet at the origin"],
    ["Blender export", "+Z", "−Y", "Feet at the origin"],
])}
<p><code>--muzzle X HEIGHT FORWARD</code> is in the model's own units; <code>--release</code> is seconds into the Attack clip.</p>

<h2 id="ids">IDs</h2>
<ul>
  <li>Content IDs are namespaced by your mod ID (the SDK adds the prefix).</li>
  <li>Entity IDs are stable within a match and are not array positions. Bloons also have a <code>layer</code> ID that changes as layers pop.</li>
  <li>Mode IDs are stable names, not indices.</li>
</ul>
""")

page("troubleshooting", "Reference", "Troubleshooting",
     "What to check when a mod doesn't show up, load or behave.",
     """
<h2 id="missing">My mod isn't in the list</h2>
<ul>
  <li>Its folder must be inside <code>mods/</code> next to the game, with a <code>mod.json</code> (build it with the SDK first).</li>
  <li>Press <strong>Reload Mods</strong> after adding or rebuilding.</li>
  <li>Check the manifest rules: lowercase ID, required fields, 4 MiB and 100,000 content edits at most.</li>
</ul>

<h2 id="no-button">There's no Mods button</h2>
<p>Turn on <strong>Settings → Advanced → UI → Show Mods Button</strong>. Hiding the button doesn't disable enabled mods.</p>

<h2 id="no-change">My changes don't appear</h2>
<ul>
  <li>Changes apply to the next new or restarted game. A match in progress keeps its definitions.</li>
  <li>Make sure the mod's switch is on; selecting a row only previews it.</li>
  <li>Official events ignore local content mods.</li>
</ul>

<h2 id="errors">It fails to load</h2>
<p>An invalid content transaction leaves the base data unchanged and writes its error to the client log. Common causes:</p>
<ul>
  <li>A misspelled or missing field in a patch (patches never add new fields).</li>
  <li>Two operations writing the same exact <code>set</code> path, or two mods setting the same Sandbox value.</li>
  <li>A bloon's children referring to something missing, or forming a cycle.</li>
  <li>A content root other than <code>towers</code>, <code>tower_tiers</code>, <code>bloons</code>, <code>modes</code>, <code>start</code>, <code>rounds</code>, <code>round_sets</code> or <code>freeplay</code>.</li>
</ul>

<h2 id="script-stopped">My script stopped working mid-match</h2>
<p>A script disables itself for the rest of the match when it errors, goes over its operation budget, returns an invalid
command batch, returns a bad interceptor decision, or listens for a callback that doesn't exist. Its widgets are removed
too. Fix it, rebuild, reload and start a new match.</p>

<h2 id="api2">API 2 or Wasm problems</h2>
<ul>
  <li><strong>"This function needs api_version 2", or a new hook never runs:</strong> pass <code>api_version=2</code> to <code>Mod</code> and rebuild.</li>
  <li><strong>A Rhai script stops at the first event:</strong> event callbacks must end with a list such as <code>[]</code>. Only <code>on_hit</code>, <code>before_leak</code> (nothing, or a map) and the <code>before_*</code> interceptors differ.</li>
  <li><strong><code>on_hit</code> switches the script off:</strong> it must return nothing, so end it with <code>()</code>.</li>
  <li><strong>A script runs but you can't tell what it does:</strong> say it with <code>print(...)</code> in Rhai or <code>log(...)</code> in Rust, and start the game with <code>RRBTD6_MOD_LOG=screen</code> to see the lines as toasts (<a href="/docs/wasm/#debugging">Debugging</a>).</li>
  <li><strong>A Wasm mod doesn't load:</strong> the folder must be named after the mod ID, the module at most 1 MiB and 4 MiB of memory, and it can only import what the Rust SDK provides.</li>
  <li><strong>A mod with icons doesn't load:</strong> check every listed PNG exists and is within the size limits.</li>
  <li><strong>"A mod is at most 10 MiB in all":</strong> the manifest plus its <code>assets/</code> files, icon and gallery must total less than 10 MiB (10,485,760 bytes). Build output such as <code>target/</code> isn't counted, but leave it out of the zip.</li>
</ul>

<h2 id="presentation">A presentation module doesn't work</h2>
<ul>
  <li><strong>"Mod script &lt;id&gt;: presentation module not loaded: …" in the client log:</strong> the module was refused when the match loaded, and the rest of the message says why. Causes: the file is over 1 MiB (Rhai source: 32 KiB); it imports something outside the <code>rtd6_present</code> list (the message names the import: sim calls are not allowed in it); it lacks <code>on_frame</code> or the <code>rtd6_present</code> block (build it with the Rust SDK); a start function used over 1,000,000 fuel; or Rhai source has no <code>on_frame(dt)</code> or isn't UTF-8. Fix it, rebuild and reload.</li>
  <li><strong>"Presentation frame budget exceeded":</strong> a Rhai presentation module ran over 5,000 operations in one frame. A Wasm one that runs out of its 200,000 fuel, or traps, is stopped the same way. The log says "Mod script &lt;id&gt; presentation module disabled" with the error; only that module stops for the match (its camera ends), and the game goes on. Do less a frame: read with one <code>query_rows</code> instead of many <code>entity_get</code>s, or let the sim module <code>publish</code> what it needs.</li>
</ul>

<h2 id="coop">A co-op room rejects my mod</h2>
<p>A room takes up to 16 mods with 24 KiB of manifests, and up to 128 art files totalling 32 MiB across all its mods; each mod is also under 10 MiB in all. A mod with custom
art must sit in a folder named after its ID, and every <code>mod:</code> model it uses must be in that folder's
<code>assets/</code>.</p>

<h2 id="settings">A setting won't save</h2>
<p>Values outside the setting's bounds, or not on its step, are rejected without changing the saved value.</p>
""")

page("faq", "Reference", "Modder FAQ",
     "Quick answers about what the mod system is and isn't.",
     """
<h2 id="melon">Do MelonLoader mods work?</h2>
<p>No. RustTD6 is a separate engine with its own mod format; BTD6 MelonLoader mods don't run in it.</p>

<h2 id="python">Does Python run while I play?</h2>
<p>No. Python only builds your manifest. During play the client runs native data and, optionally, sandboxed Rhai or WebAssembly scripts.</p>

<h2 id="language">Do I have to use Python?</h2>
<p>No. Any tool that writes a valid <code>mod.json</code> works. Scripts are written in Rhai, or in
<a href="/docs/wasm/">Rust compiled to WebAssembly</a>.</p>

<h2 id="restart">Do I need to restart the game after changing a mod?</h2>
<p>No. Rebuild, press Reload Mods, and start a new match.</p>

<h2 id="assets">Can I include art or sounds from BTD6?</h2>
<p>No. Never bundle or redistribute extracted game content. Reuse the game's art by cloning (each player's own install
supplies it), or ship your own original models.</p>

<h2 id="events">Do mods affect official events?</h2>
<p>No. Official events bypass local content mods.</p>

<h2 id="coop">Can friends use my mod?</h2>
<p>Yes. The host's room sends its mods to every player: data, event scripts and custom models. Joiners are asked
whether to download them; a copy goes in their mods folder, left disabled.</p>

<h2 id="safe">Can a script read my files or go online?</h2>
<p>No. Scripts have no filesystem, network or process APIs, and run under strict operation and memory limits.</p>

<h2 id="paths">Can I add a fourth upgrade path?</h2>
<p>Not yet. The engine and upgrade screen store exactly three paths. See <a href="/docs/limits/#not-yet">what isn't implemented yet</a>.</p>
""")


# ---------------------------------------------------------------- Rendering

GROUPS = []
for p in PAGES:
    if p["group"] not in GROUPS:
        GROUPS.append(p["group"])


def href(p):
    return "/docs/" + (p["slug"] + "/" if p["slug"] else "")


def sidebar(cur):
    out = []
    for g in GROUPS:
        out.append(f'<p class="side-group">{g}</p><ul>')
        for p in PAGES:
            if p["group"] == g:
                active = ' aria-current="page"' if p is cur else ""
                out.append(f'<li{variant(p["slug"])}><a href="{href(p)}"{active}>{p["title"]}</a></li>')
        out.append("</ul>")
    return "".join(out)


def toc(body):
    heads = re.findall(r'<h2 id="([^"]+)"[^>]*>(.*?)</h2>', body)
    if len(heads) < 2:
        return ""
    items = "".join(f'<li><a href="#{i}">{re.sub("<[^>]+>", "", t)}</a></li>' for i, t in heads)
    return f'<aside class="toc"><p>On this page</p><ul>{items}</ul></aside>'


# Pages that exist only in one variant of the docs (Language / API selectors). Anything else is in every variant
# and hides its non-matching blocks instead. Rhai-only pages: written entirely in Rhai.
PAGE_LANG = {"wasm": "wasm", "first-wasm": "wasm"}
PAGE_API = {"versus-examples": "2", "presentation-rhai": "2", "presentation-effects": "2", "shader-targets": "2", "shader-data": "2", "presentation": "2", "entity-api": "2", "events": "2", "statuses": "2", "visuals": "2", "projectiles": "2", "input": "2", "camera": "2", "shaders": "2", "versus": "2"}
# Where to go when a page leaves the variant after the reader changes a selector (else the docs start page).
ALT_LANG = {"wasm": "/docs/scripts/", "first-wasm": "/docs/first-script/"}

SEARCH = """<form class="doc-search" role="search">
<input type="search" placeholder="Search the docs" aria-label="Search the docs" autocomplete="off" spellcheck="false">
<ul class="doc-search-results" hidden></ul>
</form>"""

OPTS = """<form class="doc-opts" aria-label="Show the docs for">
<label><span>Language</span><select data-opt="lang"><option value="rhai">Rhai</option><option value="wasm">Rust + Wasm</option></select></label>
<label><span>API</span><select data-opt="api"><option value="1">API 1</option><option value="2">API 2</option></select></label>
</form>"""


def variant(slug):
    """The attributes that make a docs page, or its link, part of one variant only."""
    a = ""
    if slug in PAGE_LANG:
        a += f' data-doc-lang="{PAGE_LANG[slug]}"'
    if slug in PAGE_API:
        a += f' data-doc-api="{PAGE_API[slug]}"'
    return a


def page_attrs(slug):
    a = variant(slug).replace("data-doc-", "data-page-")
    if slug in ALT_LANG:
        a += f' data-alt="{ALT_LANG[slug]}"'
    return a


def cards(body):
    """Cards and links on the start page follow the page they point to."""
    return re.sub(r'(<a class="card")( href="/docs/([a-z0-9-]*/?)")', lambda m: m.group(1) + variant(m.group(3).strip("/")) + m.group(2), body)


INIT_JS = '''<script>/* Apply the chosen language and API before the first paint (see docs-opts.js). */
(function(){var d=document.documentElement,q=new URLSearchParams(location.search),v={lang:"rhai",api:"2"},k=["lang","api"];
for(var i=0;i<2;i++){var n=k[i],s=null;try{s=localStorage.getItem("rusttd6-docs-"+n)}catch(e){}
var u=q.get(n);if(u)s=u;if(n=="lang"?(s=="rhai"||s=="wasm"):(s=="1"||s=="2"))v[n]=s}
if(v.lang=="wasm")v.api="2";/* Rust + Wasm needs API 2 */
d.dataset.docLang=v.lang;d.dataset.docApi=v.api;d.classList.add("js")}());</script>'''


def render(i, p):
    prev = PAGES[i - 1] if i > 0 else None
    nxt = PAGES[i + 1] if i + 1 < len(PAGES) else None
    pager = '<nav class="pager" aria-label="Previous and next">'
    pager += f'<a class="prev" href="{href(prev)}"><span>Previous</span>{prev["title"]}</a>' if prev else "<span></span>"
    pager += f'<a class="next" href="{href(nxt)}"><span>Next</span>{nxt["title"]}</a>' if nxt else "<span></span>"
    pager += "</nav>"
    title = "Mod Docs | RustTD6" if not p["slug"] else f'{p["title"]} | RustTD6 Mod Docs'
    nav = sidebar(p)
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="theme-color" content="#2f80f5">
<title>{html.escape(title)}</title>
<meta name="description" content="{html.escape(p["summary"])}">
<link rel="canonical" href="https://rusttd6.com{href(p)}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="RustTD6">
<meta property="og:title" content="{html.escape(title)}">
<meta property="og:description" content="{html.escape(p["summary"])}">
<meta property="og:url" content="https://rusttd6.com{href(p)}">
<meta property="og:image" content="https://rusttd6.com/social.png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="RustTD6: Built to Go Further.">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="/logo.png" type="image/png">
<link rel="apple-touch-icon" href="/logo.png">
<link rel="preload" href="/fonts/Inter.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/docs/docs.css">
{INIT_JS}
</head>
<body>
<a class="skip" href="#main">Skip to content</a>
<header class="bar"><div class="bar-inner">
  <a class="logo" href="/"><img src="/logo-white.png" width="32" height="32" alt=""><img class="wordmark" src="/wordmark.png" width="127" height="23" alt="RustTD6"></a>
  <nav class="bar-links" aria-label="Site">
    <a href="/">Home</a>
    <a href="/docs/" aria-current="true">Mod API</a>
    <a class="icon-link" href="{YT}" target="_blank" rel="noopener" aria-label="YouTube" title="YouTube">{YT_SVG}</a>
    <a class="icon-link" href="{GH}" target="_blank" rel="noopener" aria-label="GitHub" title="GitHub">{GH_SVG}</a>
    <a class="icon-link" href="{DISCORD}" target="_blank" rel="noopener" aria-label="Discord" title="Discord">{DC_SVG}</a>
  </nav>
  <details class="menu">
    <summary aria-label="Open menu"><span class="bars" aria-hidden="true"><i></i><i></i><i></i></span></summary>
    <nav class="menu-panel" aria-label="Documentation">{nav}<p class="side-group">Site</p><ul><li><a href="/">Home</a></li></ul><div class="menu-icons"><a class="menu-icon" href="{YT}" target="_blank" rel="noopener" aria-label="YouTube" title="YouTube">{YT_SVG}</a><a class="menu-icon" href="{GH}" target="_blank" rel="noopener" aria-label="GitHub" title="GitHub">{GH_SVG}</a><a class="menu-icon" href="{DISCORD}" target="_blank" rel="noopener" aria-label="Discord" title="Discord">{DC_SVG}</a></div></nav>
  </details>
</div></header>
<div class="layout">
  <nav class="side" aria-label="Documentation"><div class="side-top">{SEARCH}{OPTS}</div>{nav}</nav>
  <main class="content" id="main" tabindex="-1"{page_attrs(p["slug"])}>
    {SEARCH.replace('class="doc-search"', 'class="doc-search doc-search-top"')}
    {OPTS.replace('class="doc-opts"', 'class="doc-opts doc-opts-top"')}
    <p class="crumb">{p["group"]}</p>
    <h1>{p["title"]}</h1>
    <p class="summary">{p["summary"]}</p>
    {cards(p["body"]).lstrip()}
    {pager}
  </main>
  {toc(p["body"])}
</div>
<footer class="site-foot">
  <div class="site-foot-inner">
    <div>
      <a class="logo" href="/"><img src="/logo-white.png" width="32" height="32" alt=""><img class="wordmark" src="/wordmark.png" width="127" height="23" alt="RustTD6"></a>
      <p>Bloons TD 6, built to go further. Free, open source and fan-made.</p>
    </div>
    <nav aria-label="Links"><a href="{GH}" target="_blank" rel="noopener">GitHub</a><a href="{DISCORD}" target="_blank" rel="noopener">Discord</a><a href="/">Home</a></nav>
  </div>
  <p class="legal">Unofficial fan project. Not affiliated with Ninja Kiwi. Bloons TD 6 is a trademark of Ninja Kiwi.</p>
</footer>
<script src="/docs/nav.js" defer></script>
<script src="/docs/docs-opts.js" defer></script>
<script src="/docs/docs-ui.js" defer></script>
</body>
</html>
"""


def plain(fragment):
    """A piece of a page as text, for the search index."""
    text = re.sub(r"<(script|style)[^>]*>.*?</\1>", " ", fragment, flags=re.S)
    return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", " ", text))).strip()


def search_index():
    """One entry per page start and per <h2> section: [url, page title, section heading, text]. A page that is
    only in one variant of the docs carries that choice in its url, so the result opens whatever is selected."""
    out = []
    for p in PAGES:
        q = "&".join(f"{k}={v[p['slug']]}" for k, v in (("lang", PAGE_LANG), ("api", PAGE_API)) if p["slug"] in v)
        base = href(p) + ("?" + q if q else "")
        parts = re.split(r'<h2 id="([^"]+)"[^>]*>(.*?)</h2>', p["body"])
        out.append([base, p["title"], "", (p["summary"] + " " + plain(parts[0])).strip()])
        for i in range(1, len(parts), 3):
            out.append([base + "#" + parts[i], p["title"], plain(parts[i + 1]), plain(parts[i + 2])])
    return out


def main():
    for i, p in enumerate(PAGES):
        d = os.path.join(OUT, p["slug"]) if p["slug"] else OUT
        os.makedirs(d, exist_ok=True)
        with open(os.path.join(d, "index.html"), "w", encoding="utf-8", newline="\n") as f:
            f.write(render(i, p))
    import json
    with open(os.path.join(OUT, "search-index.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(search_index(), f, ensure_ascii=False, separators=(",", ":"))
        f.write("\n")
    # The sitemap lists the home page, Progress, What's new, Play with friends and every docs page; the mod format reference download is mods/README.md.
    pub = os.path.dirname(OUT)
    urls = ["https://rusttd6.com/", "https://rusttd6.com/progress/", "https://rusttd6.com/whats-new/", "https://rusttd6.com/coop/"] + [f"https://rusttd6.com/docs/{p['slug']}/" if p["slug"] else "https://rusttd6.com/docs/" for p in PAGES]
    with open(os.path.join(pub, "sitemap.xml"), "w", encoding="utf-8", newline="\n") as f:
        f.write('<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
                + "".join(f"  <url><loc>{u}</loc></url>\n" for u in urls) + "</urlset>\n")
    os.makedirs(os.path.join(pub, "mods"), exist_ok=True)
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "mods", "README.md"), encoding="utf-8", newline="") as src, \
            open(os.path.join(pub, "mods", "reference.md"), "w", encoding="utf-8", newline="") as dst:
        dst.write(reference_links(src.read(), os.path.join(pub, "mods")))
    # The manifest's JSON schema, for editors (the manifest page says how).
    with open(os.path.join(pub, "..", "..", "mods", "mod.schema.json"), encoding="utf-8") as src, \
            open(os.path.join(pub, "mods", "mod.schema.json"), "w", encoding="utf-8", newline="") as dst:
        dst.write(src.read())
    print(f"wrote {len(PAGES)} pages to {OUT}")


def reference_links(text, served):
    """mods/README.md's relative links, for its copy at rusttd6.com/mods/reference.md: a file served
    beside the copy (the same file in `served`) by its name, anything else on GitHub. Without this
    they point at paths the site doesn't have (../tools/modsdk.py, ultimate-crosspathing/mod.json)."""
    root = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))

    def fix(m):
        target = m.group(1)
        if re.match(r"[a-z]+:", target) or target.startswith(("#", "/")):
            return m.group(0)
        path, frag = (target.split("#", 1) + [""])[:2]
        if not path:
            return m.group(0)
        full = os.path.normpath(os.path.join(root, "mods", path))
        rel = os.path.relpath(full, root).replace(os.sep, "/")
        if rel.startswith(".."):
            return m.group(0)
        beside = os.path.join(served, os.path.basename(full))
        if os.path.isfile(full) and os.path.isfile(beside) and open(full, "rb").read() == open(beside, "rb").read():
            new = os.path.basename(full)
        else:
            new = f"{GH}/{'tree' if os.path.isdir(full) else 'blob'}/main/{rel}"
        return f"]({new}{'#' + frag if frag else ''})"

    return re.sub(r"\]\(([^)\s]+)\)", fix, text)


if __name__ == "__main__":
    main()
