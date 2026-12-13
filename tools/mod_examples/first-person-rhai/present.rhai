// First Person (Rhai presentation module): the Rhai twin of tools/mod_examples/first-person's
// presentation module. This machine only, every rendered frame, never hashed. The sim module is the
// same Wasm one (a Rhai sim script cannot have a presentation module: it has no `publish` or
// `to_present`). A Rhai module has 5,000 operations a frame, so this one is smaller than the Wasm
// one: the same predicted walk (the sim's `step` ported operation for operation, so both reach the
// same bits), the hotbar, crosshair and hints, the shader's view, E / F / digit keys, the eye and the
// pointer lock, and the dust / crate-break effect where a block is placed or taken out (`spawn_effect`
// on the sim's block message, this machine only); no line saying what the crosshair is on and no selection frame on it (that is a
// 560-step ray), and a body the sim disagrees with is not replayed but waited for (see `hold`).
//
// The world the sim publishes: 4 players of 56 bytes (x, y, z, vy f64; yaw, pitch f32; the last seq
// applied u32; cash f32; ground, mode, hotbar slot, playing: bytes), 8 bytes, then 44 x 34 columns of
// 5 bytes (level mask, 3 type bytes, spikes left). A move message: [1][seq u32][mode][pick] and
// segments of [ticks][held keys][yaw f32][pitch f32] (first_person_shared/src/lib.rs).

// sin and floor exactly as the sim runs them (a polynomial: the library's sin differs by 4e-6).
fn psin(x) {
    let tau = 6.283185307179586;
    let pi = 3.141592653589793;
    x = x % tau;
    if x > pi { x -= tau; }
    if x < -pi { x += tau; }
    if x > pi / 2.0 { x = pi - x; }
    if x < -pi / 2.0 { x = -pi - x; }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0))))
}

// Whether the player's box at feet (x, y, z) overlaps a block of the published world `g`.
fn blocked(g, x, y, z) {
    let c0 = ((x - 2.4 + 176.0) / 8.0).floor().to_int();
    let c1 = ((x + 2.4 - 0.001 + 176.0) / 8.0).floor().to_int();
    let r0 = ((z - 2.4 + 136.0) / 8.0).floor().to_int();
    let r1 = ((z + 2.4 - 0.001 + 136.0) / 8.0).floor().to_int();
    let l0 = (y / 8.0).floor().to_int();
    let l1 = ((y + 14.4 - 0.001) / 8.0).floor().to_int();
    for c in c0..=c1 {
        if c < 0 || c >= 44 { continue; }
        for r in r0..=r1 {
            if r < 0 || r >= 34 { continue; }
            let m = g[232 + (r * 44 + c) * 5];
            if m == 0 { continue; }
            for l in l0..=l1 {
                if l >= 0 && l < 8 && (m & (1 << l)) != 0 { return true; }
            }
        }
    }
    false
}

// One tick of walking, jumping and falling for `this` body (x, y, z, vy, ground) with these held
// keys (1 W, 2 A, 4 S, 8 D, 16 jump, 32 sprint) facing yaw (degrees).
fn advance(g, held, yaw) {
    let f = (if (held & 1) != 0 { 1.0 } else { 0.0 }) - (if (held & 4) != 0 { 1.0 } else { 0.0 });
    let r = (if (held & 8) != 0 { 1.0 } else { 0.0 }) - (if (held & 2) != 0 { 1.0 } else { 0.0 });
    let len = if f != 0.0 && r != 0.0 { 1.4142135623730951 } else { 1.0 };
    let speed = if (held & 32) != 0 && f > 0.0 { 0.75 } else { 0.57 };
    let a = yaw * 3.141592653589793 / 180.0;
    let s = psin(a);
    let c = psin(a + 1.5707963267948966);
    let dx = (s * f + c * r) / len * speed;
    let dz = (c * f - s * r) / len * speed;
    let nx = this.x + dx;
    if nx < -175.0 { nx = -175.0; }
    if nx > 175.0 { nx = 175.0; }
    if !blocked(g, nx, this.y, this.z) { this.x = nx; }
    let nz = this.z + dz;
    if nz < -135.0 { nz = -135.0; }
    if nz > 135.0 { nz = 135.0; }
    if !blocked(g, this.x, this.y, nz) { this.z = nz; }
    if (held & 16) != 0 && this.ground { this.vy = 1.2; this.ground = false; }
    this.vy -= 0.071;
    let ny = this.y + this.vy;
    if ny <= 0.0 {
        this.y = 0.0; this.vy = 0.0; this.ground = true;
    } else if blocked(g, this.x, ny, this.z) {
        // Landed on a block (stand on its top), or bumped one overhead.
        if this.vy < 0.0 { this.y = (ny / 8.0 + 1.0).floor() * 8.0; this.ground = true; }
        this.vy = 0.0;
    } else {
        this.y = ny; this.ground = false;
    }
}

