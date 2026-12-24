//! Which button does what in a match: the button sheet (docs/dev/CONTROLLER.md) unless changed in
//! Settings > Advanced > Controller (rows.rs).
//! A presses and B goes back whatever else changes, so nobody can lock themselves out, and menus
//! always work the same.
use super::pad::{Button, Buttons, Pads};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The sheet: what each button does. The names are the hotkeys' (keybinds.rs) where there is one.
pub const SHEET: [(&str, Button); 12] = [
    ("previous_tower", Button::L1), ("next_tower", Button::R1),
    ("upgrade1", Button::Up), ("upgrade2", Button::Right), ("upgrade3", Button::Down), ("targeting", Button::Left),
    ("abilities", Button::R2), ("play", Button::West), ("sell", Button::North), ("slow", Button::L2), ("powers", Button::Select), ("pause", Button::Start),
];
const NAMES: [(Button, &str); 16] = [
    (Button::South, "A"), (Button::East, "B"), (Button::West, "X"), (Button::North, "Y"), (Button::L1, "LB"), (Button::R1, "RB"), (Button::L2, "LT"), (Button::R2, "RT"),
    (Button::Select, "View"), (Button::Start, "Menu"), (Button::L3, "L3"), (Button::R3, "R3"), (Button::Up, "Up"), (Button::Right, "Right"), (Button::Down, "Down"), (Button::Left, "Left"),
];

/// Ready-made ones, by their names in Button Layout's list: the sheet with these changes (None: that action has no
/// button), the buttons that also press and go back, and whether the right stick moves the hand. What has no button is
/// done with the hand, on the game's own buttons.
pub struct Layout { pub name: &'static str, changes: &'static [(&'static str, Option<Button>)], also: &'static [(Button, Button)], pub right: bool }
impl Layout { pub fn changes(&self) -> &'static [(&'static str, Option<Button>)] { self.changes } }
pub const LAYOUTS: [Layout; 3] = [
    Layout { name: "Default", changes: &[], also: &[], right: false },
    // Left stick, D-pad, LB, LT, L3 and View.
    Layout { name: "Left Hand", changes: &[("previous_tower", None), ("slow", None), ("play", Some(Button::Select)), ("abilities", Some(Button::L3))], also: &[(Button::L1, Button::South), (Button::L2, Button::East)], right: false },
    // Right stick, A, B, X, Y, RB, RT, R3 and Menu.
    Layout { name: "Right Hand", changes: &[("targeting", Some(Button::R3))], also: &[], right: true },
];

/// The buttons that count as another one, for a layout and for a Nintendo controller, whose A and X are where B and Y
/// are on the sheet's.
pub fn swaps(layout: usize, nintendo: bool) -> &'static [(Button, Button)] {
    use Button::*;
    const TURNED: [(Button, Button); 6] = [(South, East), (East, South), (West, North), (North, West), (L1, South), (L2, East)];
    match (nintendo, LAYOUTS[layout].also) { (false, also) => also, (true, []) => &TURNED[..4], (true, _) => &TURNED }
}

pub fn name(button: Button) -> &'static str { NAMES.iter().find(|(b, _)| *b == button).map_or("", |(_, n)| n) }

/// Action -> button. One button never has two actions.
#[derive(Clone, Debug, PartialEq)]
pub struct Binds(BTreeMap<String, Button>);

impl Default for Binds {
    fn default() -> Self { Self(SHEET.iter().map(|(a, b)| (a.to_string(), *b)).collect()) }
}

impl Binds {
    pub fn of(layout: usize) -> Self {
        let mut all = Self::default();
        for (action, button) in LAYOUTS[layout].changes {
            match button { Some(b) => all.set(action, *b), None => { all.0.remove(*action); } }
        }
        all
    }
    pub fn button(&self, action: &str) -> Option<Button> { self.0.get(action).copied() }
    fn action(&self, button: Button) -> Option<String> { self.0.iter().find(|(_, b)| **b == button).map(|(a, _)| a.clone()) }

    /// This button for this action; whatever had it gets the action's old one, as a hotkey does.
    /// The same button again takes it off, and the button does what the sheet says once more.
    pub fn set(&mut self, action: &str, button: Button) {
        if matches!(button, Button::South | Button::East) { return; }
        let old = self.0.remove(action);
        if old == Some(button) {
            if let Some((sheet, _)) = SHEET.iter().find(|(a, b)| *b == button && !self.0.contains_key(*a)) { self.0.insert(sheet.to_string(), button); }
            return;
        }
        if let Some(other) = self.action(button) {
            self.0.remove(&other);
            if let Some(old) = old { self.0.insert(other, old); }
        }
        self.0.insert(action.to_string(), button);
    }

