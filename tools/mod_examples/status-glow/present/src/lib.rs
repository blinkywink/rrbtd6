//! Status Glow, the presentation module (this machine, every rendered frame). It reads the game
//! itself: every poisoned bloon gets a texel of the `glow` data texture (stacks, time left, a pulse
//! phase) and the same index as its look's `slot`, which the `sprites` shader
//! (assets/shaders/glow.glsl) reads. Shader data is written only here; the sim module neither knows
//! nor hashes any of it.
#![no_std]
use rtd6_mod::{entity::{Query, Ref}, present::frame, shader, visual::Look};

/// The data texture's texels (mod.py: `shader_data("glow", 256, 1)`); a bloon per texel.
const TEXELS: usize = 256;
/// A poisoned bloon's status ends after this long (mod.py: duration 5.0).
const POISON_SECONDS: f64 = 5.0;
static mut GLOW: shader::Data<{ TEXELS * 4 }> = shader::Data::new();
static mut LAST: usize = 0;

#[unsafe(no_mangle)]
pub extern "C" fn on_frame(_dt: f64) {
    let glow = unsafe { &mut *core::ptr::addr_of_mut!(GLOW) };
    let last = unsafe { &mut *core::ptr::addr_of_mut!(LAST) };
    let mut refs: [Ref; TEXELS] = [0; TEXELS];
    let n = frame::query(&Query::bloons().status("poison").limit(TEXELS as u32), &mut refs).unwrap_or(0).min(TEXELS);
    let mut used = 0;
    for &r in &refs[..n] {
        let Some(stacks) = frame::status_stacks(r, "poison") else { continue };
        let left = frame::status_time_left(r, "poison").unwrap_or(0.0);
        let stacks = (stacks * 32).min(255) as u8;
        let left = (left / POISON_SECONDS * 255.0).clamp(0.0, 255.0) as u8;
        glow.texel(used, [stacks, left, (r % 251) as u8, 255]);
        // (A look lasts a moment: 0.2 s keeps it on through a slow frame; the next frame renews it.)
        frame::show(r, Look::new().slot(used as u16).seconds(0.2));
        used += 1;
    }
    // Texels the last frame used and this one does not are cleared.
    for k in used..(*last).max(used) { glow.texel(k, [0, 0, 0, 0]); }
    *last = used;
    glow.flush("glow");
    shader::uniform("Glow", [0.3, 1.0, 0.35, 1.0]);
}
