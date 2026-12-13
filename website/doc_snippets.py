"""Rust (Wasm) twins of the docs' Rhai samples, for website/build_docs.py.

Every constant here is checked by tools/check_doc_snippets.sh: the docs' Rust blocks are written into a scratch
crate and compiled for wasm32 against tools/modsdk-rs, so they cannot rot.
"""

BONUS_RS = '''
#![no_std]
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use rtd6_mod::{ctx, cmd};

static BONUS: AtomicI64 = AtomicI64::new(50);

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() {
    BONUS.store(50, Relaxed);
    cmd::popup("Round Bonus", "You get extra cash after every round.").send();
}

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::sandbox() != 0.0 { return; }
    let paid = BONUS.fetch_add(25, Relaxed);
    cmd::cash(paid as f64).send();
}
'''

BONUS_PY_RS = '''
mod = Mod("round-bonus", "Round Bonus", description="Extra cash every round.", api_version=2)
mod.wasm_script("bonus",
    file="target/wasm32-unknown-unknown/release/round_bonus.wasm")
'''

SCRIPT_FIRST_RS = '''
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
'''

COMMANDS_RS = '''
use rtd6_mod::cmd;

pub fn commands(id: u64, layer: u64) {
    cmd::cash(100.0).send();  // add (negative subtracts)
    // set; doesn't revive an ended game
    cmd::lives(200.0).send();
    cmd::spawn("Blue", 30, 0.2).send();
    cmd::clear_bloons().send();
    cmd::reset_cooldowns().send();
    cmd::popup("Hello", "Your message").send();
    cmd::ui(|w| w.str("id", "panel").map("tree").str("name", "Panel").end()
        .map("actions").str("Button", "on_click").end().bool("modal", true)).send();
    cmd::remove_ui("panel").send();
    cmd::inspect(|q| q.str("kind", "towers").int("offset", 0).int("limit", 8).str("tag", "list")).send();
    cmd::entity_patch(|p| p.str("kind", "bloons").int("id", id as i64).int("layer", layer as i64)
        .map("fields").int("hp", 50).end()).send();
    cmd::damage_bloon(id, 5).layer(layer).send();
    cmd::listen("before_fire", true).send();
    cmd::hero_xp(id, 500.0).send();
    cmd::upgrade_tower(id, 1).player(1).send();
}
'''

HERO_RS = '''
use rtd6_mod::{cmd, entity, fields::tower_ref, helpers};

pub fn hero(id: u64) {
    let hero = entity::tower(id);
    let _level = tower_ref::tier_top(hero);          // a hero's level
    let _next_xp = tower_ref::hero_next_xp(hero);    // 0 at its last level
    tower_ref::set_hero_xp_rate(hero, 2.0);          // every xp it gains, twice
    let _cooldown = helpers::ability(id as f64, 0).map(|a| a.cooldown_left);
    let _price = helpers::hero_level_xp(id as f64, 10);
    cmd::hero_xp(id, 500.0).send();
}

pub fn buy(id: u64) {
    // The next middle-path upgrade, from player 1's cash and only if it is their tower.
    if helpers::next_upgrade(id as f64, 1).is_some() {
        cmd::upgrade_tower(id, 1).player(1).send();
    }
    let tower = entity::tower(id);
    tower_ref::set_crosspath_high(tower, 1.0);       // this tower: back to one path above tier 2
}
'''

PRESENT_PY = '''
mod = Mod("walk", "Walk", description="A presentation module predicts the walk.", api_version=2)
mod.wasm_script("walk",
    file="target/wasm32-unknown-unknown/release/walk_sim.wasm",
    present="target/wasm32-unknown-unknown/release/walk_present.wasm")
'''

PRESENT_RHAI = '''
// Presentation module in Rhai: runs every frame on this machine; `this` keeps its state.
fn on_frame(dt) {
    this.frames = if this.frames == () { 1 } else { this.frames + 1 };
    let hp = get(bloon_ref(1), "bloon.hp");
    if hp != () { float_text(bloon_ref(1), "hp " + hp, "#ff0000"); }
    overlay_text(8, 8, "frame " + this.frames, 0xffffff, 16);
    shader_texel("glow", 0, 255, 128, 0, 255);
    shader_uniform("Glow", 1.0, 0.5, 0.0, 1.0);
    if key_held(3) { send(blob(2, 7)); }          // for the sim module's on_message
    let m = recv();                               // a to_present message, () if none
}
'''

PRESENT_SIM_RS = '''
use rtd6_mod::{input, present};

// The sim module: runs in the lockstep, the same on every player. A player's presentation module
// sent these bytes; they are untrusted, so check them before they decide anything.
#[unsafe(no_mangle)]
pub extern "C" fn on_message() {
    let mut bytes = [0u8; 16];
    let Some(n) = present::message(&mut bytes) else { return };
    if n != 8 { return; }
    let wanted = f64::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]]);
    if !wanted.is_finite() || input::player() > 3 { return; }
    // What the presentation modules may show, and a note for them (read after this step).
    present::publish(&bytes[..8]);
    present::to_present(b"accepted");
}
'''

PRESENT_RS = '''
use rtd6_mod::{present::frame, shader};

static mut GLOW: shader::Data<1024> = shader::Data::new();

// The presentation module: runs on this machine every rendered frame, outside the lockstep.
#[unsafe(no_mangle)]
pub extern "C" fn on_frame(dt: f64) {
    // What the sim module published (the last buffer, read in place) and what it queued for us.
    let _published = frame::published_bytes();
    for note in frame::messages() {
        let _first = note.first();                 // each message, in place: no copy, no call
    }
    // Camera, shader data and screen text happen here, with no lag behind the batch.
    frame::camera([0.0, 20.0, 0.0], None, Some(-30.0), 60.0, false);
    unsafe { let glow = &mut *core::ptr::addr_of_mut!(GLOW); glow.texel(0, [255, 128, 0, 255]); glow.flush("glow"); }
    shader::uniform("Glow", [dt as f32, 0.0, 0.0, 1.0]);
    frame::overlay_text(8.0, 24.0, "hello", 0xffffff, 16.0);
    // Ask the sim module for something: it checks, and every player's copy agrees.
    frame::send(&1.5f64.to_le_bytes());
}
'''