    /// Damaged entries, unknown buttons and a button given twice cost only themselves; what isn't
    /// mentioned keeps the sheet's button unless that one is taken.
    pub fn load(v: &Value) -> Self {
        let mut out = BTreeMap::new();
        let Some(saved) = v.as_object() else { return Self::default() };
        let mut taken = Buttons::default();
        for (action, v) in saved {
            let Some(button) = v.as_str().and_then(|n| NAMES.iter().find(|(_, name)| *name == n)).map(|(b, _)| *b) else { continue };
            if taken.has(button) || matches!(button, Button::South | Button::East) { continue; }
            taken.set(button, true);
            out.insert(action.clone(), button);
        }
        for (action, button) in SHEET {
            // ("": taken off on purpose.)
            let off = saved.get(action).and_then(Value::as_str) == Some("");
            if !off && !out.contains_key(action) && !taken.has(button) { taken.set(button, true); out.insert(action.into(), button); }
        }
        Self(out)
    }

    pub fn to_json(&self) -> Value {
        let mut all: serde_json::Map<String, Value> = SHEET.iter().map(|(a, _)| (a.to_string(), json!(""))).collect();
        all.extend(self.0.iter().map(|(a, b)| (a.clone(), json!(name(*b)))));
        Value::Object(all)
    }

    /// What the pads do, as if the buttons were where the sheet has them, and the other hotkeys
    /// that were pressed.
    pub fn read(&self, pads: &Pads) -> Hands {
        let mut h = Hands { l2: pads.l2(), ..Hands::default() };
        for b in [Button::South, Button::East] { h.held.set(b, pads.held.has(b)); h.pressed.set(b, pads.pressed.has(b)); }
        for (action, button) in &self.0 {
            let (held, pressed) = (pads.held.has(*button), pads.pressed.has(*button));
            match SHEET.iter().find(|(a, _)| a == action) {
                Some((_, sheet)) => { h.held.set(*sheet, held); h.pressed.set(*sheet, pressed); }
                None if pressed => h.others.push(action.clone()),
                None => {}
            }
        }
        // (LT slows by how far it's pulled; any other button for it is all or nothing.)
        if self.button("slow") != Some(Button::L2) { h.l2 = if h.held.has(Button::L2) { 1.0 } else { 0.0 }; }
        h
    }
}

/// The buttons of one frame of a match.
#[derive(Clone, Debug, Default)]
pub struct Hands { pub held: Buttons, pub pressed: Buttons, pub l2: f32, pub others: Vec<String> }

#[cfg(test)]
mod tests {
    use super::*;

    fn one_each(b: &Binds) { let mut seen = Buttons::default(); for button in b.0.values() { assert!(!seen.has(*button), "{b:?}"); seen.set(*button, true); } }

    #[test]
    fn a_button_that_is_taken_swaps() {
        let mut b = Binds::default();
        b.set("sell", Button::R1);
        assert_eq!((b.button("sell"), b.button("next_tower")), (Some(Button::R1), Some(Button::North)));
        // An action without one: the button's old action goes without, until it's taken off again.
        b.set("ability3", Button::R2);
        assert_eq!((b.button("ability3"), b.button("abilities")), (Some(Button::R2), None));
        b.set("ability3", Button::R2);
        assert_eq!((b.button("ability3"), b.button("abilities")), (None, Some(Button::R2)));
        // The stick clicks are free; A and B can't be given away.
        b.set("hero", Button::L3);
        b.set("play", Button::South);
        b.set("play", Button::East);
        assert_eq!((b.button("hero"), b.button("play")), (Some(Button::L3), Some(Button::West)));
        one_each(&b);
        assert_eq!(Binds::load(&b.to_json()), b);
    }

    #[test]
    fn any_order_of_changes_leaves_one_action_a_button() {
        let mut b = Binds::default();
        let actions = ["sell", "play", "ability1", "hero", "upgrade2", "pause", "tower:DartMonkey"];
        let mut n = 7u32;
        for _ in 0..2000 {
            n = n.wrapping_mul(1103515245).wrapping_add(12345);
            b.set(actions[(n >> 16) as usize % actions.len()], NAMES[(n >> 20) as usize % 16].0);
            one_each(&b);
            assert_eq!(Binds::load(&b.to_json()), b);
        }
    }

    #[test]
    fn damaged_buttons_cost_only_themselves() {
        let d = Binds::default();
        for junk in [json!(null), json!([]), json!("X"), json!(4), json!({}), json!({ "sell": 7, "play": null, "pause": "Turbo", "slow": {} })] { assert_eq!(Binds::load(&junk), d, "{junk}"); }
        // Twice the same button, and A for something else.
        let b = Binds::load(&json!({ "play": "RB", "sell": "RB", "pause": "A" }));
        one_each(&b);
        assert_eq!((b.button("play"), b.button("sell"), b.button("pause"), b.button("next_tower")), (Some(Button::R1), Some(Button::North), Some(Button::Start), None));
    }
}
