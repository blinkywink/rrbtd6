// predict-walk (Rhai twin), the presentation module (this machine only, every rendered frame). Each
// frame's walk (time, held W A S D, yaw) becomes a segment; segments go to the sim script about every
// 1/60 s as one message (the format is in sim.rhai). The eye is the published (confirmed) position
// plus every segment the sim has not applied yet, in order, added the way the sim adds them: the sim
// reaches exactly what was shown, whatever the input delay, so confirming never moves the eye.
//
// A Rhai module has 5,000 operations a frame, so each segment's step (dx, dz) is worked out once,
// when it is made, and a frame only adds the stored steps up (a step does not depend on where the
// eye is). Same movement, messages and prediction as the Wasm twin; the messages carry f64 dt and
// yaw (17 bytes a segment, 14 to a message) where the Wasm ones carry f32.

fn psin(x) {
    let tau = 6.283185307179586;
    let pi = 3.141592653589793;
    x = x - tau * (x / tau).to_int().to_float();
    if x > pi { x -= tau; } else if x < -pi { x += tau; }
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0 * (1.0 - x2 / 156.0))))))
}
fn velocity(held, yaw) {
    let f = (if (held & 1) != 0 { 1.0 } else { 0.0 }) - (if (held & 4) != 0 { 1.0 } else { 0.0 });
    let r = (if (held & 8) != 0 { 1.0 } else { 0.0 }) - (if (held & 2) != 0 { 1.0 } else { 0.0 });
    let k = if f != 0.0 && r != 0.0 { 0.7071067811865476 } else { 1.0 };
    let y = yaw * 3.141592653589793 / 180.0;
    let s = psin(y);
    let c = psin(y + 1.5707963267948966);
    [(f * s + r * c) * 60.0 * k, (f * c - r * s) * 60.0 * k]
}
fn moves(held) { ((held & 1) != 0) != ((held & 4) != 0) || ((held & 2) != 0) != ((held & 8) != 0) }

// A segment: [dt, held, yaw, dx, dz].
fn segment(dt, held, yaw) {
    let v = velocity(held, yaw);
    [dt, held, yaw, v[0] * dt, v[1] * dt]
}

fn encode(seq, segs) {
    let b = blob(4 + 17 * segs.len(), 0);
    b.write_le(0, 4, seq);
    let at = 4;
    for s in segs {
        b.write_le(at, 8, s[0]);
        b.write_le(at + 8, 8, s[2]);
        b[at + 16] = s[1];
        at += 17;
    }
    b
}

fn on_frame(dt) {
    let w = published();
    if w == () || w.len() != 96 { return; }
    let at = (frame(4).to_int() % 4) * 24;
    let base_x = w.parse_le_float(at, 8);
    let base_z = w.parse_le_float(at + 8, 8);
    let applied = w.parse_le_int(at + 16, 4);
    // (First frame, or after a rejoin: continue after what the sim has applied.)
    if this.started == () {
        this.started = true;
        this.next = applied + 1;
        this.pending = [];   // messages sent and not yet applied: #{seq, segs}, oldest first
        this.unsent = [];    // segments not sent yet
        this.unsent_time = 0.0;
    }
    // Applied messages leave the log.
    while this.pending.len() > 0 && this.pending[0].seq <= applied { this.pending.remove(0); }
    // This frame's segment (merged into the last one when nothing changed).
    let held = 0;
    if key_held(23) { held |= 1; }
    if key_held(1) { held |= 2; }
    if key_held(19) { held |= 4; }
    if key_held(4) { held |= 8; }
    let yaw = frame(2);
    if yaw.is_nan() { yaw = 0.0; }
    let d = min(max(dt, 0.0), 0.1);
    // (Standing still is not sent: it moves nothing, and costs no budget.)
    if d > 0.0 && moves(held) {
        let n = this.unsent.len();
        if n > 0 && this.unsent[n - 1][1] == held && this.unsent[n - 1][2] == yaw && this.unsent[n - 1][0] + d <= 0.1 {
            this.unsent[n - 1] = segment(this.unsent[n - 1][0] + d, held, yaw);
        } else if n < 14 {
            // (A full message that cannot go yet: this frame's walk is neither shown nor sent.)
            this.unsent.push(segment(d, held, yaw));
        }
    }
    this.unsent_time += d;
    // About one message per 1/60 s (14 fit a message).
    if this.unsent.len() > 0 && (this.unsent_time >= 1.0 / 60.0 || this.unsent.len() == 14) && this.pending.len() < 64 {
        // (3: the batch is full; kept and tried next frame.)
        if send(encode(this.next, this.unsent)) == 0 {
            this.pending.push(#{seq: this.next, segs: this.unsent});
            this.next += 1;
            this.unsent = [];
            this.unsent_time = 0.0;
        }
    }
    let x = base_x;
    let z = base_z;
    for m in this.pending { for s in m.segs { x += s[3]; z += s[4]; } }
    for s in this.unsent { x += s[3]; z += s[4]; }
    eye(x, 12.0, z);
}
