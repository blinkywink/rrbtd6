//! First Person: Bloons from the player's eye, Minecraft style. The game draws the world with the
//! mod camera (`camera` in look mode: the engine turns the mouse into yaw and pitch every frame,
//! and they come back as input, `input::look_yaw` / `look_pitch`); this script is the player.
//!
//! - **Player**: feet at (x, y, z) (Unity units: x, z on the map, y up), 1.8 blocks tall, eye at
//!   1.62 blocks. Walking, sprinting (Left Ctrl), jumping (Space), gravity, and bumping into
//!   blocks run each tick (game time: paused stops walking; looking still works).
//! - **Blocks**: 8 units on a side on a 44 x 34 column grid from (-176, -136), 8 levels high; each
//!   is a prop (`assets/block_<name>`, made by blocks/make.py), at most 256 (the prop limit).
//!   Presentation only: bloons pass through them.
//! - **Hotbar**: the 8 blocks; 1-8, the wheel or a click picks one. Each has a value (`VALUE`,
//!   $1 grass to $200 gold): its cost, and its pops. Mining a block refunds what's left of it.
//! - **Road spikes**: a block on the ground pops a layer off each bloon (not lead) that passes
//!   through it, up to its value in bloons, cracking as it goes; then it breaks.
//! - **Hands**: the pointer is locked, so clicks land on the crosshair (the map view's centre).
//!   Right click places the block against the face the crosshair is on (or on the ground). Left
//!   click or the middle button breaks the block.
//! - **F** switches to the game's own camera (no walking, placing or breaking); F again comes
//!   back. (Left also does the game's own click at the
//!   crosshair: selecting the tower there.)
//! - **E** frees the pointer (the view holds still) for the game's own UI: buy towers from the
//!   shop as usual. E again takes it back.
#![no_std]
use core::fmt::{self, Write as _};
use core::ptr::addr_of_mut;
use rtd6_mod::{camera, get_number, input};

/// Grid: columns, rows, levels, block size, where column 0 / row 0 start; the prop limit.
const GW: usize = 44;
const GH: usize = 34;
const LEVELS: i32 = 8;
const B: f64 = 8.0;
const X0: f64 = -176.0;
const Z0: f64 = -136.0;
const MAX_BLOCKS: u32 = 256;
/// Each block type's value, left to right on the hotbar: what it costs to place (the placing
/// player's cash) and, as a ground block (level 0), how many bloons its road spikes pop (the
/// game's own: template "spikes" in mod.py, the RoadSpikes power's projectile, its pierce set to
/// this). Cost equals pops, so blocks are no cheaper than towers. A block cracks as its spikes
/// are used (`stage`) and breaks when they're gone.
const VALUE: [f64; 8] = [1.0, 2.0, 5.0, 10.0, 25.0, 50.0, 100.0, 200.0];

/// Player box (half width, height), eye height; walk and sprint speed (units a tick), jump speed,
/// gravity (units a tick, a tick); reach for blocks and towers; mouse look (degrees a pixel).
const HALF: f64 = 2.4;
const TALL: f64 = 14.4;
const EYE: f64 = 13.0;
const WALK: f64 = 0.57;
const SPRINT: f64 = 0.75;
const JUMP: f64 = 1.2;
const GRAVITY: f64 = 0.071;
const BLOCK_REACH: f64 = 40.0;
const TOWER_REACH: f64 = 140.0;
const SENSITIVITY: f64 = 0.15;
const FOV: f64 = 70.0;
/// tan(FOV / 2).
const TAN_HALF_FOV: f64 = 0.7002075;
/// The camera's near plane: past the player model's head (which is around the eye), so a
/// player's own head never covers their view (props show on every screen).
const NEAR: f64 = 2.35;

/// Items: blocks 0-7 (their type), then towers (id, name).
const BLOCKS: [(&str, &str); 8] = [("grass", "Grass"), ("dirt", "Dirt"), ("stone", "Stone"), ("planks", "Planks"),
    ("log", "Log"), ("brick", "Brick"), ("glass", "Glass"), ("gold", "Gold")];
