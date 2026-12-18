//! Debug lines from mods, for the mod's author: a Wasm module's `rtd6.log` / `rtd6_present.log`
//! and a Rhai script's `print` / `debug`. Write only: nothing in a match reads them back, so a line
//! changes no state, checksum or replay.
//!
//! Where they go: stderr, as `Mod log <mod id>: <text>`. With `RRBTD6_MOD_LOG=screen` also a toast;
//! with `RRBTD6_MOD_LOG=<path>` also appended to that file (a Windows build has no console).
//! Capped: a line is at most `LINE_CHARS` characters on one line, and at most `LINES_PER_SEC` lines
//! a second are kept (the rest are counted and said once the flood stops).
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const LINE_CHARS: usize = 200;
pub const LINES_PER_SEC: u32 = 60;
/// The longest text a Wasm module may hand `log` (bytes); longer is refused.
pub const LOG_BYTES: usize = 1024;

/// The rate cap: `LINES_PER_SEC` lines in each second that starts with a kept line.
struct Rate { since: Option<Instant>, kept: u32, dropped: u64 }
impl Rate {
    /// Whether a line at `now` is kept, and how many were dropped before it (to say once).
    fn admit(&mut self, now: Instant) -> (bool, u64) {
        if self.since.is_none_or(|s| now.duration_since(s) >= Duration::from_secs(1)) {
            self.since = Some(now);
            self.kept = 0;
        }
        if self.kept >= LINES_PER_SEC { self.dropped += 1; return (false, 0); }
        self.kept += 1;
        (true, std::mem::take(&mut self.dropped))
    }
}
static RATE: Mutex<Rate> = Mutex::new(Rate { since: None, kept: 0, dropped: 0 });

/// One line: control characters (a newline too) become spaces, cut at `LINE_CHARS` characters.
fn clean(text: &str) -> String {
    let mut s: String = text.chars().take(LINE_CHARS).map(|c| if c.is_control() { ' ' } else { c }).collect();
    if text.chars().nth(LINE_CHARS).is_some() { s.push('…'); }
    s
}
/// (A mod can print anything, paths and addresses too, and the log may be shared: without the
/// player's name, home folder, addresses or tokens, coop/src/redact.rs.)
fn formatted(owner: &str, text: &str) -> String { rrbtd6_coop::redact::redact(&format!("Mod log {owner}: {}", clean(text))) }

#[cfg(test)]
thread_local! { static SEEN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) }; }
/// Tests: the lines this thread logged (before the rate cap), taken.
#[cfg(test)]
pub fn take_seen() -> Vec<String> { SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())) }

/// A debug line from mod `owner`.
pub fn line(owner: &str, text: &str) {
    let line = formatted(owner, text);
    #[cfg(test)]
    SEEN.with(|s| s.borrow_mut().push(line.clone()));
    let (keep, dropped) = RATE.lock().unwrap_or_else(|p| p.into_inner()).admit(Instant::now());
    if !keep { return; }
    if dropped > 0 { emit(format!("Mod log: {dropped} lines dropped (over {LINES_PER_SEC} a second)")); }
    emit(line);
}
fn emit(line: String) {
    match std::env::var_os("RRBTD6_MOD_LOG") {
        Some(v) if v == "screen" => crate::shader_guard::toast(line),
        Some(path) if !path.is_empty() => {
            eprintln!("{line}");
            use std::io::Write as _;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = writeln!(f, "{line}"); }
        }
        _ => eprintln!("{line}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_line_is_one_capped_line() {
        assert_eq!(formatted("my-mod", "cash 650\nlives\t100"), "Mod log my-mod: cash 650 lives 100");
        let long = "é".repeat(LINE_CHARS + 5);
        let s = clean(&long);
        assert_eq!(s.chars().count(), LINE_CHARS + 1);
        assert!(s.ends_with('…'));
        assert_eq!(clean(&"a".repeat(LINE_CHARS)), "a".repeat(LINE_CHARS));
    }
    #[test]
    fn a_line_holds_no_address_or_token() {
        let line = formatted("my-mod", "peer 192.168.1.4:4433 token=abc123 room ABCD-2345");
        assert_eq!(line, "Mod log my-mod: peer <ip>:4433 token=<redacted> room <room code>");
    }
    #[test]
    fn a_flood_is_cut_and_counted() {
        let mut r = Rate { since: None, kept: 0, dropped: 0 };
        let t = Instant::now();
        for _ in 0..LINES_PER_SEC { assert_eq!(r.admit(t), (true, 0)); }
        for _ in 0..5 { assert_eq!(r.admit(t + Duration::from_millis(500)), (false, 0)); }
        assert_eq!(r.admit(t + Duration::from_secs(1)), (true, 5));
        assert_eq!(r.admit(t + Duration::from_secs(1)), (true, 0));
    }
}
