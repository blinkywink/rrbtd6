// predict-walk (Rhai twin), the sim script (lockstep, hashed). Each player's position moves only by the
// segments their presentation module sends (`on_message`, untrusted: malformed or old messages are
// ignored, and walking time is capped by a per-player budget refilled each step). Every step it
// publishes the positions and each player's last applied message, and sends the sim camera (what a
// player without the presentation module sees).
//
// A message: seq (u32 LE), then 1 to 14 segments of 17 bytes: dt (f64 LE, 0 to 0.1 s), yaw (f64 LE,
// degrees; 0 looks toward +z, 90 toward +x), held keys (bits 1 W, 2 A, 4 S, 8 D). Published: per
// player (4) x, z (f64 LE) and the last applied seq (u32 LE, then 4 bytes of padding), 24 bytes each.
// The movement (`psin`, `velocity`) is written the same in present.rhai, which must agree bit for bit.
// (No globals: a function sees `this` only when called as `this.f()`, and no script-level constants.)

// sin as a polynomial of pure arithmetic, so every machine computes the same bits.
fn psin(x) {
    let tau = 6.283185307179586;
    let pi = 3.141592653589793;
    x = x - tau * (x / tau).to_int().to_float();
    if x > pi { x -= tau; } else if x < -pi { x += tau; }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0 * (1.0 - x2 / 156.0))))))
}

// Units a second for held keys and a yaw.
fn velocity(held, yaw) {
    let f = (if (held & 1) != 0 { 1.0 } else { 0.0 }) - (if (held & 4) != 0 { 1.0 } else { 0.0 });
    let r = (if (held & 8) != 0 { 1.0 } else { 0.0 }) - (if (held & 2) != 0 { 1.0 } else { 0.0 });
    let k = if f != 0.0 && r != 0.0 { 0.7071067811865476 } else { 1.0 };
    let y = yaw * 3.141592653589793 / 180.0;
    let s = psin(y);
    let c = psin(y + 1.5707963267948966);
    [(f * s + r * c) * 60.0 * k, (f * c - r * s) * 60.0 * k]
}

// Whether held keys move at all (standing still is never sent, nor charged).
fn moves(held) { ((held & 1) != 0) != ((held & 4) != 0) || ((held & 2) != 0) != ((held & 8) != 0) }

fn setup() {
    if this.pos == () {
        this.pos = [[0.0, -140.0], [0.0, -140.0], [0.0, -140.0], [0.0, -140.0]];
        this.seq = [0, 0, 0, 0];
        this.budget = [1.0, 1.0, 1.0, 1.0];
        this.started = false;
    }
}

fn on_message(ctx) {
    this.setup();
    let p = ctx.event.player;
    let d = ctx.event.data;
    if type_of(d) == "array" { let b = blob(); for x in d { b.push(x); } d = b; }
    if type_of(d) != "blob" || p < 0 || p >= 4 { return []; }
    let n = d.len();
    if n < 21 || (n - 4) % 17 != 0 || n > 242 { return []; }
    let count = (n - 4) / 17;
    // (Old or repeated: ignored. A rejoined presentation module continues after `last`.)
    let seq = d.parse_le_int(0, 4);
    if seq <= this.seq[p] { return []; }
    // Every segment must be one the sim accepts, or the message is refused whole.
    let segs = [];
    for k in 0..count {
        let at = 4 + k * 17;
        let dt = d.parse_le_float(at, 8);
        let yaw = d.parse_le_float(at + 8, 8);
        let held = d[at + 16];
        if !(dt >= 0.0 && dt <= 0.1) || !yaw.is_finite() || held >= 16 { return []; }
        segs.push([dt, yaw, held]);
    }
    let pos = this.pos[p];
    let budget = this.budget[p];
    for s in segs {
        if !moves(s[2]) { continue; }
        let dt = min(s[0], budget);
        budget -= dt;
        let v = velocity(s[2], s[1]);
        pos = [pos[0] + v[0] * dt, pos[1] + v[1] * dt];
    }
    this.pos[p] = pos;
    this.budget[p] = budget;
    this.seq[p] = seq;
    []
}

fn on_tick(ctx) {
    this.setup();
    let first = !this.started;
    this.started = true;
    let out = blob(96, 0);
    let cmds = [];
    for p in 0..4 {
        this.budget[p] = min(this.budget[p] + 1.0 / 60.0, 1.0);
        let at = p * 24;
        out.write_le(at, 8, this.pos[p][0]);
        out.write_le(at + 8, 8, this.pos[p][1]);
        out.write_le(at + 16, 4, this.seq[p]);
        let cam = #{op: "camera", eye: [this.pos[p][0], 12.0, this.pos[p][1]], player: p, mode: "look", blend_ticks: 1,
                    sensitivity: 0.15, pitch_min: -80.0, pitch_max: 80.0};
        if first { cam.yaw = 0.0; cam.pitch = 0.0; }
        cmds.push(cam);
    }
    if first { cmds.push(#{op: "pointer_lock", on: true}); }
    publish(out);
    cmds
}
