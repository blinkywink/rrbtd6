//! Mod API 2 example: pop bounty, a mod written to be safe in co-op.
//!
//! Each player earns $1 for every 10 bloons their own towers pop in a round, paid when the round
//! ends. Alone it's a small bonus; in co-op each player is paid for their own towers.
//!
//! In co-op every player's game runs this same module on the same simulation steps, and the
//! match stays together only while every copy reaches the same state. So this mod:
//! - keeps its state in statics that only simulation hooks change (`on_bloon_gone`,
//!   `on_round_end`, `on_player_left`), never from input or anything drawn;
//! - counts with integers and decides from what the game hands every player alike (the event's
//!   reason and source player, the match's players);
//! - uses no clock and no random numbers (the game offers neither to a sim script, so they
//!   can't sneak in);
//! - names the player each command is for (`cmd::cash(..).player(slot)`), so every copy queues
//!   the same commands;
//! - forgets a player who leaves (`on_player_left`), so a count can't be paid to an empty seat.
//! Rejoining needs nothing extra: a player who comes back replays the match's frames, which
//! rebuilds these statics as everyone else has them.
#![no_std]
use rtd6_mod::{cmd, events, players};

/// Pops per dollar.
const PER_DOLLAR: u32 = 10;
/// Co-op has at most four players (slots 0 to 3; 0 alone).
const SLOTS: usize = 4;

/// This round's pops per player, by the popping tower's owner.
struct State { pops: [u32; SLOTS] }
static mut STATE: State = State { pops: [0; SLOTS] };
fn st() -> &'static mut State {
    // SAFETY: a mod runs on one thread, one hook at a time.
    unsafe { &mut *core::ptr::addr_of_mut!(STATE) }
}

/// A bloon is gone: count it for the player whose tower popped it.
#[unsafe(no_mangle)]
pub extern "C" fn on_bloon_gone() {
    if events::reason() != events::POPPED { return; }
    // -1 when no tower popped it (a Power, another mod): nobody's bounty.
    let Ok(slot) = usize::try_from(events::source_player()) else { return };
    if let Some(count) = st().pops.get_mut(slot) { *count = count.saturating_add(1); }
}

/// The round is over: pay each player in the match for their pops, and start counting again.
#[unsafe(no_mangle)]
pub extern "C" fn on_round_end() {
    let in_match = players::mask();
    for slot in 0..SLOTS as u8 {
        let pops = core::mem::take(&mut st().pops[slot as usize]);
        let dollars = pops / PER_DOLLAR;
        if in_match & (1 << slot) != 0 && dollars > 0 {
            // (If the command buffer were full this would be dropped on every player's game alike.)
            let _ = cmd::cash(dollars as f64).player(slot).send();
        }
    }
}

/// A player left the match: drop what they had counted this round.
#[unsafe(no_mangle)]
pub extern "C" fn on_player_left() {
    let in_match = players::mask();
    for (slot, count) in st().pops.iter_mut().enumerate() {
        if in_match & (1 << slot) == 0 { *count = 0; }
    }
}
