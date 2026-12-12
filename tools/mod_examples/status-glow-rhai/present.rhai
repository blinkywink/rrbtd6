// Status Glow, the presentation module in Rhai (this machine, every rendered frame). Every poisoned
// bloon gets a texel of the `glow` data texture (stacks, time left, a pulse phase) and the same index
// as its look's `slot`, which the `sprites` shader (assets/shaders/glow.glsl) reads. Shader data is
// written only here; the sim script neither knows nor hashes any of it.
//
// A Rhai module has 5,000 operations a frame (entity reads count more), so at most 24 bloons glow
// (the Wasm twin lights 256): the 24 furthest along the track.
fn on_frame(dt) {
    let refs = query(#{kind: "bloon", status: "poison", limit: 24});
    let used = 0;
    if refs != () {
        for r in refs {
            let st = status(r, "poison");
            if st == () { continue; }
            let stacks = min(st.stacks * 32, 255);
            let left = min(max(st.time / 5.0 * 255.0, 0.0), 255.0).to_int();
            shader_texel("glow", used, stacks, left, r % 251, 255);
            // (A look lasts a moment: 0.2 s keeps it on through a slow frame; the next frame renews it.)
            show(r, #{slot: used, seconds: 0.2});
            used += 1;
        }
    }
    // Texels the last frame used and this one does not are cleared.
    let last = if this.last == () { 0 } else { this.last };
    for k in used..last { shader_texel("glow", k, 0, 0, 0, 0); }
    this.last = used;
    shader_uniform("Glow", 0.3, 1.0, 0.35, 1.0);
}
