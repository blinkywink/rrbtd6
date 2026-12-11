// First Person, the Rhai twin of tools/mod_examples/first-person/src/lib.rs (same rules, same art
// and shader; for comparing the two script engines). Bloons from the player's eye, Minecraft style:
// one body per co-op player (walk, sprint, jump, collide), blocks from a hotbar (props), ground
// blocks are road spikes worth their price (template "spikes"), cracks, refunds, E frees the mouse,
// F the game's own camera. State lives in `this`: the grid only where there are blocks ("c,r" ->
// [level mask, types]), the spikes by column, the four players.

fn names() { ["grass", "dirt", "stone", "planks", "log", "brick", "glass", "gold"] }
fn labels() { ["Grass", "Dirt", "Stone", "Planks", "Log", "Brick", "Glass", "Gold"] }
// Cost and pops, left to right.
fn values() { [1, 2, 5, 10, 25, 50, 100, 200] }
// Grid: 44 x 34 columns of 8 from (-176, -136), 8 levels; at most 256 blocks.
// Player: half width 2.4, 14.4 tall, eye 13; walk 0.57, sprint 0.75 a tick; jump 1.2; gravity 0.071.

fn cell(x, y, z) {
    let c = floor((x + 176.0) / 8.0);
    let r = floor((z + 136.0) / 8.0);
    let l = floor(y / 8.0);
    if c < 0.0 || r < 0.0 || l < 0.0 || c >= 44.0 || r >= 34.0 || l >= 8.0 { return (); }
    [c.to_int(), r.to_int(), l.to_int()]
}
fn key(c, r) { `${c},${r}` }

// ---- state ------------------------------------------------------------------------------------

fn start() {
    this.grid = #{};
    this.spikes = #{};
    this.blocks = 0;
    this.ui = 0;
    this.out = [];
    this.pl = [];
    for p in 0..4 {
        this.pl.push(#{x: (to_float(p) - 1.5) * 16.0, y: 0.0, z: -90.0, vy: 0.0, ground: true, yaw: 0.0, pitch: -12.0,
                       held: 0, slot: 0, free: false, stock: false, active: p == 0, shown: [1e9, 1e9, 1e9, 1e9]});
    }
    this.started = true;
    this.hotbar();
    this.out.push(crosshair());
    this.out.push(#{op: "pointer_lock", on: true});
    for p in 0..4 { this.camera(p, true); }
}

fn solid(c, r, l) {
    let k = key(c, r);
    if !this.grid.contains(k) { return false; }
    (this.grid[k][0] & (1 << l)) != 0
}

// ---- camera -----------------------------------------------------------------------------------

fn camera(p, snap) {
    let m = this.pl[p];
    if m.stock { return; }
    let c = #{op: "camera", eye: [m.x, m.y + 13.0, m.z], fov: 70.0, near: 2.35, player: p, blend_ticks: 0};
    if snap || m.free { c.yaw = m.yaw; c.pitch = m.pitch; }
    if !m.free { c.mode = "look"; c.sensitivity = 0.15; c.pitch_min = -89.0; c.pitch_max = 89.0; }
    this.out.push(c);
}

// ---- blocks -----------------------------------------------------------------------------------

