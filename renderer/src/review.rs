//! Review Map (InGame.isReviewMapMode): the finished map can be looked at, not changed.
//! The state machine and the action policy live here so they test without a window.

use crate::hud::Action;

/// Actions that stay live in review: closing the selection, the pops/damage eye, the pause gear,
/// and the ReviewMapReturn button. Everything else (upgrade, sell, targeting, placement, abilities,
/// powers, sandbox, mod events, ...) is refused. Selecting a tower is a map click, not an Action.
pub fn allowed(a: &Action) -> bool {
    matches!(a, Action::Close | Action::ShowPops(_) | Action::Pause | Action::ReviewReturn)
}

#[derive(Default)]
pub struct Review {
    /// Review Map pressed: the end screen is hidden and the map is read-only.
    pub active: bool,
    /// ReviewMapReturn pressed: the end screen reopens (next frame).
    pub return_pending: bool,
}

impl Review {
    /// The end screen's Review Map button.
    pub fn enter(&mut self) {
        self.active = true;
        self.return_pending = false;
    }
    /// Drops what review refuses; notes the return button.
    pub fn filter(&mut self, actions: &mut Vec<Action>) {
        if !self.active {
            return;
        }
        actions.retain(allowed);
        if actions.iter().any(|a| matches!(a, Action::ReviewReturn)) {
            self.return_pending = true;
        }
    }
    /// Whether the end screen opens this frame: a game that just ended, or the return button.
    #[cfg(test)]
    pub fn end_screen_due(&self, ended: bool, end_shown: bool) -> bool {
        ended && (!end_shown || self.return_pending)
    }
    /// The end screen opened: review is over.
    pub fn opened(&mut self) {
        *self = Review::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::TargetMode;

    fn refused() -> Vec<Action> {
        vec![
            Action::Buy(0), Action::Drag(0), Action::Go, Action::StartRounds, Action::Upgrade(1), Action::Sell,
            Action::SellRemoveable, Action::Target(TargetMode::First), Action::SetPoint, Action::MovePet(0),
            Action::MergeBeast(0), Action::DefaultPoint, Action::Upgrades(0), Action::Ability("x".into()),
            Action::TempleUpgrade(0, 0), Action::GeraldoItem(0), Action::Power("p".into()), Action::CamoPrio,
            Action::Hand(true), Action::Submerge, Action::Reverse, Action::Stance, Action::LeftTarget(TargetMode::First),
            Action::BankCollect(true), Action::BankDeposit, Action::ModEvent("a".into(), "b".into()),
        ]
    }

    #[test]
    fn review_refuses_every_changing_action() {
        let mut r = Review::default();
        r.enter();
        let mut acts = refused();
        r.filter(&mut acts);
        assert!(acts.is_empty());
        assert!(!r.return_pending);
    }

    #[test]
    fn review_keeps_look_only_actions() {
        let mut r = Review::default();
        r.enter();
        let mut acts = vec![Action::Close, Action::ShowPops(true), Action::Pause, Action::Sell];
        r.filter(&mut acts);
        assert_eq!(acts.len(), 3);
        assert!(!acts.iter().any(|a| matches!(a, Action::Sell)));
    }

    #[test]
    fn outside_review_nothing_is_filtered() {
        let mut r = Review::default();
        let mut acts = refused();
        let n = acts.len();
        r.filter(&mut acts);
        assert_eq!(acts.len(), n);
    }

    #[test]
    fn clicks_do_not_reopen_the_end_screen_only_the_return_button() {
        let mut r = Review::default();
        // The end screen opened once; Review Map pressed.
        assert!(r.end_screen_due(true, false));
        r.opened();
        r.enter();
        // Frames of clicks on the map and the panel: nothing reopens.
        for _ in 0..5 {
            let mut acts = vec![Action::Close, Action::ShowPops(false), Action::Upgrade(0)];
            r.filter(&mut acts);
            assert!(!r.end_screen_due(true, true));
        }
        // The return button.
        let mut acts = vec![Action::ReviewReturn];
        r.filter(&mut acts);
        assert!(r.end_screen_due(true, true));
        r.opened();
        assert!(!r.active && !r.end_screen_due(true, true));
    }

    #[test]
    fn return_button_does_nothing_unless_reviewing() {
        let mut r = Review::default();
        let mut acts = vec![Action::ReviewReturn];
        r.filter(&mut acts);
        assert!(!r.end_screen_due(true, true));
    }

    #[test]
    fn a_game_that_has_not_ended_never_opens_the_end_screen() {
        let mut r = Review::default();
        r.enter();
        r.return_pending = true;
        assert!(!r.end_screen_due(false, true));
    }
}
