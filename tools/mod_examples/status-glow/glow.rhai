// Status Glow: tower hits poison bloons; poisoned bloons glow green in the `sprites` shader,
// pulsing faster with more stacks. Every update (tick_interval 6: 10 times a second) the poisoned
// bloons get a texel each in the `glow` data texture and the same index as their look's `slot`.
fn on_new_game(ctx) { shader_uniform("Glow", [0.3, 1.0, 0.35, 1.0]); [] }

fn on_hit(ctx) {
    if ctx.event.source != () && ctx.event.source.cause == "attack" { apply(ctx.event.ref, "poison", 1); }
    ()
}

fn on_tick(ctx) {
    let hits = query(#{kind: "bloon", status: "poison", limit: 256});
    let i = 0;
    for r in hits {
        let s = status(r, "poison");
        if s == () { continue; }
        let stacks = if s.stacks * 32 > 255 { 255 } else { s.stacks * 32 };
        let left = (s.time / 5.0 * 255.0).to_int();
        shader_texel("glow", i, stacks, if left > 255 { 255 } else { left }, (r % 251), 255);
        show(r, #{slot: i, seconds: 0.2});
        i += 1;
    }
    // Last update's texels past this one's are cleared too.
    for k in i..256 { shader_texel("glow", k, 0, 0, 0, 0); }
    shader_dirty("glow");
    []
}

fn on_status_tick(ctx) { [] }
fn on_status_end(ctx) { [] }
