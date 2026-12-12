// Status Glow, the sim script (lockstep, the same for every player): a tower's attack that lands
// poisons the bloon. That is all the game state there is; the glow is the presentation module's.
fn on_hit(ctx) {
    let s = ctx.event.source;
    // (Not the poison's own ticks, nor other mods' damage.)
    if s.cause == "attack" { apply(ctx.event.ref, "poison", 1, 0.0, s.tower); }
    ()  // on_hit returns nothing
}
