// Press B with the mouse over the map: road spikes there, once a second per player.
fn on_mouse(ctx) {
    let e = ctx.event;
    if e.action == "move" {
        if this.at == () { this.at = #{}; }
        this.at[`${e.player}`] = if e.over_map { [e.x, e.y] } else { () };
    }
    []
}
fn on_key(ctx) {
    let e = ctx.event;
    if e.key != "B" || e.action != "down" || this.at == () { return []; }
    let at = this.at[`${e.player}`];
    if at == () { return []; }
    if this.last == () { this.last = #{}; }
    let last = this.last[`${e.player}`] ?? -1000;
    if ctx.tick - last < 60 { return []; }
    if spawn_projectile("spikes", at[0], at[1], 0.0) != 0 { this.last[`${e.player}`] = ctx.tick; }
    []
}
