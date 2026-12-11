// Status Glow (sim half): tower hits poison bloons, and every update (tick_interval 6: 10 times a
// second) the poisoned bloons get the same index as their look's `slot`. Shader data is written by
// a presentation module only (Rust + Wasm), so this Rhai script no longer fills the `glow` texels or
// the `Glow` uniform: the shader reads zeros until the example is ported to a Wasm sim + present pair.
fn on_new_game(ctx) { [] }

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
        show(r, #{slot: i, seconds: 0.2});
        i += 1;
    }
    []
}

fn on_status_tick(ctx) { [] }
fn on_status_end(ctx) { [] }
