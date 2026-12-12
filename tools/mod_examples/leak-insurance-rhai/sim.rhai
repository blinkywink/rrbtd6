// Leak Insurance, the sim script (Rhai twin of leak-insurance/sim).
// - Premium: every 20 bloons the towers pop (not the mod's own damage) banks 1 point, up to 10.
//   A leak spends banked points before it costs lives (`before_leak`).
// - Cover: no single leak costs more than 10 lives (`before_leak`).
// - Claim: each leaked bloon pays $25 (`on_bloon_gone`, reason leaked).
// - Shown: the banked points and the pops to the next are `publish`ed for the presentation module's
//   line of text (present.rhai); nothing in the game reads them back.
// (Numbers are written out: a function sees `this` only when called as `this.f()`, and no globals.)

// What the presentation module shows: banked points, pops towards the next, pops a point costs.
fn show_points() {
    let b = blob();
    b.push(this.points);
    b.push(this.pops);
    b.push(20);
    publish(b);
}

fn on_bloon_gone(ctx) {
    if this.points == () { this.points = 0; this.pops = 0; }
    let e = ctx.event;
    if e.reason == "popped" {
        // (Not the mod's own damage.)
        if e.source != () && e.source.cause == "mod" { return []; }
        this.pops += 1;
        if this.pops >= 20 { this.points = min(this.points + 1, 10); }
        this.pops = this.pops % 20;
        this.show_points();
        return [];
    }
    if e.reason == "leaked" { return [#{op: "cash", amount: 25}]; }
    []
}

fn before_leak(ctx) {
    if this.points == () { this.points = 0; this.pops = 0; }
    let asked = ctx.event.lives.to_float();
    let lives = min(asked, 10.0);
    let spent = min(this.points.to_float(), lives.to_int().to_float());
    this.points -= spent.to_int();
    this.show_points();
    if lives - spent != asked { return #{lives: lives - spent}; }
}
