"""Rust (Wasm) twins of the docs' Rhai samples, for website/build_docs.py.

Every constant here is checked by tools/check_doc_snippets.sh: the docs' Rust blocks are written into a scratch
crate and compiled for wasm32 against tools/modsdk-rs, so they cannot rot.
"""

BONUS_RS = '''
#![no_std]
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use rtd6_mod::{command, command_fmt, ctx};

static BONUS: AtomicI64 = AtomicI64::new(50);

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() {
    BONUS.store(50, Relaxed);
    command(concat!(
        r#"{"op":"popup","title":"Round Bonus","#,
        r#""body":"You get extra cash after every round."}"#));
}

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::sandbox() != 0.0 { return; }
    let paid = BONUS.fetch_add(25, Relaxed);
    command_fmt(format_args!(r#"{{"op":"cash","amount":{paid}}}"#));
}
'''

BONUS_PY_RS = '''
mod = Mod("round-bonus", "Round Bonus", description="Extra cash every round.")
mod.wasm_script("bonus",
    file="target/wasm32-unknown-unknown/release/round_bonus.wasm")
'''

SCRIPT_FIRST_RS = '''
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use rtd6_mod::{command_fmt, ctx};

static REWARD: AtomicI64 = AtomicI64::new(100);

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() { REWARD.store(100, Relaxed); }

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::sandbox() != 0.0 { return; }
    let reward = REWARD.fetch_add(10, Relaxed) + 10;
    command_fmt(format_args!(r#"{{"op":"cash","amount":{reward}}}"#));
}
'''

COMMANDS_RS = '''
use rtd6_mod::{command, command_fmt};

pub fn commands(id: u64, layer: u64) {
    command(r#"{"op":"cash","amount":100}"#);  // add (negative subtracts)
    // set; doesn't revive an ended game
    command(r#"{"op":"lives","value":200}"#);
    command(r#"{"op":"spawn","name":"Blue","count":30,"spacing":0.2}"#);
    command(r#"{"op":"clear_bloons"}"#);
    command(r#"{"op":"reset_cooldowns"}"#);
    command(r#"{"op":"popup","title":"Hello","body":"Your message"}"#);
    command(concat!(
        r#"{"op":"ui","widget":{"id":"panel","tree":{"name":"Panel"},"#,
        r#""actions":{"Button":"on_click"},"modal":true}}"#));
    command(r#"{"op":"remove_ui","id":"panel"}"#);
    command(concat!(
        r#"{"op":"inspect","query":"#,
        r#"{"kind":"towers","offset":0,"limit":8,"tag":"list"}}"#));
    command_fmt(format_args!(concat!(
        r#"{{"op":"entity_patch","patch":"#,
        r#"{{"kind":"bloons","id":{},"layer":{},"fields":{{"hp":50}}}}}}"#),
        id, layer));
    command_fmt(format_args!(
        r#"{{"op":"damage_bloon","id":{id},"layer":{layer},"amount":5}}"#));
    command(r#"{"op":"listen","event":"before_fire","enabled":true}"#);
}
'''

INSPECT_RS = '''
use core::fmt::{self, Write};
use rtd6_mod::{command, get_number};

// A path like "event.items.3.id", built without an allocator.
struct Path([u8; 40], usize);
impl Write for Path {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.1 + s.len();
        let room = self.0.get_mut(self.1..end).ok_or(fmt::Error)?;
        room.copy_from_slice(s.as_bytes());
        self.1 = end;
        Ok(())
    }
}
fn item(i: u32, key: &str) -> Option<f64> {
    let mut p = Path([0; 40], 0);
    write!(p, "event.items.{i}.{key}").ok()?;
    get_number(core::str::from_utf8(&p.0[..p.1]).ok()?)
}

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() {
    command(concat!(
        r#"{"op":"inspect","query":"#,
        r#"{"kind":"towers","offset":0,"limit":8,"tag":"my-list"}}"#));
}

#[unsafe(no_mangle)]
pub extern "C" fn on_query() {
    let mut i = 0;
    while let Some(id) = item(i, "id") {
        // id is a stable entity ID, not an array index.
        let _ = id;
        i += 1;
    }
}
'''

