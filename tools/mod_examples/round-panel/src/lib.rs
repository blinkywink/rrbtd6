//! Round Panel: an example of a UI overlay (a HUD widget with a button).
//!
//! It shows a small panel on the left of the screen with three numbers: bloons popped this round,
//! in the whole game, and bloons on the map now. A button on it hides the panel (leaving only the
//! button, which then shows it again).
//!
//! What it shows about widgets (`mods/README.md`, "Custom UI"):
//! - A widget is a tree of nodes (`name`, `active`, `rect`, `comps`, `children`), the same shape as
//!   the game's own exported UI. `rect` is in a 3840 x 2160 canvas with Y going up; the anchors
//!   (0..1 on each axis) pin it to a corner or an edge, so it stays there at any window size.
//! - `cmd::ui` shows a widget or replaces the one with the same `id`; `cmd::remove_ui` removes it.
//!   Sending a widget costs a command, so this mod sends one only when what it shows changed.
//! - `actions` binds a node (its path from the widget's root) to an exported function: pressing the
//!   button runs `toggle_panel`, and `ctx::player()` there is the player who pressed it.
//! - `player` shows a widget to one player only, so each player gets a copy they can hide on their own.
//!
//! Co-op: the mod runs on every player's machine, in step. The numbers come from `ctx`, which is
//! the same everywhere, and a button press runs `toggle_panel` on every machine with the same
//! presser, so the state stays the same on all of them. Nothing here reads a clock or a random number.
#![no_std]
use rtd6_mod::{cmd, ctx, players, text, Value};

/// Co-op has at most four players (slots 0 to 3).
const SLOTS: usize = 4;

/// What one player's panel shows; `None` until it has been sent.
#[derive(Clone, Copy, PartialEq)]
struct Shown { open: bool, this_round: u32, total: u32, on_map: u32 }

struct State {
    /// Whether each player's panel is open (the button toggles it).
    open: [bool; SLOTS],
    /// `ctx::popped()` when the round started, so this round's pops are the difference.
    round_start: u32,
    /// What each player's panel shows now, to skip sending the same widget again.
    shown: [Option<Shown>; SLOTS],
}
static mut STATE: State = State { open: [true; SLOTS], round_start: 0, shown: [None; SLOTS] };
fn st() -> &'static mut State {
    // SAFETY: a mod runs on one thread, one hook at a time.
    unsafe { &mut *core::ptr::addr_of_mut!(STATE) }
}

/// The players in the match as bits (bit n: slot n). Outside co-op this is just slot 0.
fn slots() -> u8 {
    match players::mask() { 0 => 1, m => m }
}

// ---- Building the widget ----

const WHITE: [f64; 4] = [1.0; 4];
/// The panel's background: dark blue, a little see-through.
const BACK: [f64; 4] = [0.035, 0.09, 0.19, 0.88];

/// A node's `rect`: centred on `(x, y)` from its parent's centre, `w` by `h`.
fn rect(c: Value, x: f64, y: f64, w: f64, h: f64) -> Value {
    c.map("rect").nums("anchor_min", &[0.5, 0.5]).nums("anchor_max", &[0.5, 0.5]).nums("pos", &[x, y])
        .nums("size", &[w, h]).nums("pivot", &[0.5, 0.5]).nums("scale", &[1.0, 1.0]).num("rot_z", 0.0).end()
}

/// Text alignments (TextMeshPro's `HorizontalAlignmentOptions`).
const LEFT: i64 = 1;
const CENTRE: i64 = 2;

/// A line of text (a node with a `TextMeshProUGUI` component) in a `w` wide box.
fn label(c: Value, name: &str, line: &str, y: f64, w: f64, size: f64, align: i64) -> Value {
    let c = rect(c.map("").str("name", name).bool("active", true), 0.0, y, w, size + 14.0);
    c.list("comps").map("").str("type", "TextMeshProUGUI").bool("enabled", true).str("m_text", line)
        .num("m_fontSize", size).bool("m_enableAutoSizing", true).num("m_fontSizeMin", 20.0).num("m_fontSizeMax", size)
        .int("m_HorizontalAlignment", align).nums("color", &WHITE).end().end()
        .list("children").end().end()
}