const SLOTS: usize = 8;


/// Key codes (`mod_input::KEYS`).
const K_W: u32 = 23; const K_A: u32 = 1; const K_S: u32 = 19; const K_D: u32 = 4; const K_E: u32 = 5; const K_F: u32 = 6;
const K_SPACE: u32 = 60; const K_LCTRL: u32 = 122; const K_RCTRL: u32 = 123;

/// Co-op slots (`mod_camera::SLOTS`): every slot has a body; single player uses slot 0. Each
/// player's input (`input::player`) moves their own body, and each gets their own camera.
const PLAYERS: usize = 4;
#[derive(Clone, Copy)]
struct Player {
    x: f64, y: f64, z: f64, vy: f64, ground: bool,
    /// Degrees (the camera's).
    yaw: f64, pitch: f64,
    held: u32,
    slot: usize,
    /// E freed the pointer: the view holds still and clicks are the game's.
    free: bool,
    /// F switched them to the game's own camera: no walking, looking, placing or breaking until F
    /// again.
    stock: bool,
    /// Playing (slot 0 always; others once their input comes): their model shows.
    active: bool,
    /// Where their model was last put (x, y, z, yaw).
    shown: [f64; 4],
}
const PLAYER: Player = Player {
    x: 0.0, y: 0.0, z: -90.0, vy: 0.0, ground: true, yaw: 0.0, pitch: -12.0,
    held: 0, slot: 0, free: false, stock: false, active: false, shown: [1e9; 4],
};
struct State {
    /// Per column: level mask, then the types (3 bits a level).
    grid: [(u8, u32); GW * GH],
    blocks: u32,
    /// Per column: its ground block's road spikes (a projectile reference, 0 none) and its crack
    /// stage.
    spikes: [(i64, u8); GW * GH],
    players: [Player; PLAYERS],
    /// The player whose hotbar the shared widget shows: widgets are the same on every screen,
    /// and their button events don't say who clicked.
    ui: usize,
    started: bool,
}
static mut STATE: State = State { grid: [(0, 0); GW * GH], blocks: 0, spikes: [(0, 0); GW * GH], players: [PLAYER; PLAYERS], ui: 0, started: false };
fn state() -> &'static mut State {
    // SAFETY: a Wasm script is single threaded and hooks don't re-enter.
    unsafe { &mut *addr_of_mut!(STATE) }
}
/// The player of the event being handled (0 in single player); they're playing.
fn who(s: &mut State) -> usize {
    let p = (input::player() as usize).min(PLAYERS - 1);
    s.players[p].active = true;
    p
}
/// Puts player `p`'s model (`assets/player_<p>`, made by player/make.py) where they stand, facing
/// where they look, if it moved. (A prop's `rot` is a map heading: degrees from +x toward +z, so
/// yaw (from +z toward +x) is 90 - rot.)
fn show_body(s: &mut State, p: usize) {
    let m = &mut s.players[p];
    let now = [m.x, m.y, m.z, m.yaw];
    if (0..4).all(|k| (now[k] - m.shown[k]).abs() < 0.01) { return; }
    m.shown = now;
    send(format_args!(r#"{{"op":"prop","id":"player{p}","asset":"mod:first-person/player_{p}","pos":[{:.2},{:.2},{:.2}],"rot":{:.1}}}"#,
        m.x, m.y, m.z, 90.0 - m.yaw));
}

/// Sends a command (the SDK's formatter: a 16 KiB stack buffer it doesn't zero, so its size is free).
fn send(args: fmt::Arguments) -> bool { rtd6_mod::try_command_fmt::<16384>(args) }

