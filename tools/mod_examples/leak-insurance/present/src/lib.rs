//! Leak Insurance, the presentation module (this machine, every rendered frame): one line of screen
//! text with the banked points and the pops to the next one. The numbers are what the sim module
//! `publish`ed, the game state every player agrees on; the text is only this machine's picture of it.
#![no_std]
use rtd6_mod::present::frame;

/// Writes `n` in decimal at `out[at..]`, returns the new end.
fn number(out: &mut [u8], mut at: usize, mut n: u32) -> usize {
    let mut digits = [0u8; 10];
    let mut len = 0;
    loop { digits[len] = b'0' + (n % 10) as u8; len += 1; n /= 10; if n == 0 { break; } }
    while len > 0 { len -= 1; out[at] = digits[len]; at += 1; }
    at
}
fn text(out: &mut [u8], at: usize, s: &str) -> usize { out[at..at + s.len()].copy_from_slice(s.as_bytes()); at + s.len() }

#[unsafe(no_mangle)]
pub extern "C" fn on_frame(_dt: f64) {
    // (Published by the sim module: [banked points, pops towards the next, pops a point costs].)
    let Some(&[points, pops, per]) = frame::published_bytes().and_then(|b| b.get(..3)).map(|b| <&[u8; 3]>::try_from(b).unwrap()) else { return };
    let mut line = [0u8; 64];
    let mut n = text(&mut line, 0, "Leak insurance: ");
    n = number(&mut line, n, points as u32);
    n = text(&mut line, n, if points == 1 { " point (" } else { " points (" });
    n = number(&mut line, n, pops as u32);
    n = text(&mut line, n, "/");
    n = number(&mut line, n, per as u32);
    n = text(&mut line, n, " pops to the next)");
    if let Ok(s) = core::str::from_utf8(&line[..n]) { frame::overlay_text(12.0, 64.0, s, 0x9be7a6, 16.0); }
}
