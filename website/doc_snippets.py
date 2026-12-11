"""Rust (Wasm) twins of the docs' Rhai samples, for website/build_docs.py.

Every constant here is checked by tools/check_doc_snippets.sh: the docs' Rust blocks are written into a scratch
crate and compiled for wasm32 against tools/modsdk-rs, so they cannot rot.
"""

BONUS_RS = '''
#![no_std]
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use rtd6_mod::{ctx, Cmd};

static BONUS: AtomicI64 = AtomicI64::new(50);

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() {
    BONUS.store(50, Relaxed);
    Cmd::new("popup").str("title", "Round Bonus")
        .str("body", "You get extra cash after every round.").send();
}

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::sandbox() != 0.0 { return; }
    let paid = BONUS.fetch_add(25, Relaxed);
    Cmd::new("cash").int("amount", paid).send();
}
'''

BONUS_PY_RS = '''
mod = Mod("round-bonus", "Round Bonus", description="Extra cash every round.", api_version=2)
mod.wasm_script("bonus",
    file="target/wasm32-unknown-unknown/release/round_bonus.wasm")
'''

SCRIPT_FIRST_RS = '''
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use rtd6_mod::{ctx, Cmd};

static REWARD: AtomicI64 = AtomicI64::new(100);

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() { REWARD.store(100, Relaxed); }

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::sandbox() != 0.0 { return; }
    let reward = REWARD.fetch_add(10, Relaxed) + 10;
    Cmd::new("cash").int("amount", reward).send();
}
'''

COMMANDS_RS = '''
use rtd6_mod::Cmd;

pub fn commands(id: u64, layer: u64) {
    Cmd::new("cash").num("amount", 100.0).send();  // add (negative subtracts)
    // set; doesn't revive an ended game
    Cmd::new("lives").num("value", 200.0).send();
    Cmd::new("spawn").str("name", "Blue").int("count", 30).num("spacing", 0.2).send();
    Cmd::new("clear_bloons").send();
    Cmd::new("reset_cooldowns").send();
    Cmd::new("popup").str("title", "Hello").str("body", "Your message").send();
    Cmd::new("ui").map("widget").str("id", "panel").map("tree").str("name", "Panel").end()
        .map("actions").str("Button", "on_click").end().bool("modal", true).end().send();
    Cmd::new("remove_ui").str("id", "panel").send();
    Cmd::new("inspect").map("query").str("kind", "towers").int("offset", 0).int("limit", 8)
        .str("tag", "list").end().send();
    Cmd::new("entity_patch").map("patch").str("kind", "bloons").int("id", id as i64)
        .int("layer", layer as i64).map("fields").int("hp", 50).end().end().send();
    Cmd::new("damage_bloon").int("id", id as i64).int("layer", layer as i64).int("amount", 5).send();
    Cmd::new("listen").str("event", "before_fire").bool("enabled", true).send();
}
'''

INSPECT_RS = '''
use core::fmt::{self, Write};
use rtd6_mod::{get_number, Cmd};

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
    Cmd::new("inspect").map("query").str("kind", "towers").int("offset", 0).int("limit", 8)
        .str("tag", "my-list").end().send();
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
use rtd6_mod::Cmd;

pub fn patch(id: u64, layer: u64) {
    let (id, layer) = (id as i64, layer as i64);
    Cmd::new("entity_patch").map("patch").str("kind", "bloons").int("id", id).int("layer", layer)
        .map("fields").int("hp", 50).end().end().send();
    Cmd::new("entity_patch").map("patch").str("kind", "projectiles").int("id", id)
        .map("fields").num("damage", 10.0).num("pierce", 20.0).num("remaining", 2.0)
        .nums("velocity", &[1.0, 0.0]).end().end().send();
    Cmd::new("entity_patch").map("patch").str("kind", "towers").int("id", id)
        .map("fields").str("target", "Strong").end().end().send();
    Cmd::new("damage_bloon").int("id", id).int("layer", layer).int("amount", 5).send();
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
use rtd6_mod::{decide, Cmd};

static ENABLED: AtomicBool = AtomicBool::new(true);

#[unsafe(no_mangle)]
pub extern "C" fn on_toggle() {
    let enabled = !ENABLED.fetch_xor(true, Relaxed);
    Cmd::new("listen").str("event", "before_fire").bool("enabled", enabled).send();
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
use rtd6_mod::{decide, events, Cmd};

// A leak never costs more than 10 lives.
#[unsafe(no_mangle)]
pub extern "C" fn before_leak() {
    if events::lives() > 10.0 { decide::lives(10.0); }
}
// Each leaked bloon pays $25.
#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_gone() {
    if events::reason() == events::LEAKED { Cmd::new("cash").int("amount", 25).send(); }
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
use rtd6_mod::Cmd;

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() {
    Cmd::new("ui").map("widget").str("id", "panel")
        .map("tree").str("name", "Panel").bool("active", true).end()
        .map("actions").str("Body/Button", "on_click").end()
        .bool("modal", true).end().send();
}

#[unsafe(no_mangle)]
pub extern "C" fn on_click() {
    Cmd::new("cash").int("amount", 500).send();
    Cmd::new("remove_ui").str("id", "panel").send();
}
'''

R_BONUS_RS = '''
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use rtd6_mod::{ctx, Cmd};

static BONUS: AtomicI64 = AtomicI64::new(50);

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::sandbox() != 0.0 { return; }
    let bonus = BONUS.fetch_add(25, Relaxed) + 25;
    Cmd::new("cash").int("amount", bonus).send();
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
use rtd6_mod::{ctx, Cmd};

#[unsafe(no_mangle)]
pub extern "C" fn on_round_start() {
    if ctx::round() as i64 % 5 != 4 { return; }
    Cmd::new("spawn").str("name", "Pink").int("count", 20).num("spacing", 0.15).send();
    Cmd::new("popup").str("title", "Bonus wave").str("body", "20 Pinks incoming!").send();
}
'''

R_HEAL_RS = '''
use rtd6_mod::{ctx, Cmd};

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::lives() < 20.0 { Cmd::new("lives").num("value", 20.0).send(); }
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
