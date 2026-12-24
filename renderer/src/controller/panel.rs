//! The selected tower's panel (docs/dev/CONTROLLER.md): the D-pad puts the hand on one of its upgrades or on its
//! targeting, and A presses that. The D-pad itself never buys, so a slip costs nothing.
use super::core::{Core, MatchView, Now, Out, Refused};
use super::pad::Button;
use super::play::{Field, GONE};
use macroquad::math::Vec2;

/// One of the panel's four: its three paths from top to bottom, and its targeting.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slot {
    /// This tower has it at all.
    pub there: bool,
    /// Its place on the screen, once the panel has been drawn.
    pub at: Option<Vec2>,
    pub can: Can,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Can { #[default] No, Dear, Yes }

/// The D-pad's directions, in the slots' order, and the hotkeys that do what a click there does.
const WAYS: [(Button, &str); 4] = [(Button::Up, "upgrade1"), (Button::Right, "upgrade2"), (Button::Down, "upgrade3"), (Button::Left, "targeting")];
/// Seconds after an upgrade in which A chooses nothing in a popup: it was meant for the next tier. (The temple and
/// the Paragon ask first.)
const BOUGHT: f64 = 0.4;

/// The hand is on this slot of this tower's panel, where it was put, and where it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick { tower: u64, on: usize, at: Option<Vec2>, pub back: Vec2 }

impl Core {
    /// The D-pad with a tower selected. True: A was for the panel, or for what was there a moment ago.
    pub(super) fn panel(&mut self, field: &dyn Field, game: &MatchView, now: Now, out: &mut impl Out) -> bool {
        self.keep(field, game, now, out);
        let Some(tower) = game.selected.filter(|_| !game.in_hand() && !game.in_menu && self.match_play.sale.is_none() && !self.match_play.took) else { self.match_play.pick = None; return false };
        for (i, (button, _)) in WAYS.into_iter().enumerate() {
            // (On the ability bar left and right go along it.)
            if !self.hands.pressed.has(button) || self.match_play.visit.is_some() && matches!(button, Button::Left | Button::Right) { continue; }
            let slots = field.panel_slots();
            // (A hero has one, for the next level: any way to the upgrades leads there.)
            let on = if i < 3 && slots.iter().take(3).filter(|s| s.there).count() == 1 { 0 } else { i };
            if !slots[on].there {
                // (A tower without targeting, say. A isn't for the upgrade the hand was on.)
                if self.match_play.pick.is_some() { self.leave(out); self.match_play.quiet = Some(now.time + GONE); }
                continue;
            }
            let play = &mut self.match_play;
            let back = play.pick.map(|p| p.back).or(play.visit.take().map(|v| v.back));
            let back = back.unwrap_or_else(|| if game.over_hud { self.map_spot(field, game) } else { self.here });
            (self.match_play.hop, self.match_play.pick) = (None, Some(Pick { tower, on, at: slots[on].at, back }));
            if let Some(at) = slots[on].at { self.go(at, out); }
        }
        let Some(p) = self.match_play.pick else { return false };
        if !self.hands.pressed.has(Button::South) || !self.free() { return false; }
        match field.panel_slots()[p.on].can {
            Can::Yes => { out.ask(WAYS[p.on].1); if p.on < 3 { self.match_play.bought = now.time; } }
            Can::Dear => out.refuse(Refused::Cash),
            Can::No => {}
        }
        true
    }

    /// The hand stays on its slot as the panel slides in or changes. With the tower gone it goes back to the map, and A,
    /// which was meant for the panel, does nothing for a moment.
    fn keep(&mut self, field: &dyn Field, game: &MatchView, now: Now, out: &mut impl Out) {
        let Some(p) = self.match_play.pick else { return };
        // (A mouse has moved it.)
        if p.at.is_some_and(|at| at.distance(self.here) > 2.0) { self.match_play.pick = None; return; }
        if game.selected != Some(p.tower) {
            self.match_play.pick = None;
            self.match_play.quiet = Some(now.time + GONE);
            if p.at.is_some() { self.go(p.back, out); }
            return;
        }
        let slot = field.panel_slots()[p.on];
        if !slot.there { self.leave(out); return; }
        if let Some(at) = slot.at && p.at.is_none_or(|was| was.distance(at) > 0.5) {
            self.match_play.pick = Some(Pick { at: Some(at), ..p });
            self.go(at, out);
        }
    }

    /// A popup that has just come up because of an upgrade: A isn't for it yet.
    pub(super) fn just_bought(&self, now: Now) -> bool { (0.0..BOUGHT).contains(&(now.time - self.match_play.bought)) }
}