// The keys held now, as a segment's bits.
fn held_keys() {
    let h = 0;
    if key_held(23) { h |= 1; }
    if key_held(1) { h |= 2; }
    if key_held(19) { h |= 4; }
    if key_held(4) { h |= 8; }
    if key_held(60) { h |= 16; }
    if key_held(122) || key_held(123) { h |= 32; }
    h
}

// A move message: unsent segments ([ticks, held, yaw, pitch]) with the mode and a hotbar pick.
fn encode(seq, mode, pick, segs) {
    let b = blob(7 + 10 * segs.len(), 0);
    b[0] = 1;
    b.write_le(1, 4, seq);
    b[5] = mode;
    b[6] = pick;
    let at = 7;
    for s in segs {
        b[at] = s[0];
        b[at + 1] = s[1];
        b.write_le(at + 2, 4, f32_bits(s[2]));
        b.write_le(at + 6, 4, f32_bits(s[3]));
        at += 10;
    }
    b
}

// f32 from and to its bits (Rhai's blob float access reads and writes f64 bytes). The look the game
// gives is a widened f32, so the bits are exact and the sim reads the very value stepped here.
fn f32_from(bits) {
    let sign = if (bits & 0x80000000) != 0 { -1.0 } else { 1.0 };
    let e = (bits >> 23) & 255;
    let m = bits & 8388607;
    if e == 0 { return sign * m * 1.401298464324817e-45; }
    let v = 1.0 + m / 8388608.0;
    let k = e - 127;
    while k > 0 { v *= 2.0; k -= 1; }
    while k < 0 { v /= 2.0; k += 1; }
    sign * v
}
fn f32_bits(v) {
    if v == 0.0 { return 0; }
    let sign = 0;
    let a = v;
    if v < 0.0 { sign = 0x80000000; a = -v; }
    let e = 0;
    while a >= 2.0 { a /= 2.0; e += 1; }
    while a < 1.0 { a *= 2.0; e -= 1; }
    sign | ((e + 127) << 23) | ((a - 1.0) * 8388608.0).round().to_int()
}

// The players' models as props of this machine: the other players where the sim has them, and this
// player's own only in the game's own camera (F), where their predicted body is. (In first person the eye
// walks ahead of the sim, so a body drawn at the confirmed place would fill the view walking backward.)
fn bodies(w, slot) {
    if this.bshown == () { this.bshown = [[], [], [], []]; }
    for p in 0..4 {
        let on = false;
        let x = 0.0; let y = 0.0; let z = 0.0; let yaw = 0.0;
        if p == slot {
            on = (this.mode & 2) != 0;
            x = this.x; y = this.y; z = this.z; yaw = this.yaw;
        } else {
            let at = p * 56;
            on = w[at + 51] != 0;
            x = w.parse_le_float(at, 8); y = w.parse_le_float(at + 8, 8); z = w.parse_le_float(at + 16, 8);
            yaw = f32_from(w.parse_le_int(at + 32, 4));
        }
        let old = this.bshown[p];
        if !on {
            if old.len() == 4 { this.bshown[p] = []; remove_prop("player" + p); }
            continue;
        }
        if old.len() == 4 && (old[0] - x).abs() < 0.01 && (old[1] - y).abs() < 0.01 && (old[2] - z).abs() < 0.01 && (old[3] - yaw).abs() < 0.01 { continue; }
        this.bshown[p] = [x, y, z, yaw];
        prop("player" + p, "mod:first-person-rhai/player_" + p, x, y, z, 90.0 - yaw, 1.0, "", true);
    }
}

fn center(unused, y, text, rgb, size, sw) {
    overlay_text(sw * 0.84375 * 0.5 - text.len() * size * 0.26, y, text, rgb, size);
}

