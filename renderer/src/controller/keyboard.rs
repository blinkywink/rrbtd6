//! Typing: we have no keyboard on the screen of our own. On a Steam Deck, or started from Big
//! Picture, Steam has one: it's asked to open when a text field starts listening and to close when
//! it stops. Anywhere else a real keyboard types (docs/dev/CONTROLLER.md, 6).
use std::ffi::OsString;

/// A field that's typed into asks every frame; one that hasn't for this long is done.
const QUIET: f64 = 0.3;

#[derive(Default)]
pub struct Keyboard { open: bool, asked: f64, steam: Option<bool> }

impl Keyboard {
    /// `listening`: something read typed letters in the last frame. `pad`: the controller was used
    /// last, not the mouse or the keyboard. The address to open, if any.
    pub fn tick(&mut self, listening: bool, pad: bool, now: f64) -> Option<&'static str> {
        if listening {
            let started = now - self.asked > QUIET;
            self.asked = now;
            if started && pad { self.open = true; return Some("steam://open/keyboard?XPosition=0&YPosition=0&Width=0&Height=0&Mode=0"); }
        } else if self.open && now - self.asked > QUIET {
            self.open = false;
            return Some("steam://close/keyboard");
        }
        None
    }

    /// The same, for real.
    pub fn frame(&mut self, listening: bool, pad: bool, now: f64) {
        if !*self.steam.get_or_insert_with(|| steam_has_one(|name| std::env::var_os(name))) { return; }
        if let Some(address) = self.tick(listening, pad, now) { open(address); }
    }
}

/// What Steam sets for the games it starts there (the names are SDL's: SDL_x11video.c).
fn steam_has_one(var: impl Fn(&str) -> Option<OsString>) -> bool {
    match var("SDL_ENABLE_STEAM_SCREEN_KEYBOARD") {
        Some(v) => v != "0" && !v.is_empty(),
        None => var("SteamDeck").is_some_and(|v| v == "1"),
    }
}

fn open(address: &'static str) {
    let program = if cfg!(windows) { "explorer.exe" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::thread::spawn(move || {
        // (Steam's overlay is loaded into the game, and shouldn't be into this.)
        let _ = std::process::Command::new(program).arg(address).env_remove("LD_PRELOAD").status();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_opens_once_for_a_field_and_closes_after_it() {
        let mut k = Keyboard::default();
        let none: [bool; 0] = [];
        let mut run = |listening: bool, pad: bool, from: f64, frames: usize| (0..frames).filter_map(|i| k.tick(listening, pad, from + i as f64 / 60.0)).map(|a| a.contains("open")).collect::<Vec<_>>();
        assert_eq!(run(false, true, 10.0, 60), none);
        assert_eq!(run(true, true, 11.0, 60), vec![true]);
        assert_eq!(run(false, true, 12.0, 3), none, "a frame or two without asking is the same field");
        assert_eq!(run(true, true, 12.05, 60), none);
        assert_eq!(run(false, true, 13.05, 60), vec![false]);
        assert_eq!(run(true, false, 20.0, 60), none, "clicked with the mouse: there's a keyboard there");
        assert_eq!(run(false, false, 21.0, 60), none);
    }

    #[test]
    fn only_where_steam_says_so() {
        let with = |name: &'static str, value: &'static str| steam_has_one(|n| (n == name).then(|| value.into()));
        assert!(with("SteamDeck", "1") && with("SDL_ENABLE_STEAM_SCREEN_KEYBOARD", "1"));
        assert!(!with("SteamDeck", "0") && !with("SDL_ENABLE_STEAM_SCREEN_KEYBOARD", "0") && !with("HOME", "1"));
    }
}