fn sin(x: f64) -> f64 {
    use core::f64::consts::{PI, TAU};
    let mut x = x % TAU;
    if x > PI { x -= TAU; }
    if x < -PI { x += TAU; }
    if x > PI / 2.0 { x = PI - x; }
    if x < -PI / 2.0 { x = -PI - x; }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0))))
}
fn cos(x: f64) -> f64 { sin(x + core::f64::consts::FRAC_PI_2) }
fn rad(d: f64) -> f64 { d * core::f64::consts::PI / 180.0 }
fn floor(v: f64) -> f64 { let t = v as i64 as f64; if t > v { t - 1.0 } else { t } }

// ---- camera ----------------------------------------------------------------------------------

/// Sends the eye; `snap` also sets the look (and look mode, unless the pointer is free: then the
/// view holds still so the pointer can use the game's UI).
fn send_camera(s: &State, p: usize, snap: bool) {
    let m = &s.players[p];
    if m.stock { return; }
    let mut c = camera::Camera::new([m.x, m.y + EYE, m.z]).fov(FOV).near(NEAR).player(p as u32)
        // (No blending between ticks: the eye stays with the body, which is drawn where it is
        // this tick; blended, the eye trails and the body walks into view.)
        .blend_ticks(0);
    if snap || m.free { c = c.yaw(m.yaw).pitch(m.pitch); }
    if !m.free { c = c.look(SENSITIVITY, -89.0, 89.0); }
    c.send();
}

// ---- blocks --------------------------------------------------------------------------------