fn on_frame(dt) {
    let w = published();
    if w == () || w.len() != 7712 { return; }
    let slot = frame(4).to_int() % 4;
    let at = slot * 56;
    let active = w[at + 51] != 0;
    let applied = w.parse_le_int(at + 40, 4);
    let now = frame(1);

    if this.started == () {
        // (The first frame, or a rejoin: continue where the sim has this player.)
        this.started = true;
        if active {
            this.x = w.parse_le_float(at, 8); this.y = w.parse_le_float(at + 8, 8); this.z = w.parse_le_float(at + 16, 8);
            this.vy = w.parse_le_float(at + 24, 8); this.ground = w[at + 48] != 0;
            this.yaw = f32_from(w.parse_le_int(at + 32, 4)); this.pitch = f32_from(w.parse_le_int(at + 36, 4));
        } else {
            this.x = (slot - 1.5) * 16.0; this.y = 0.0; this.z = -90.0; this.vy = 0.0; this.ground = true;
            this.yaw = 0.0; this.pitch = -12.0;
        }
        this.next = applied + 1;
        this.mode = w[at + 49];
        this.log = [];
        this.unsent = [];
        this.unsent_ticks = 0;
        this.acc = 0.0;
        this.announce = false;
        this.pick = 0;
        this.want = -1;
        this.keys = 0;
        this.hold = 0;
        this.fb = 0;
        this.fb_until = 0.0;
        pointer_lock(this.mode == 0);
    }

    // What the sim tells this player: a click took the pointer back; why a click did nothing.
    loop {
        let m = recv();
        if m == () { break; }
        // A block placed or taken out, for every machine: dust or a crate break where it was (this machine only).
        if m.len() == 5 && m[0] == 3 {
            if m[2] < 44 && m[3] < 34 { spawn_effect(-176.0 + (m[2] + 0.5) * 8.0, -136.0 + (m[3] + 0.5) * 8.0, if m[1] != 0 { "DustPlacement" } else { "CrateBreak" }, 1.0); }
            continue;
        }
        if m.len() < 3 || m[1] != slot { continue; }
        if m[0] == 1 && this.mode == 0 { pointer_lock(true); }
        if m[0] == 2 { this.fb = m[2]; this.fb_until = now + 1.5; }
    }

    // The messages the sim has applied leave the log; its body must be the one expected after the last.
    if active {
        while this.log.len() > 0 && this.log[0].seq < applied { this.log.remove(0); }
        if this.log.len() > 0 && this.log[0].seq == applied {
            let e = this.log[0];
            if (e.x - w.parse_le_float(at, 8)).abs() > 0.0001 || (e.y - w.parse_le_float(at + 8, 8)).abs() > 0.0001
                || (e.z - w.parse_le_float(at + 16, 8)).abs() > 0.0001 || (e.vy - w.parse_le_float(at + 24, 8)).abs() > 0.0001 {
                // The sim is elsewhere (a block changed under this body): wait for what is in flight, then take its body.
                this.hold = this.next - 1;
                this.log = [];
                this.unsent = [];
                this.unsent_ticks = 0;
            }
        }
        if this.want >= 0 && this.want_seq != () && applied >= this.want_seq { this.want = -1; }
    }
    if this.hold > 0 {
        if applied >= this.hold {
            this.hold = 0;
            this.x = w.parse_le_float(at, 8); this.y = w.parse_le_float(at + 8, 8); this.z = w.parse_le_float(at + 16, 8);
            this.vy = w.parse_le_float(at + 24, 8); this.ground = w[at + 48] != 0;
            this.log = [];
        }
        this.acc = 0.0;
    }

    // E frees the pointer for the game's shop (the view holds still); F is the game's own camera.
    let k = 0;
    if key_held(5) { k |= 1; }
    if key_held(6) { k |= 2; }
    for i in 0..8 { if key_held(31 + i) { k |= 4 << i; } }
    let down = k - (k & this.keys);
    this.keys = k;
    if (down & 1) != 0 && (this.mode & 2) == 0 { this.mode ^= 1; this.announce = true; pointer_lock(this.mode == 0); }
    if (down & 2) != 0 {
        this.mode = if (this.mode & 2) != 0 { 0 } else { 2 };
        this.announce = true;
        pointer_lock(this.mode == 0);
    }
    for i in 0..8 {
        if (down & (4 << i)) != 0 && (this.mode & 2) == 0 { this.pick = i + 1; this.want = i; this.want_seq = (); this.announce = true; }
    }

    // This frame's walk: whole ticks of the keys held and the look now (the look is the view's own).
    let stock = (this.mode & 2) != 0;
    let ly = frame(2);
    if !stock && !ly.is_nan() { this.yaw = ly; this.pitch = frame(3); if this.pitch > 89.0 { this.pitch = 89.0; } if this.pitch < -89.0 { this.pitch = -89.0; } }
    let yaw = this.yaw;
    let pitch = this.pitch;
    let keys = if stock { 0 } else { held_keys() };
    let ahead = this.unsent_ticks;
    for e in this.log { if e.seq > applied { ahead += e.ticks; } }
    // (`steps_per_second` is the game's speed: 0 paused. Too far ahead of the sim: wait for it.)
    if this.hold == 0 {
        this.acc = if ahead >= 90 { 0.0 } else { this.acc + (if dt > 0.1 { 0.1 } else { dt }) * frame(6) };
        if this.acc > 3.0 { this.acc = 3.0; }
    }
    let owed = this.acc.floor().to_int();
    this.acc -= owed;
    while owed > 0 {
        let n = this.unsent.len();
        if n > 0 && this.unsent[n - 1][1] == keys && this.unsent[n - 1][2] == yaw && this.unsent[n - 1][3] == pitch && this.unsent[n - 1][0] < 60 {
            this.unsent[n - 1][0] += 1;
        } else {
            if n == 24 || this.log.len() >= 40 { this.acc += owed; break; }
            this.unsent.push([1, keys, yaw, pitch]);
        }
        this.advance(w, keys, yaw);
        this.unsent_ticks += 1;
        owed -= 1;
    }
    if this.hold == 0 && (this.unsent_ticks >= 4 || this.announce) && this.log.len() < 48 {
        let seq = this.next;
        if send(encode(seq, this.mode, this.pick, this.unsent)) == 0 {
            this.log.push(#{ seq: seq, ticks: this.unsent_ticks, x: this.x, y: this.y, z: this.z, vy: this.vy });
            if this.want >= 0 && this.want_seq == () { this.want_seq = seq; }
            this.next += 1;
            this.unsent = [];
            this.unsent_ticks = 0;
            this.pick = 0;
            this.announce = false;
        }
    }


    this.bodies(w, slot);

    // The view: the sim module's camera, with the eye where this machine's body is.
    if stock { camera_reset(); } else { eye(this.x, this.y + 13.0, this.z); }
    let vy = if ly.is_nan() { this.yaw } else { ly };
    let vp = if ly.is_nan() { this.pitch } else { frame(3) };
    shader_uniform("Look", vy * 3.141592653589793 / 180.0, vp * 3.141592653589793 / 180.0, 0.7002075, 0.0);

    // The screen text: the hotbar (the picked block yellow; a pick shows at once), the crosshair, a hint.
    let sw = frame(7);
    let sh = frame(8);
    let size = sh / 1080.0 * 28.0;
    if size < 14.0 { size = 14.0; }
    if size > 48.0 { size = 48.0; }
    if stock { center(0, sh - size, "F: first person", 0xFFFFFF, size, sw); return; }
    let names = ["Grass", "Dirt", "Stone", "Planks", "Log", "Brick", "Glass", "Gold"];
    let values = [1, 2, 5, 10, 25, 50, 100, 200];
    let picked = if this.want >= 0 { this.want } else { w[at + 50] };
    let step = sw * 0.84375 / 8.0;
    for i in 0..8 {
        let label = "" + (i + 1) + " " + names[i] + " $" + values[i];
        overlay_text(step * (i + 0.5) - label.len() * size * 0.26, sh - size * 0.8, label, if i == picked { 0xFFE633 } else { 0xFFFFFF }, size);
    }
    if (this.mode & 1) != 0 { center(0, sh - size * 2.2, "Mouse free: E takes it back", 0xFFFFFF, size, sw); return; }
    center(0, sh * 0.5 + size * 0.35, "+", 0xFFFFFF, size * 1.6, sw);
    let cash = f32_from(w.parse_le_int(at + 44, 4));
    let line = "Place " + names[picked] + " ($" + values[picked] + ")" + (if cash < values[picked] { ": not enough cash" } else { "" });
    center(0, sh * 0.5 + size * 2.4, line, 0xFFFFFF, size * 0.8, sw);
    if now < this.fb_until {
        let why = ["", "Not enough cash", "No room there", "Too many blocks", "Nothing in reach"];
        if this.fb < 5 { center(0, sh * 0.5 + size * 3.6, why[this.fb], 0xFF6060, size * 0.8, sw); }
    }
}