fn center(c, r) { [-176.0 + (to_float(c) + 0.5) * 8.0, -136.0 + (to_float(r) + 0.5) * 8.0] }
fn show_cracks(c, r, l, stage) {
    let at = center(c, r);
    if stage == 0 { this.out.push(#{op: "remove_prop", id: `k${c}_${r}_${l}`}); return; }
    this.out.push(#{op: "prop", id: `k${c}_${r}_${l}`, asset: `mod:first-person-rhai/crack_${stage}`,
                    pos: [at[0], to_float(l) * 8.0, at[1]], rot: 90.0, scale: 1.01});
}
// Puts a block of type t in a cell, or takes it out (t == -1); false if there's no room.
fn set_block(c, r, l, t) {
    let k = key(c, r);
    let g = if this.grid.contains(k) { this.grid[k] } else { [0, 0] };
    let had = (g[0] & (1 << l)) != 0;
    let at = center(c, r);
    if t >= 0 {
        if !had && this.blocks >= 256 { return false; }
        if !had { this.blocks += 1; }
        g[0] = g[0] | (1 << l);
        g[1] = (g[1] & (-1 ^ (7 << (3 * l)))) | (t << (3 * l));
        if l == 0 && !had {
            let spike = spawn_projectile("spikes", at[0], at[1], 0.0);
            if spike != 0 {
                set(spike, "projectile.remaining", 1000000.0);
                set(spike, "projectile.pierce", to_float(values()[t]));
            }
            this.spikes[k] = [spike, 0];
        }
        this.out.push(#{op: "prop", id: `b${c}_${r}_${l}`, asset: `mod:first-person-rhai/block_${names()[t]}`,
                        pos: [at[0], to_float(l) * 8.0, at[1]], rot: 90.0});
    } else {
        if !had { return true; }
        this.blocks -= 1;
        g[0] = g[0] & (-1 ^ (1 << l));
        if l == 0 && this.spikes.contains(k) {
            let spike = this.spikes[k][0];
            if spike != 0 { set(spike, "projectile.remaining", 0.0); }
            this.spikes.remove(k);
            this.show_cracks(c, r, 0, 0);
        }
        this.out.push(#{op: "remove_prop", id: `b${c}_${r}_${l}`});
    }
    if g[0] == 0 { this.grid.remove(k); } else { this.grid[k] = g; }
    true
}
// Whether a player's box at feet (x, y, z) overlaps a block.
fn blocked(x, y, z) {
    let c0 = floor((x - 2.4 + 176.0) / 8.0).to_int();
    let c1 = floor((x + 2.4 - 0.001 + 176.0) / 8.0).to_int();
    let r0 = floor((z - 2.4 + 136.0) / 8.0).to_int();
    let r1 = floor((z + 2.4 - 0.001 + 136.0) / 8.0).to_int();
    let l0 = floor(y / 8.0).to_int();
    let l1 = floor((y + 14.4 - 0.001) / 8.0).to_int();
    for c in c0..c1 + 1 {
        for r in r0..r1 + 1 {
            let k = key(c, r);
            if !this.grid.contains(k) { continue; }
            let mask = this.grid[k][0];
            for l in l0..l1 + 1 { if l >= 0 && l < 8 && (mask & (1 << l)) != 0 { return true; } }
        }
    }
    false
}
// What player p's crosshair is on: #{block: [c, r, l] or (), before: the empty cell before it,
// ground: [x, z, distance] or ()}, within 40.
fn sight(p) {
    let m = this.pl[p];
    let yaw = m.yaw * PI() / 180.0;
    let pitch = m.pitch * PI() / 180.0;
    let d = [sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch)];
    let e = [m.x, m.y + 13.0, m.z];
    let prev = cell(e[0], e[1], e[2]);
    let t = 0.0;
    while t < 40.0 {
        t += 0.25;
        let px = e[0] + d[0] * t;
        let py = e[1] + d[1] * t;
        let pz = e[2] + d[2] * t;
        if py <= 0.0 { return #{block: (), before: (), ground: [px, pz, t]}; }
        let k = cell(px, py, pz);
        if k != () && this.solid(k[0], k[1], k[2]) {
            let before = if prev != () && prev != k { prev } else { () };
            return #{block: k, before: before, ground: ()};
        }
        prev = k;
    }
    #{block: (), before: (), ground: ()}
}

// ---- road spikes ------------------------------------------------------------------------------

fn stage(used, total) { if used < 0.5 { 0 } else if used <= total * 0.5 { 1 } else { 2 } }
// Each ground block's cracks follow its spikes' pierce left; used up (gone), the block breaks.
fn spikes() {
    let gone = [];
    for k in this.spikes.keys() {
        let s = this.spikes[k];
        if s[0] == 0 { continue; }
        let cr = k.split(",");
        let c = parse_int(cr[0]);
        let r = parse_int(cr[1]);
        if get(s[0], "projectile.id") == () { gone.push([c, r]); continue; }
        let left = get(s[0], "projectile.pierce");
        if left == () { continue; }
        let total = to_float(values()[this.grid[k][1] & 7]);
        let used = total - left;
        let st = stage(if used < 0.0 { 0.0 } else { used }, total);
        if st != s[1] { this.spikes[k] = [s[0], st]; this.show_cracks(c, r, 0, st); }
    }
    for g in gone { this.set_block(g[0], g[1], 0, -1); }
}

// ---- UI ---------------------------------------------------------------------------------------

fn rect(ax, ay, x, y, w, h) {
    #{anchor_min: [ax, ay], anchor_max: [ax, ay], pos: [x, y], size: [w, h], pivot: [0.5, 0.5], scale: [1.0, 1.0], rot_z: 0.0}
}
fn btn(name, text, x, y, w, on) {
    let col = if on { [1.0, 0.9, 0.2, 1.0] } else { [1.0, 1.0, 1.0, 1.0] };
    #{name: name, active: true, rect: rect(0.5, 0.5, x, y, w, 120.0),
      comps: [#{type: "Image", enabled: true, sprite: "GreenBtnLong", m_Type: 1, color: col}, #{type: "Button", enabled: true}],
      children: [#{name: "Caption", active: true, rect: rect(0.5, 0.5, 0.0, 0.0, w, 100.0),
                   comps: [#{type: "TextMeshProUGUI", enabled: true, m_text: text, m_fontSize: 40.0, color: col}], children: []}]}
}
fn hotbar() {
    let m = this.pl[this.ui];
    let kids = [];
    let actions = #{};
    for i in 0..8 {
        kids.push(btn(`S${i}`, `${i + 1} ${labels()[i]} $` + values()[i], (to_float(i) - 3.5) * 330.0, 0.0, 320.0, i == m.slot));
        actions[`S${i}`] = `on_slot_${i}`;
    }
    this.out.push(#{op: "ui", widget: #{id: "hotbar", modal: false, actions: actions,
        tree: #{name: "Hotbar", active: true, rect: rect(0.5, 0.0, -300.0, 90.0, 10.0, 10.0), comps: [], children: kids}}});
}
fn crosshair() {
    #{op: "ui", widget: #{id: "crosshair", modal: false, actions: #{},
        tree: #{name: "Crosshair", active: true, rect: rect(0.5, 0.5, -300.0, 0.0, 10.0, 10.0), comps: [],
                children: [#{name: "Plus", active: true, rect: rect(0.5, 0.5, 0.0, 0.0, 200.0, 200.0),
                             comps: [#{type: "TextMeshProUGUI", enabled: true, m_text: "+", m_fontSize: 110.0, color: [1.0, 1.0, 1.0, 0.9]}], children: []}]}}}
}
fn pick_slot(p, i) {
    this.pl[p].slot = i % 8;
    this.ui = p;
    this.hotbar();
}
fn slot_event(i) {
    this.out = [];
    let p = this.ui;
    this.pick_slot(p, i);
    let out = this.out; this.out = []; out
}
fn on_slot_0(ctx) { this.slot_event(0) }
fn on_slot_1(ctx) { this.slot_event(1) }
fn on_slot_2(ctx) { this.slot_event(2) }
fn on_slot_3(ctx) { this.slot_event(3) }
fn on_slot_4(ctx) { this.slot_event(4) }
fn on_slot_5(ctx) { this.slot_event(5) }
fn on_slot_6(ctx) { this.slot_event(6) }
fn on_slot_7(ctx) { this.slot_event(7) }

fn set_free(p, free) {
    if this.pl[p].stock { return; }
    this.pl[p].free = free;
    this.out.push(#{op: "pointer_lock", on: !free, player: p});
    this.camera(p, true);
}
fn set_stock(p, stock) {
    this.pl[p].stock = stock;
    this.pl[p].free = false;
    this.pl[p].held = 0;
    if stock {
        this.out.push(#{op: "camera_reset", player: p});
        this.out.push(#{op: "pointer_lock", on: false, player: p});
    } else {
        this.out.push(#{op: "pointer_lock", on: true, player: p});
        this.camera(p, true);
    }
}

// ---- hands ------------------------------------------------------------------------------------

fn place(p, cash) {
    let item = this.pl[p].slot;
    let s = this.sight(p);
    let target = if s.block != () { s.before } else if s.ground != () { cell(s.ground[0], 0.5, s.ground[1]) } else { () };
    if target == () || this.solid(target[0], target[1], target[2]) { return; }
    // Not inside a player.
    let k = key(target[0], target[1]);
    let saved = if this.grid.contains(k) { this.grid[k] } else { () };
    let g = if saved == () { [0, 0] } else { saved };
    this.grid[k] = [g[0] | (1 << target[2]), g[1]];
    let inside = false;
    for m in this.pl { if this.blocked(m.x, m.y, m.z) { inside = true; } }
    if saved == () { this.grid.remove(k); } else { this.grid[k] = saved; }
    let cost = to_float(values()[item]);
    if inside || cash < cost { return; }
    if this.set_block(target[0], target[1], target[2], item) { this.out.push(#{op: "cash", amount: -cost}); }
}
// Mines the block and gives back what's left of it (ground: the pops its spikes have left).
fn break_block(p) {
    let s = this.sight(p);
    if s.block == () { return; }
    let b = s.block;
    let k = key(b[0], b[1]);
    let value = to_float(values()[(this.grid[k][1] >> (3 * b[2])) & 7]);
    let left = value;
    if b[2] == 0 && this.spikes.contains(k) && this.spikes[k][0] != 0 {
        let v = get(this.spikes[k][0], "projectile.pierce");
        if v != () { left = floor(if v < 0.0 { 0.0 } else if v > value { value } else { v }); }
    }
    this.set_block(b[0], b[1], b[2], -1);
    if left > 0.0 { this.out.push(#{op: "cash", amount: left}); }
}

fn bit(k) {
    switch k { "W" => 1, "A" => 2, "S" => 4, "D" => 8, "Space" => 256, "LeftCtrl" => 512, "RightCtrl" => 512, _ => 0 }
}

fn on_key(ctx) {
    if this.started != true { return []; }
    this.out = [];
    let e = ctx.event;
    let p = e.player;
    this.pl[p].active = true;
    if e.action == "down" {
        this.pl[p].held = this.pl[p].held | bit(e.key);
        if e.key == "E" { this.set_free(p, !this.pl[p].free); }
        else if e.key == "F" { this.set_stock(p, !this.pl[p].stock); }
        else if e.code >= 31 && e.code <= 38 { this.pick_slot(p, e.code - 31); }
    } else if e.action == "up" {
        this.pl[p].held = this.pl[p].held & (-1 ^ bit(e.key));
    }
    let out = this.out; this.out = []; out
}

fn on_mouse(ctx) {
    if this.started != true { return []; }
    this.out = [];
    let e = ctx.event;
    let p = e.player;
    this.pl[p].active = true;
    let m = this.pl[p];
    if e.action == "down" && e.button != "" && !m.free && !m.stock {
        this.out.push(#{op: "pointer_lock", on: true, player: p});
        if e.look_yaw != 0.0 || e.look_pitch != 0.0 { this.pl[p].yaw = e.look_yaw; this.pl[p].pitch = e.look_pitch; }
        if e.button == "right" { this.place(p, ctx.cash); } else { this.break_block(p); }
    } else if e.action == "wheel" && !m.stock {
        if e.wheel_y > 0.0 { this.pick_slot(p, m.slot + 7); } else if e.wheel_y < 0.0 { this.pick_slot(p, m.slot + 1); }
    }
    let out = this.out; this.out = []; out
}

// ---- each tick --------------------------------------------------------------------------------

// One tick of player p's walking, jumping and falling.
fn step(p) {
    let m = this.pl[p];
    let h = if m.stock { 0 } else { m.held };
    let f = (if (h & 1) != 0 { 1.0 } else { 0.0 }) - (if (h & 4) != 0 { 1.0 } else { 0.0 });
    let r = (if (h & 8) != 0 { 1.0 } else { 0.0 }) - (if (h & 2) != 0 { 1.0 } else { 0.0 });
    let yaw = m.yaw * PI() / 180.0;
    let len = sqrt(f * f + r * r);
    if len < 1.0 { len = 1.0; }
    let speed = if (h & 512) != 0 && f > 0.0 { 0.75 } else { 0.57 };
    let dx = (sin(yaw) * f + cos(yaw) * r) / len * speed;
    let dz = (cos(yaw) * f - sin(yaw) * r) / len * speed;
    let nx = m.x + dx; if nx < -175.0 { nx = -175.0; } if nx > 175.0 { nx = 175.0; }
    if !this.blocked(nx, m.y, m.z) { m.x = nx; }
    let nz = m.z + dz; if nz < -135.0 { nz = -135.0; } if nz > 135.0 { nz = 135.0; }
    if !this.blocked(m.x, m.y, nz) { m.z = nz; }
    if (h & 256) != 0 && m.ground { m.vy = 1.2; m.ground = false; }
    m.vy -= 0.071;
    let ny = m.y + m.vy;
    if ny <= 0.0 { m.y = 0.0; m.vy = 0.0; m.ground = true; }
    else if this.blocked(m.x, ny, m.z) {
        if m.vy < 0.0 { m.y = floor(ny / 8.0 + 1.0) * 8.0; m.ground = true; }
        m.vy = 0.0;
    } else { m.y = ny; m.ground = false; }
    this.pl[p] = m;
}
// Puts player p's model where they stand, facing where they look, if it moved.
fn show_body(p) {
    let m = this.pl[p];
    let now = [m.x, m.y, m.z, m.yaw];
    let moved = false;
    for i in 0..4 { if abs(now[i] - m.shown[i]) >= 0.01 { moved = true; } }
    if !moved { return; }
    this.pl[p].shown = now;
    this.out.push(#{op: "prop", id: `player${p}`, asset: `mod:first-person-rhai/player_${p}`, pos: [m.x, m.y, m.z], rot: 90.0 - m.yaw});
}

fn on_tick(ctx) {
    this.out = [];
    if this.started != true { this.start(); }
    this.bench(ctx);
    this.spikes();
    let looks = if ctx.event != () && ctx.event.looks != () { ctx.event.looks } else { () };
    for p in 0..4 {
        let m = this.pl[p];
        if looks != () && !m.free && !m.stock {
            let l = looks[p];
            if l[0] != 0.0 || l[1] != 0.0 { this.pl[p].yaw = l[0]; this.pl[p].pitch = l[1]; }
        }
        this.step(p);
        if this.pl[p].active { this.show_body(p); }
        this.camera(p, false);
    }
    // The view for the gold shine (one for every screen: player 1's).
    let m = this.pl[0];
    shader_uniform("Look", [m.yaw * PI() / 180.0, m.pitch * PI() / 180.0, 0.7002075, 0.0]);
    let out = this.out; this.out = []; out
}

// The engine-speed benchmark (bench.py turns it on): the same as the Wasm build's.
fn bench(ctx) {}