/// The cell holding a point, if on the grid.
fn cell(x: f64, y: f64, z: f64) -> Option<(usize, usize, i32)> {
    let (c, r, l) = (floor((x - X0) / B), floor((z - Z0) / B), floor(y / B));
    (c >= 0.0 && r >= 0.0 && l >= 0.0 && (c as usize) < GW && (r as usize) < GH && (l as i32) < LEVELS).then(|| (c as usize, r as usize, l as i32))
}
fn solid(s: &State, c: usize, r: usize, l: i32) -> bool { s.grid[r * GW + c].0 & (1 << l) != 0 }
/// Puts a block of type `t` in a cell, or takes it out; false if there's no room for another.
fn set_block(s: &mut State, c: usize, r: usize, l: i32, block: Option<u32>) -> bool {
    let i = r * GW + c;
    let (mut mask, mut types) = s.grid[i];
    let had = mask & (1 << l) != 0;
    match block {
        Some(t) => {
            if !had && s.blocks >= MAX_BLOCKS { return false; }
            if !had { s.blocks += 1; }
            mask |= 1 << l;
            types = (types & !(7 << (3 * l))) | (t << (3 * l));
            if l == 0 && !had {
                // Spikes that stay till they're used up (power spikes would expire).
                let (x, z) = (X0 + (c as f64 + 0.5) * B, Z0 + (r as f64 + 0.5) * B);
                let spike = rtd6_mod::projectile::spawn("spikes", x, z, 0.0);
                if spike != 0 {
                    rtd6_mod::entity::set(spike, rtd6_mod::field("projectile.remaining"), 1.0e6);
                    rtd6_mod::entity::set(spike, rtd6_mod::field("projectile.pierce"), VALUE[t as usize]);
                }
                s.spikes[i] = (spike, 0);
            }
            show_block(c, r, l, t, if l == 0 { s.spikes[i].1 } else { 0 });
        }
        None => {
            if !had { return true; }
            s.blocks -= 1;
            mask &= !(1 << l);
            if l == 0 {
                // Its spikes go with it.
                let spike = s.spikes[i].0;
                if spike != 0 { rtd6_mod::entity::set(spike, rtd6_mod::field("projectile.remaining"), 0.0); }
                s.spikes[i] = (0, 0);
            }
            send(format_args!(r#"{{"op":"remove_prop","id":"b{c}_{r}_{l}"}}"#));
            if l == 0 { show_cracks(c, r, 0, 0); }
        }
    }
    s.grid[i] = (mask, types);
    true
}
/// (Positions are whole numbers, written as integers: Rust's float formatting costs thousands of
/// Wasm instructions a number, and 40 blocks in one call ran out of fuel.)
/// Puts the prop of block type `t` in a cell; `stage` 1 or 2 also puts a crack overlay on it
/// (assets/crack_<stage>: a slightly bigger cube, clear but for its cracks), 0 takes it off.
fn show_block(c: usize, r: usize, l: i32, t: u32, stage: u8) {
    let (x, y, z) = (X0 + (c as f64 + 0.5) * B, l as f64 * B, Z0 + (r as f64 + 0.5) * B);
    // (rot 90: a prop's rot is a map heading, so 90 leaves the model unturned and its normals as
    // made: the gold shine needs them.)
    send(format_args!(r#"{{"op":"prop","id":"b{c}_{r}_{l}","asset":"mod:first-person/block_{}","pos":[{},{},{}],"rot":90}}"#, BLOCKS[t as usize].0, x as i64, y as i64, z as i64));
    show_cracks(c, r, l, stage);
}
fn show_cracks(c: usize, r: usize, l: i32, stage: u8) {
    let (x, y, z) = (X0 + (c as f64 + 0.5) * B, l as f64 * B, Z0 + (r as f64 + 0.5) * B);
    if stage == 0 { send(format_args!(r#"{{"op":"remove_prop","id":"k{c}_{r}_{l}"}}"#)); return; }
    send(format_args!(r#"{{"op":"prop","id":"k{c}_{r}_{l}","asset":"mod:first-person/crack_{stage}","pos":[{},{},{}],"rot":90,"scale":1.01}}"#, x as i64, y as i64, z as i64));
}
/// Crack stage for `used` pops: none, light (1-5), heavy (6-9).
/// Crack stage for `used` of `total` pops: none, light (up to half), heavy (more).
fn stage(used: f64, total: f64) -> u8 { if used < 0.5 { 0 } else if used <= total * 0.5 { 1 } else { 2 } }
/// Road spikes: each ground block's crack stage follows its spikes' pierce left; when they're used
/// up (gone), the block breaks.
fn spikes(s: &mut State) {
    use rtd6_mod::entity;
    let (id, pierce) = (rtd6_mod::field("projectile.id"), rtd6_mod::field("projectile.pierce"));
    for i in 0..GW * GH {
        let (spike, shown) = s.spikes[i];
        if spike == 0 || s.grid[i].0 & 1 == 0 { continue; }
        let (c, r) = (i % GW, i / GW);
        // (Gone: no id. A spike made this tick has an id but no pierce yet.)
        if entity::get(spike, id).is_none() { set_block(s, c, r, 0, None); continue; }
        if let Some(left) = entity::get(spike, pierce) {
            let total = VALUE[(s.grid[i].1 & 7) as usize];
            let st = stage((total - left).max(0.0), total);
            if st != shown { s.spikes[i].1 = st; show_cracks(c, r, 0, st); }
        }
    }
}
/// Whether the player's box at feet (x, y, z) overlaps a block.
fn blocked(s: &State, x: f64, y: f64, z: f64) -> bool {
    let (c0, c1) = (floor((x - HALF - X0) / B), floor((x + HALF - 0.001 - X0) / B));
    let (r0, r1) = (floor((z - HALF - Z0) / B), floor((z + HALF - 0.001 - Z0) / B));
    let (l0, l1) = (floor(y / B), floor((y + TALL - 0.001) / B));
    let mut c = c0;
    while c <= c1 {
        let mut r = r0;
        while r <= r1 {
            let mut l = l0;
            while l <= l1 {
                if c >= 0.0 && r >= 0.0 && l >= 0.0 && (c as usize) < GW && (r as usize) < GH && (l as i32) < LEVELS
                    && solid(s, c as usize, r as usize, l as i32) { return true; }
                l += 1.0;
            }
            r += 1.0;
        }
        c += 1.0;
    }
    false
}

/// What the crosshair is on: the first block within reach (its cell and the empty cell before
/// it), and where it meets open ground (none if a block is in the way), with the distance.
struct Sight { block: Option<((usize, usize, i32), Option<(usize, usize, i32)>)>, ground: Option<(f64, f64, f64)> }
fn sight(s: &State, p: usize) -> Sight {
    let m = &s.players[p];
    let (yaw, pitch) = (rad(m.yaw), rad(m.pitch));
    let d = (sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch));
    let e = (m.x, m.y + EYE, m.z);
    let mut prev = cell(e.0, e.1, e.2);
    let mut t = 0.0;
    while t < TOWER_REACH {
        t += 0.25;
        let p = (e.0 + d.0 * t, e.1 + d.1 * t, e.2 + d.2 * t);
        if p.1 <= 0.0 { return Sight { block: None, ground: Some((p.0, p.2, t)) }; }
        match cell(p.0, p.1, p.2) {
            Some(k) if solid(s, k.0, k.1, k.2) => return Sight { block: (t <= BLOCK_REACH).then_some((k, prev.filter(|q| *q != k))), ground: None },
            k => prev = k,
        }
    }
    Sight { block: None, ground: None }
}

// ---- UI --------------------------------------------------------------------------------------

/// A node with a rect at (x, y) from its parent's middle (canvas units), and its components.
fn node(f: &mut fmt::Formatter, name: &str, x: f64, y: f64, w: f64, h: f64) -> fmt::Result {
    write!(f, r#"{{"name":"{name}","active":true,"rect":{{"anchor_min":[0.5,0.5],"anchor_max":[0.5,0.5],"pos":[{x},{y}],"size":[{w},{h}],"pivot":[0.5,0.5],"scale":[1.0,1.0],"rot_z":0.0}},"#)
}
fn text(f: &mut fmt::Formatter, text: &str, size: f64, color: &str) -> fmt::Result {
    write!(f, r#""comps":[{{"type":"TextMeshProUGUI","enabled":true,"m_text":"{text}","m_fontSize":{size},"color":{color}}}],"children":[]}}"#)
}
/// A button: a green image with a caption.
struct Btn<'a> { name: &'a str, text: &'a str, x: f64, y: f64, w: f64, on: bool }
impl fmt::Display for Btn<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let c = if self.on { "[1.0,0.9,0.2,1.0]" } else { "[1.0,1.0,1.0,1.0]" };
        node(f, self.name, self.x, self.y, self.w, 120.0)?;
        write!(f, r#""comps":[{{"type":"Image","enabled":true,"sprite":"GreenBtnLong","m_Type":1,"color":{c}}},{{"type":"Button","enabled":true}}],"children":["#)?;
        node(f, "Caption", 0.0, 0.0, self.w, 100.0)?;
        text(f, self.text, 40.0, c)?;
        f.write_str("]}")
    }
}
/// A widget's root: an empty node at (x, y) from the anchor (ax, ay).
fn root(f: &mut fmt::Formatter, id: &str, name: &str, ax: f64, ay: f64, x: f64, y: f64) -> fmt::Result {
    write!(f, r#"{{"op":"ui","widget":{{"id":"{id}","modal":false,"tree":{{"name":"{name}","active":true,"rect":{{"anchor_min":[{ax},{ay}],"anchor_max":[{ax},{ay}],"pos":[{x},{y}],"size":[10.0,10.0],"pivot":[0.5,0.5],"scale":[1.0,1.0],"rot_z":0.0}},"comps":[],"children":["#)
}
struct Hotbar<'a>(&'a State);
impl fmt::Display for Hotbar<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let s = &self.0.players[self.0.ui];
        root(f, "hotbar", "Hotbar", 0.5, 0.0, -300.0, 90.0)?;
        for i in 0..SLOTS {
            let (mut name, mut label) = (Small::default(), Small::default());
            let _ = write!(name, "S{i}");
            let _ = write!(label, "{} {} ${}", i + 1, BLOCKS[i].1, VALUE[i]);
            write!(f, "{}{}", if i > 0 { "," } else { "" }, Btn { name: name.as_str(), text: label.as_str(), x: (i as f64 - 3.5) * 330.0, y: 0.0, w: 320.0, on: i == s.slot })?;
        }
        f.write_str(r#"]},"actions":{"#)?;
        for i in 0..SLOTS { write!(f, r#"{}"S{i}":"on_slot_{i}""#, if i > 0 { "," } else { "" })?; }
        f.write_str("}}}")
    }
}
/// The crosshair, at the map view's middle (where a locked pointer clicks).
struct Crosshair;
impl fmt::Display for Crosshair {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        root(f, "crosshair", "Crosshair", 0.5, 0.5, -300.0, 0.0)?;
        node(f, "Plus", 0.0, 0.0, 200.0, 200.0)?;
        text(f, "+", 110.0, "[1.0,1.0,1.0,0.9]")?;
        f.write_str("]}}}")
    }
}
/// A short string built with `write!`.
struct Small { b: [u8; 80], n: usize }
impl Default for Small { fn default() -> Self { Small { b: [0; 80], n: 0 } } }
impl Small { fn as_str(&self) -> &str { core::str::from_utf8(&self.b[..self.n]).unwrap_or("") } }
impl fmt::Write for Small {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let n = s.len().min(self.b.len() - self.n);
        self.b[self.n..self.n + n].copy_from_slice(&s.as_bytes()[..n]);
        self.n += n;
        Ok(())
    }
}
fn show_hotbar(s: &State) { send(format_args!("{}", Hotbar(s))); }
/// Player `p` switches to the game's own camera (`stock`), or back to their eye.
fn set_stock(s: &mut State, p: usize, stock: bool) {
    let m = &mut s.players[p];
    m.stock = stock;
    m.free = false;
    m.held = 0;
    if stock {
        camera::reset(Some(p as u32));
        camera::pointer_lock(false, Some(p as u32));
    } else {
        camera::pointer_lock(true, Some(p as u32));
        send_camera(s, p, true);
    }
}
/// Player `p` frees the pointer (`free`) or takes it back.
fn set_free(s: &mut State, p: usize, free: bool) {
    if s.players[p].stock { return; }
    s.players[p].free = free;
    camera::pointer_lock(!free, Some(p as u32));
    send_camera(s, p, true);
}
/// Player `p` picks hotbar slot `i`.
fn pick_slot_of(s: &mut State, p: usize, i: usize) {
    s.players[p].slot = i % SLOTS;
    s.ui = p;
    show_hotbar(s);
}
// (Widget buttons: for the player the widget shows.)
fn pick_slot(i: usize) { let s = state(); let p = s.ui; pick_slot_of(s, p, i); }

macro_rules! exports {
    ($f:ident: $($name:ident = $i:expr),*) => { $(#[unsafe(no_mangle)] pub extern "C" fn $name() { $f($i) })* };
}
exports!(pick_slot: on_slot_0 = 0, on_slot_1 = 1, on_slot_2 = 2, on_slot_3 = 3, on_slot_4 = 4, on_slot_5 = 5, on_slot_6 = 6, on_slot_7 = 7);
// ---- hands -----------------------------------------------------------------------------------

fn place(s: &mut State, p: usize) {
    let item = s.players[p].slot;
    let l = sight(s, p);
    let target = match l.block {
        Some((_, before)) => before,
        None => l.ground.filter(|g| g.2 <= BLOCK_REACH).and_then(|(x, z, _)| cell(x, 0.5, z)),
    };
    let Some((c, r, lv)) = target else { return };
    if solid(s, c, r, lv) { return; }
    // Not inside a player.
    s.grid[r * GW + c].0 |= 1 << lv;
    let inside = s.players.iter().any(|m| blocked(s, m.x, m.y, m.z));
    s.grid[r * GW + c].0 &= !(1 << lv);
    // $5 from the placing player (`ctx::cash` and `cash` are theirs in co-op).
    let cost = VALUE[item];
    if inside || rtd6_mod::ctx::cash() < cost { return; }
    if set_block(s, c, r, lv, Some(item as u32)) { send(format_args!(r#"{{"op":"cash","amount":{}}}"#, -cost)); }
}
/// Player `p` mines the block they look at and gets back what's left of its value: all of it
/// above the ground, the pops its spikes have left on the ground (so used spikes aren't refunded).
fn break_block(s: &mut State, p: usize) {
    let Some(((c, r, lv), _)) = sight(s, p).block else { return };
    let i = r * GW + c;
    let value = VALUE[((s.grid[i].1 >> (3 * lv)) & 7) as usize];
    let left = if lv == 0 && s.spikes[i].0 != 0 {
        // (Spikes made this tick have no pierce to read yet: all of it.)
        rtd6_mod::entity::get(s.spikes[i].0, rtd6_mod::field("projectile.pierce")).map_or(value, |v| floor(v.clamp(0.0, value)))
    } else { value };
    set_block(s, c, r, lv, None);
    if left > 0.0 { send(format_args!(r#"{{"op":"cash","amount":{left}}}"#)); }
}

fn bit(code: u32) -> u32 {
    match code { K_W => 1, K_A => 2, K_S => 4, K_D => 8, K_SPACE => 256, K_LCTRL | K_RCTRL => 512, _ => 0 }
}

#[unsafe(no_mangle)]
pub extern "C" fn on_key() {
    let s = state();
    let p = who(s);
    let code = input::key();
    match input::action() {
        input::DOWN => {
            s.players[p].held |= bit(code);
            match code {
                K_E => { let free = !s.players[p].free; set_free(s, p, free) }
                K_F => { let stock = !s.players[p].stock; set_stock(s, p, stock) }
                31..=38 => pick_slot_of(s, p, code as usize - 31),
                _ => {}
            }
        }
        input::UP => s.players[p].held &= !bit(code),
        _ => {}
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn on_mouse() {
    let s = state();
    let p = who(s);
    match (input::action(), input::button()) {
        (input::DOWN, Some(b)) if !s.players[p].free && !s.players[p].stock => {
            // Take the pointer again (Escape frees it); clicks land on the crosshair. (Freed with
            // E, clicks are the game's until E.)
            camera::pointer_lock(true, Some(p as u32));
            // (This event's look: this player's input up to the click.)
            let (yaw, pitch) = (input::look_yaw(), input::look_pitch());
            if yaw != 0.0 || pitch != 0.0 { s.players[p].yaw = yaw; s.players[p].pitch = pitch; }
            match b { input::RIGHT => place(s, p), input::LEFT | input::MIDDLE => break_block(s, p), _ => {} }
        }
        (input::WHEEL, _) if !s.players[p].stock => {
            let (w, slot) = (input::wheel_y(), s.players[p].slot);
            if w > 0.0 { pick_slot_of(s, p, slot + SLOTS - 1); } else if w < 0.0 { pick_slot_of(s, p, slot + 1); }
        }
        _ => {}
    }
}

// ---- each tick -------------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    let s = state();
    if !s.started {
        s.started = true;
        // Side by side, a block apart.
        for (p, m) in s.players.iter_mut().enumerate() { m.x = (p as f64 - 1.5) * 2.0 * B; }
        s.players[0].active = true;
        show_hotbar(s);
        send(format_args!("{}", Crosshair));
        camera::pointer_lock(true, None);
        for p in 0..PLAYERS { send_camera(s, p, true); }
    }
    #[cfg(feature = "selftest")]
    selftest_tick(s);
    spikes(s);
    let looks = get_number("event.look_yaw").is_some();
    for p in 0..PLAYERS {
        // Their look, once their mouse has moved it (before that, ours: the start snap).
        if looks && !s.players[p].free && !s.players[p].stock {
            let (yaw, pitch) = input::look(p as u32);
            if yaw != 0.0 || pitch != 0.0 { s.players[p].yaw = yaw; s.players[p].pitch = pitch; }
        }
        step(s, p);
        if s.players[p].active { show_body(s, p); }
        send_camera(s, p, false);
    }
    // The view for the gold shine (assets/shaders/glass.glsl): yaw and pitch (radians), and
    // tan(fov / 2). One uniform for every screen, so in co-op it's player 1's view.
    let m = &s.players[0];
    rtd6_mod::shader::uniform("Look", [rad(m.yaw) as f32, rad(m.pitch) as f32, TAN_HALF_FOV as f32, 0.0]);
}

/// One tick of player `p`'s walking, jumping and falling.
fn step(s: &mut State, p: usize) {
    let mut m = s.players[p];
    let h = if m.stock { 0 } else { m.held };
    let key = |b: u32| (h & b != 0) as i32 as f64;
    // Walk: forward (sin yaw, cos yaw), right (cos yaw, -sin yaw); diagonals no faster.
    let yaw = rad(m.yaw);
    let (f, r) = (key(1) - key(4), key(8) - key(2));
    let len = rtd6_mod::sqrt(f * f + r * r).max(1.0);
    let speed = if h & 512 != 0 && f > 0.0 { SPRINT } else { WALK };
    let (dx, dz) = ((sin(yaw) * f + cos(yaw) * r) / len * speed, (cos(yaw) * f - sin(yaw) * r) / len * speed);
    let nx = (m.x + dx).clamp(-175.0, 175.0);
    if !blocked(s, nx, m.y, m.z) { m.x = nx; }
    let nz = (m.z + dz).clamp(-135.0, 135.0);
    if !blocked(s, m.x, m.y, nz) { m.z = nz; }
    if h & 256 != 0 && m.ground { m.vy = JUMP; m.ground = false; }
    m.vy -= GRAVITY;
    let ny = m.y + m.vy;
    if ny <= 0.0 { m.y = 0.0; m.vy = 0.0; m.ground = true; }
    else if blocked(s, m.x, ny, m.z) {
        // Landed on a block (stand on its top), or bumped one overhead.
        if m.vy < 0.0 { m.y = floor(ny / B + 1.0) * B; m.ground = true; }
        m.vy = 0.0;
    } else { m.y = ny; m.ground = false; }
    s.players[p] = m;
}

// ---- self test (cargo build --features selftest): builds, walks and places on its own -------

#[cfg(feature = "selftest")]
fn selftest_setup(s: &mut State) {
    // A wall of every block type ahead (even types two high), and a pillar.
    for t in 0..8u32 { let c = 18 + t as usize; set_block(s, c, 9, 0, Some(t)); if t % 2 == 0 { set_block(s, c, 9, 1, Some(t)); } }
    set_block(s, 26, 7, 0, Some(2)); set_block(s, 26, 7, 1, Some(5)); set_block(s, 26, 7, 2, Some(7));
    // Player 1 ahead of player 0, facing them; player 2 beside them, facing right (+x).
    let q = &mut s.players[1]; q.active = true; q.x = -24.0; q.z = -72.0; q.yaw = 180.0;
    let q = &mut s.players[2]; q.active = true; q.x = -8.0; q.z = -72.0; q.yaw = 90.0;
}
#[cfg(feature = "selftest")]
fn selftest_tick(s: &mut State) {
    // (The wall a tick after the start, so one call doesn't do both: the Wasm fuel per call.)
    static mut CALLS: u32 = 0;
    unsafe { CALLS += 1; if CALLS == 2 { selftest_setup(s); } }
    match rtd6_mod::ctx::tick() as u64 {
        90 => { s.players[0].slot = 4; show_hotbar(s); s.players[0].pitch = -40.0; place(s, 0); s.players[0].pitch = -12.0; set_free(s, 0, true); }
        100 => { s.players[0].yaw = 15.0; s.players[0].pitch = -5.0; send_camera(s, 0, true); }
        _ => {}
    }
}