PATCH_RS = '''
use rtd6_mod::command_fmt;

pub fn patch(id: u64, layer: u64) {
    command_fmt(format_args!(concat!(
        r#"{{"op":"entity_patch","patch":{{"kind":"bloons","#,
        r#""id":{},"layer":{},"fields":{{"hp":50}}}}}}"#),
        id, layer));
    command_fmt(format_args!(concat!(
        r#"{{"op":"entity_patch","patch":{{"kind":"projectiles","#,
        r#""id":{},"fields":{{"damage":10,"pierce":20,"#,
        r#""remaining":2.0,"velocity":[1.0,0.0]}}}}}}"#),
        id));
    command_fmt(format_args!(concat!(
        r#"{{"op":"entity_patch","patch":{{"kind":"towers","#,
        r#""id":{},"fields":{{"target":"Strong"}}}}}}"#),
        id));
    command_fmt(format_args!(
        r#"{{"op":"damage_bloon","id":{id},"layer":{layer},"amount":5}}"#));
}
'''

INTERCEPT_RS = '''
use rtd6_mod::{bloon_is, decide, event, get_number, get_str};

fn tower_is(name: &str) -> bool {
    let mut buf = [0u8; 64];
    get_str("event.tower", &mut buf) == Some(name)
}

#[unsafe(no_mangle)]
pub extern "C" fn before_damage() {
    if bloon_is("Red") { decide::cancel(); return; }
    decide::damage(event::damage() * 2.0);
}
#[unsafe(no_mangle)]
pub extern "C" fn before_fire() {
    decide::damage(event::damage() * 2.0);
    decide::count(3);
}
#[unsafe(no_mangle)]
pub extern "C" fn before_place() {
    if tower_is("BananaFarm") { decide::cancel(); }
}
#[unsafe(no_mangle)]
pub extern "C" fn before_sell() {
    if tower_is("DartMonkey") { decide::cancel(); }
}
#[unsafe(no_mangle)]
pub extern "C" fn before_upgrade() {
    if get_number("event.paragon") == Some(1.0) { decide::cancel(); }
}
'''

LISTEN_RS = '''
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use rtd6_mod::{command_fmt, decide};

static ENABLED: AtomicBool = AtomicBool::new(true);

#[unsafe(no_mangle)]
pub extern "C" fn on_toggle() {
    let enabled = !ENABLED.fetch_xor(true, Relaxed);
    command_fmt(format_args!(concat!(
        r#"{{"op":"listen","event":"before_fire","#,
        r#""enabled":{}}}"#),
        enabled));
}
// Apply the last shield charge, then stop receiving damage callbacks:
#[unsafe(no_mangle)]
pub extern "C" fn before_damage() {
    decide::cancel();
    decide::unsubscribe();
}
'''

TIMER_RS = '''
use rtd6_mod::entity;

// Damage each new bloon once, two seconds after it appears.
#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_spawn() {
    entity::timer(entity::event_ref(), "fuse", 120);
}
#[unsafe(no_mangle)]
pub extern "C" fn on_timer() {
    entity::damage(entity::event_ref(), 1, "fuse", 0);
}
'''

QUERY_RS = '''
use rtd6_mod::entity::{Query, Ref};

pub fn nearby(x: f64, y: f64) -> usize {
    let mut near = [0 as Ref; 8];
    Query::bloons().circle(x, y, 40.0).limit(8).run(&mut near).unwrap_or(0)
}
'''

DRUMS_RHAI = '''
// Twice a second, every Monkey Village gives the towers around it a status.
fn on_tick(ctx) {
    for v in query(#{kind: "tower", name: "MonkeyVillage", limit: 16}) {
        let x = get(v, "tower.x");
        let y = get(v, "tower.y");
        if x == () || y == () { continue; }
        let near = query(#{kind: "tower", circle: [x, y, 60.0],
                           exclude: v, limit: 64});
        for t in near {
            apply(t, "drums", 1, 0.0, v);
        }
    }
    []
}
'''

LEAK_RS = '''
use rtd6_mod::{command, decide, events};

// A leak never costs more than 10 lives.
#[unsafe(no_mangle)]
pub extern "C" fn before_leak() {
    if events::lives() > 10.0 { decide::lives(10.0); }
}
// Each leaked bloon pays $25.
#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_gone() {
    if events::reason() == events::LEAKED { command(r#"{"op":"cash","amount":25}"#); }
}
'''