/// One player's panel. The root is pinned to the left edge, halfway up, where the game's own HUD
/// leaves room; change `anchor_min`/`anchor_max` and `pos` here to move it.
fn send_panel(p: usize, s: Shown) {
    let id = text::<8>(format_args!("panel{p}"));
    let this_round = text::<40>(format_args!("This round: {}", s.this_round));
    let total = text::<40>(format_args!("Whole game: {}", s.total));
    let on_map = text::<40>(format_args!("On the map: {}", s.on_map));
    cmd::ui(|w| {
        let w = w.str("id", id.as_str()).int("player", p as i64)
            .map("tree").str("name", "Panel").bool("active", true)
            .map("rect").nums("anchor_min", &[0.0, 0.5]).nums("anchor_max", &[0.0, 0.5])
            .nums("pos", &[320.0, 0.0]).nums("size", &[0.0, 0.0]).nums("pivot", &[0.5, 0.5])
            .nums("scale", &[1.0, 1.0]).end()
            .list("children");
        // The background and its three lines; left out (not just hidden) while the panel is closed.
        let w = if s.open {
            let back = rect(w.map("").str("name", "Back").bool("active", true), 0.0, -40.0, 520.0, 250.0)
                .list("comps").map("").str("type", "Image").bool("enabled", true)
                .str("sprite", "SmallSquareWhiteRound").int("m_Type", 1).nums("color", &BACK).end().end()
                .list("children");
            let back = label(back, "Title", "Bloons popped", 80.0, 460.0, 44.0, LEFT);
            let back = label(back, "ThisRound", this_round.as_str(), 20.0, 460.0, 38.0, LEFT);
            let back = label(back, "Total", total.as_str(), -30.0, 460.0, 38.0, LEFT);
            label(back, "OnMap", on_map.as_str(), -80.0, 460.0, 38.0, LEFT).end().end()
        } else {
            w
        };
        // The button: an Image to see and a Button to press, with a text child. Its path from the
        // root ("Toggle") is the key in `actions` below.
        let button = rect(w.map("").str("name", "Toggle").bool("active", true), 0.0, 120.0, 220.0, 80.0)
            .list("comps").map("").str("type", "Image").bool("enabled", true)
            .str("sprite", "GreenBtnSquare").int("m_Type", 1).nums("color", &WHITE).end()
            .map("").str("type", "Button").bool("enabled", true).end().end()
            .list("children");
        let w = label(button, "Text", if s.open { "Hide" } else { "Pops" }, 0.0, 180.0, 36.0, CENTRE).end().end();
        // Close "children" and "tree", then bind the button to the exported function below.
        w.end().end().map("actions").str("Toggle", "toggle_panel").end()
    })
    .send();
}

/// Sends each player's panel if what it would show changed (`force`: send it anyway).
fn refresh(force: bool) {
    let s = st();
    let total = ctx::popped() as u32;
    let now = |p: usize| Shown {
        open: s.open[p],
        this_round: total.saturating_sub(s.round_start),
        total,
        on_map: ctx::bloon_count() as u32,
    };
    for p in (0..SLOTS).filter(|&p| slots() & (1 << p) != 0) {
        let next = now(p);
        if force || s.shown[p] != Some(next) {
            s.shown[p] = Some(next);
            send_panel(p, next);
        }
    }
}

// ---- Hooks (exported functions the game calls by name) ----

/// A new match: everything open, counting from now.
#[unsafe(no_mangle)]
pub extern "C" fn on_new_game() {
    let s = st();
    *s = State { open: [true; SLOTS], round_start: ctx::popped() as u32, shown: [None; SLOTS] };
    refresh(true);
}

/// A round starts: this round's count starts again from 0.
#[unsafe(no_mangle)]
pub extern "C" fn on_round_start() {
    st().round_start = ctx::popped() as u32;
    refresh(false);
}

/// Twice a second (`tick_interval=30` in mod.py). Also shows the panels the first time on a match
/// that started without `on_new_game` (a loaded save), since nothing has been sent yet.
#[unsafe(no_mangle)]
pub extern "C" fn on_tick() {
    refresh(false);
}

/// The button. `ctx::player()` is who pressed it; only their panel changes.
#[unsafe(no_mangle)]
pub extern "C" fn toggle_panel() {
    let Ok(p) = usize::try_from(ctx::player()) else { return };
    if p >= SLOTS {
        return;
    }
    let s = st();
    s.open[p] = !s.open[p];
    refresh(false);
}

/// A player left co-op: remove their panel, so a player who takes the slot later starts fresh.
#[unsafe(no_mangle)]
pub extern "C" fn on_player_left() {
    let s = st();
    for p in 0..SLOTS {
        if slots() & (1 << p) == 0 && s.shown[p].is_some() {
            s.shown[p] = None;
            s.open[p] = true;
            let id = text::<8>(format_args!("panel{p}"));
            cmd::remove_ui(id.as_str()).send();
        }
    }
}
