// Leak Insurance, the presentation module in Rhai (this machine, every rendered frame): one line of
// screen text with the banked points and the pops to the next one. The numbers are what the sim
// script `publish`ed, the game state every player agrees on; the text is only this machine's picture of it.
fn on_frame(dt) {
    // (Published by the sim script: [banked points, pops towards the next, pops a point costs].)
    let p = published();
    if p == () || p.len() < 3 { return; }
    let line = "Leak insurance: " + p[0] + (if p[0] == 1 { " point (" } else { " points (" }) + p[1] + "/" + p[2] + " pops to the next)";
    overlay_text(12.0, 64.0, line, 0x9be7a6, 16.0);
}