INSPECT_RS = '''
use rtd6_mod::{entity::Query, fields::id};

// Wasm reads entities directly (no inspect round trip): up to 8 towers, each a row of
// its reference, then the fields asked for, as numbers.
#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() {
    let mut rows = [0.0; 8 * 3];
    let n = Query::towers().limit(8).rows(&[id::TOWER_X, id::TOWER_Y], &mut rows).unwrap_or(0);
    for row in rows.chunks(3).take(n.min(8)) {
        let (_tower, _x, _y) = (row[0] as i64, row[1], row[2]);
    }
}
'''

PATCH_RS = '''
use rtd6_mod::cmd;

pub fn patch(id: u64, layer: u64) {
    let (i, l) = (id as i64, layer as i64);
    cmd::entity_patch(|p| p.str("kind", "bloons").int("id", i).int("layer", l)
        .map("fields").int("hp", 50).end()).send();
    cmd::entity_patch(|p| p.str("kind", "projectiles").int("id", i)
        .map("fields").num("damage", 10.0).num("pierce", 20.0).num("remaining", 2.0)
        .nums("velocity", &[1.0, 0.0]).end()).send();
    cmd::entity_patch(|p| p.str("kind", "towers").int("id", i)
        .map("fields").str("target", "Strong").end()).send();
    cmd::damage_bloon(id, 5).layer(layer).send();
}
'''

INTERCEPT_RS = '''
use rtd6_mod::{bloon_is, decide, event, event_text, fields::id, num};

fn tower_is(name: &str) -> bool {
    let mut buf = [0u8; 64];
    event_text(id::EVENT_TOWER, &mut buf) == Some(name)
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
    if num(id::EVENT_PARAGON) == 1.0 { decide::cancel(); }
}
'''

LISTEN_RS = '''
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use rtd6_mod::{decide, cmd};

static ENABLED: AtomicBool = AtomicBool::new(true);

#[unsafe(no_mangle)]
pub extern "C" fn on_toggle() {
    let enabled = !ENABLED.fetch_xor(true, Relaxed);
    cmd::listen("before_fire", enabled).send();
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
use rtd6_mod::{decide, events, cmd};

// A leak never costs more than 10 lives.
#[unsafe(no_mangle)]
pub extern "C" fn before_leak() {
    if events::lives() > 10.0 { decide::lives(10.0); }
}
// Each leaked bloon pays $25.
#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_gone() {
    if events::reason() == events::LEAKED { cmd::cash(25.0).send(); }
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
use rtd6_mod::cmd;

#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() {
    cmd::ui(|w| w.str("id", "panel")
        .map("tree").str("name", "Panel").bool("active", true).end()
        .map("actions").str("Body/Button", "on_click").end()
        .bool("modal", true)).send();
}

#[unsafe(no_mangle)]
pub extern "C" fn on_click() {
    cmd::cash(500.0).send();
    cmd::remove_ui("panel").send();
}
'''

R_BONUS_RS = '''
use core::sync::atomic::{AtomicI64, Ordering::Relaxed};
use rtd6_mod::{ctx, cmd};

static BONUS: AtomicI64 = AtomicI64::new(50);

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::sandbox() != 0.0 { return; }
    let bonus = BONUS.fetch_add(25, Relaxed) + 25;
    cmd::cash(bonus as f64).send();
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
use rtd6_mod::{decide, event_text, fields::id};

#[unsafe(no_mangle)]
pub extern "C" fn before_sell() {
    let mut buf = [0u8; 64];
    if event_text(id::EVENT_TOWER, &mut buf) == Some("DartMonkey") {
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
use rtd6_mod::{ctx, cmd};

#[unsafe(no_mangle)]
pub extern "C" fn on_round_start() {
    if ctx::round() as i64 % 5 != 4 { return; }
    cmd::spawn("Pink", 20, 0.15).send();
    cmd::popup("Bonus wave", "20 Pinks incoming!").send();
}
'''

R_HEAL_RS = '''
use rtd6_mod::{ctx, cmd};

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    if ctx::lives() < 20.0 { cmd::lives(20.0).send(); }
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

WASM_LOG_RS = r'''#![no_std]
use rtd6_mod::{ctx, log, text};

#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    log("round over");
    // Whole numbers format cheaply; a formatted f64 costs thousands of instructions.
    log(text::<64>(format_args!("round {} cash {}", ctx::round() as i64, ctx::cash() as i64)).as_str());
}'''

FIRST_WASM_RS = r'''#![no_std]
use rtd6_mod::{cmd, ctx, log, text};

// Runs at the end of every round: pay $50, plus $10 for each round played.
#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    let round = ctx::round() as i64;
    let bonus = 50 + 10 * round;
    cmd::cash(bonus as f64).send();
    log(text::<64>(format_args!("round {round}: paid {bonus}")).as_str());
}'''
FIRST_WASM_TOML = '''[package]
name = "first-wasm"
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

[workspace]'''
FIRST_WASM_PY = '''mod = Mod("first-wasm", "First Wasm", api_version=2,
          description="Pays a growing bonus every round.")
mod.wasm_script("bonus",
    file="target/wasm32-unknown-unknown/release/first_wasm.wasm")'''
