//! Settings > Advanced > Controller: its options, as that screen's own kinds of row (advanced.rs).
//! A button's row is changed like a hotkey: click it, then press the button.
use super::{STATE, State, binds, pad::Button, settings::Settings};
use crate::advanced::Row;

/// The rows in order: the options, then what each button does (`ACTIONS`).
pub const TITLES: [&str; 20] = [
    "Cursor Speed", "Swap Sticks", "Left Stick Dead Zone", "Right Stick Dead Zone", "Nintendo Buttons", "No Holding", "Button Layout",
    "Previous Tower", "Next Tower", "Upgrade Top Path", "Upgrade Middle Path", "Upgrade Bottom Path", "Change Targeting", "Next Ability",
    "Start / Fast Forward", "Sell (hold)", "Slow Cursor", "Powers", "Pause", "Hero",
];
const FIRST: usize = 7;
const LAYOUT: usize = 6;
/// The button sheet's, in its order, and one that has no button until it's given one.
const ACTIONS: [&str; TITLES.len() - FIRST] = ["previous_tower", "next_tower", "upgrade1", "upgrade2", "upgrade3", "targeting", "abilities", "play", "sell", "slow", "powers", "pause", "hero"];
const PRESS: &str = "Click, then press a button on the controller. A button that is taken swaps; the same button again takes it off.";
const DEAD: &str = "How far the stick moves before it counts. Raise it if the cursor drifts by itself.";
/// The dead zones' sliders end here.
const DEAD_MAX: f32 = 0.5;

impl State {
    pub(super) fn settings(&mut self) -> &mut Settings {
        self.settings.get_or_insert_with(|| if cfg!(test) { Settings::default() } else { Settings::load(&crate::read_settings(&crate::root())) })
    }

    /// Changes the settings and saves them if that made a difference.
    pub(super) fn change(&mut self, f: impl FnOnce(&mut Settings)) {
        let s = self.settings();
        let before = s.clone();
        f(s);
        if *s != before && !cfg!(test) { crate::save_setting(&crate::root(), "controller", s.to_json()); }
    }

    /// A row waits for a button and got this one. A and B keep their jobs: they only end the wait.
    pub(super) fn got(&mut self, button: Button) {
        let Some(action) = self.waiting.take() else { return };
        self.change(|s| s.buttons.set(action, button));
    }
}

pub fn rows() -> Vec<Row> {
    STATE.with_borrow_mut(|s| {
        let waiting = s.waiting;
        let s = s.settings();
        let percent = |v: f32| format!("{}%", (v * 100.0).round());
        let mut layouts: Vec<String> = binds::LAYOUTS.iter().map(|l| l.name.into()).collect();
        let mine = s.buttons != binds::Binds::of(s.layout);
        if mine { layouts.push("Custom".into()); }
        let mut rows = vec![
            Row::Slider(TITLES[0], s.cursor_speed, percent(s.speed()), 0, "How fast a controller's stick moves the cursor."),
            Row::Toggle(TITLES[1], s.swap_sticks, "The right stick moves the cursor, and the left one jumps between towers and scrolls."),
            Row::Slider(TITLES[2], s.left_dead / DEAD_MAX, percent(s.left_dead), 0, DEAD),
            Row::Slider(TITLES[3], s.right_dead / DEAD_MAX, percent(s.right_dead), 0, DEAD),
            Row::Toggle(TITLES[4], s.nintendo, "A and B, and X and Y, change places, as they are printed on a Nintendo controller."),
            Row::Toggle(TITLES[5], s.no_hold, "Nothing needs a button held down. Sell sells at once, and A holds a slider until you press it again."),
            Row::Dropdown(TITLES[LAYOUT], if mine { layouts.len() - 1 } else { s.layout }, layouts, "What each controller button does in a match. Default puts every button back."),
        ];
        rows.extend(ACTIONS.iter().zip(&TITLES[FIRST..]).map(|(action, title)| {
            let now = if waiting == Some(*action) { "..." } else { s.buttons.button(action).map_or("None", binds::name) };
            Row::Dropdown(title, 0, vec![now.to_string()], PRESS)
        }));
        rows
    })
}

pub fn toggle(row: usize) {
    STATE.with_borrow_mut(|s| s.change(|s| match row {
        1 => s.swap_sticks = !s.swap_sticks,
        4 => s.nintendo = !s.nintendo,
        5 => s.no_hold = !s.no_hold,
        _ => {}
    }));
}

