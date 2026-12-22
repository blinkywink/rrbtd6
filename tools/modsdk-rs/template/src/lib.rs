//! {{mod_name}}.
//!
//! A hook is an exported `extern "C" fn()` named after a game event (`on_round_end`,
//! `before_damage`, `on_tick`, ...). Define only the ones you need. Keep state in statics: the
//! module stays loaded for the match. Read the match with `ctx`, change it with `cmd`.
//!
//! Co-op: the mod runs on every player's machine in step, so use only what the game gives you
//! (no clock, no random numbers of your own) and every machine does the same thing.
#![no_std]
use rtd6_mod::{cmd, ctx, log, text};

/// A new match.
#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() {
    log("{{mod_name}} is on");
}

/// The end of each round: $50 more, and a line in the mod log.
#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    cmd::cash(50.0).send();
    log(text::<64>(format_args!("round {} done, ${} paid", ctx::round(), 50)).as_str());
}