POISON_RS = '''
use rtd6_mod::{entity, events, status};

#[unsafe(no_mangle)]
pub extern "C" fn on_hit() {
    // Not the poison's own ticks.
    let cause = events::cause();
    if cause == events::ATTACK || cause == events::ABILITY {
        status::apply(entity::event_ref(), "poison", 1, 0.0, events::tower());
    }
}
'''

POISON_PY_RS = '''
mod = Mod("poison-hits", "Poison Hits", api_version=2)
mod.status("poison", on="bloon", duration=3.0,
           max_stacks=5, reapply="add_refresh",
           tick=0.5, tick_damage_per_stack=1, inherit=True, immune=["lead"],
           visual={"tint": "#90ff70", "bar": "stacks", "color": "#5ad93a"})
mod.wasm_script("poison",
    file="target/wasm32-unknown-unknown/release/poison_hits.wasm")
'''

TRAP_RHAI = '''
fn on_bloon_gone(ctx) {
    if ctx.event.reason != "popped" { return []; }
    let template = switch ctx.event.bloon {
        "trap-bloons-SpikeBloon" => "spikes",
        "trap-bloons-BombBloon" => "bomb",
        _ => { return []; }
    };
    spawn_projectile(template, ctx.event.x, ctx.event.y, 0.0);
    []
}
'''

UI_RS = '''
use rtd6_mod::command;

// The node tree, as JSON (a macro so that it can go inside concat!).
macro_rules! panel { () => { r#"{"name":"Panel","active":true}"# }; }

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() {
    command(concat!(
        r#"{"op":"ui","widget":{"id":"panel","tree":"#, panel!(),
        r#","actions":{"Body/Button":"on_click"},"modal":true}}"#));
}

#[unsafe(no_mangle)]
pub extern "C" fn on_click() {
    command(r#"{"op":"cash","amount":500}"#);
    command(r#"{"op":"remove_ui","id":"panel"}"#);
}
'''

R_BONUS_RS = '''
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use rtd6_mod::{command_fmt, ctx};

static BONUS: AtomicI64 = AtomicI64::new(50);

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::sandbox() != 0.0 { return; }
    let bonus = BONUS.fetch_add(25, Relaxed) + 25;
    command_fmt(format_args!(r#"{{"op":"cash","amount":{bonus}}}"#));
}
'''

R_SHIELD_RS = '''
use core::sync::atomic::{AtomicI32, Ordering::Relaxed};
use rtd6_mod::decide;

static CHARGES: AtomicI32 = AtomicI32::new(10);

#[unsafe(no_mangle)]
pub extern "C" fn before_damage() {
    let left = CHARGES.fetch_sub(1, Relaxed) - 1;
    decide::cancel();
    if left <= 0 { decide::unsubscribe(); }
}
'''

R_NOSELL_RS = '''
use rtd6_mod::{decide, get_str};

#[unsafe(no_mangle)]
pub extern "C" fn before_sell() {
    let mut buf = [0u8; 64];
    if get_str("event.tower", &mut buf) == Some("DartMonkey") {
        decide::cancel();
    }
}
'''

R_DOUBLE_RS = '''
use rtd6_mod::{decide, event};

#[unsafe(no_mangle)]
pub extern "C" fn before_fire() { decide::damage(event::damage() * 2.0); }
'''

R_WAVE_RS = '''
use rtd6_mod::{command, ctx};

#[unsafe(no_mangle)]
pub extern "C" fn on_round_start() {
    if ctx::round() as i64 % 5 != 4 { return; }
    command(r#"{"op":"spawn","name":"Pink","count":20,"spacing":0.15}"#);
    command(concat!(
        r#"{"op":"popup","title":"Bonus wave","#,
        r#""body":"20 Pinks incoming!"}"#));
}
'''

R_HEAL_RS = '''
use rtd6_mod::{command, ctx};

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::lives() < 20.0 { command(r#"{"op":"lives","value":20}"#); }
}
'''


def cargo_toml(name):
    return f'''
[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
rtd6-mod = {{ path = "../../modsdk-rs" }}

[profile.release]
opt-level = "s"
lto = true
panic = "abort"
strip = true

[workspace]
'''