/// Slider `row` moved to `t` (0..=1), in steps, so a drag saves a few times and not every frame.
pub fn slide(row: usize, t: f32) {
    let t = t.clamp(0.0, 1.0);
    STATE.with_borrow_mut(|s| s.change(|s| match row {
        0 => s.cursor_speed = (t * 20.0).round() / 20.0,
        2 => s.left_dead = (t * DEAD_MAX * 50.0).round() / 50.0,
        3 => s.right_dead = (t * DEAD_MAX * 50.0).round() / 50.0,
        _ => {}
    }));
}

/// Button Layout's list: one of the ready-made ones.
pub fn pick(row: usize, option: usize) { if row == LAYOUT && option < binds::LAYOUTS.len() { STATE.with_borrow_mut(|s| s.change(|s| s.lay_out(option))); } }

/// A click on this row's button: true when it now waits for a controller button instead of
/// opening a list.
pub fn wait(title: &str) -> bool {
    let Some(i) = TITLES[FIRST..].iter().position(|t| *t == title) else { return false };
    STATE.with_borrow_mut(|s| s.waiting = Some(ACTIONS[i]));
    true
}

/// A button's name as it's printed on the controller, which is the same in every language.
#[cfg(test)]
pub fn printed(name: &str) -> bool { ["X", "Y", "LB", "RB", "LT", "RT", "View", "Menu"].contains(&name) }

/// Back while a row waits: true, and it no longer does.
pub fn stop_waiting() -> bool { STATE.with_borrow_mut(|s| s.waiting.take().is_some()) }

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(title: &str) -> String {
        rows().iter().find_map(|r| match r { Row::Dropdown(t, k, o, _) if *t == title => Some(o[*k].clone()), Row::Slider(t, _, v, ..) if *t == title => Some(v.clone()), _ => None }).unwrap()
    }

    #[test]
    fn a_row_takes_the_next_button() {
        assert_eq!(rows().iter().map(|r| match r { Row::Toggle(t, ..) | Row::Slider(t, ..) | Row::Dropdown(t, ..) => *t }).collect::<Vec<_>>(), TITLES);
        assert_eq!((shown("Pause"), shown("Hero"), shown("Button Layout")), ("Menu".into(), "None".into(), "Default".into()));
        assert!(!wait("Button Layout") && !wait("Window Size") && !stop_waiting());
        assert!(wait("Hero"));
        assert_eq!(shown("Hero"), "...");
        STATE.with_borrow_mut(|s| s.got(Button::R1));
        assert_eq!((shown("Hero"), shown("Next Tower"), shown("Button Layout")), ("RB".into(), "None".into(), "Custom".into()));
        // A button pressed with nothing waiting changes nothing.
        STATE.with_borrow_mut(|s| s.got(Button::L1));
        assert_eq!(shown("Hero"), "RB");
        // Back only ends the wait.
        assert!(wait("Pause") && stop_waiting() && !stop_waiting());
        assert_eq!(shown("Pause"), "Menu");
        pick(LAYOUT, 3);
        assert_eq!(shown("Hero"), "RB");
        pick(LAYOUT, 0);
        assert_eq!((shown("Hero"), shown("Next Tower"), shown("Button Layout")), ("None".into(), "RB".into(), "Default".into()));
    }

    #[test]
    fn a_waiting_row_gives_a_and_b_nothing() {
        for b in [Button::South, Button::East] {
            assert!(wait("Pause"));
            STATE.with_borrow_mut(|s| s.got(b));
            assert_eq!((shown("Pause"), stop_waiting()), ("Menu".into(), false));
        }
    }

    #[test]
    fn sliders_and_the_switch_reach_their_ends() {
        slide(0, 1.0);
        slide(2, 0.0);
        slide(3, 7.0);
        toggle(1);
        assert_eq!((shown("Cursor Speed"), shown("Left Stick Dead Zone"), shown("Right Stick Dead Zone")), ("400%".into(), "0%".into(), "50%".into()));
        assert!(matches!(rows()[1], Row::Toggle(_, true, _)));
        // Every action has a real hotkey or a line of the sheet, so no row does nothing.
        for a in ACTIONS { assert!(a == "hero" || binds::SHEET.iter().any(|(s, _)| *s == a), "{a}"); }
    }
}
