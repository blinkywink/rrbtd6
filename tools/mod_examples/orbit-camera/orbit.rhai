// Press C: the stock camera -> an orbit around the map -> a mouse look from the map's south
// edge (pointer locked; Escape frees the mouse) -> the stock camera. Per co-op player.
fn on_key(ctx) {
    let e = ctx.event;
    if e.key != "C" || e.action != "down" { return []; }
    if this.mode == () { this.mode = [0, 0, 0, 0]; }
    let p = e.player;
    let m = (this.mode[p] + 1) % 3;
    this.mode[p] = m;
    if m == 1 { return [#{op: "pointer_lock", on: false, player: p}]; }
    if m == 2 {
        return [#{op: "camera", eye: [0, 12, -140], yaw: 0, pitch: -5, mode: "look", sensitivity: 0.15,
                  pitch_min: -80, pitch_max: 60, blend_ticks: 30, player: p},
                #{op: "pointer_lock", on: true, player: p}];
    }
    [#{op: "camera_reset", player: p}, #{op: "pointer_lock", on: false, player: p}]
}
// The orbit: 220 out, 140 up, half a degree a tick, looking down at the map's centre.
fn on_tick(ctx) {
    if this.mode == () { return []; }
    let a = to_float(ctx.tick % 720) * 0.5 + 180.0;
    let r = a * PI() / 180.0;
    let out = [];
    for p in 0..4 {
        if this.mode[p] == 1 {
            out.push(#{op: "camera", eye: [220.0 * sin(r), 140.0, 220.0 * cos(r)], yaw: a + 180.0, pitch: -32.47, player: p});
        }
    }
    out
}
