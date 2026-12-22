//! The buttons on the screen, for the D-pad. The menus say so themselves: a node asked for its click
//! (`Node::clicked`) or drawn as a Button (uitree.rs) is one, unless a popup has the input. Kept
//! only while a controller is connected; a frame's buttons are used in the next.
use macroquad::math::{Rect, Vec2};
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub rect: Rect,
    /// The button that closes a popup.
    pub close: bool,
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static SEEN: RefCell<Vec<Target>> = const { RefCell::new(Vec::new()) };
}

/// Whether anybody wants to know: the one check without a controller.
pub fn watching() -> bool { ON.get() }

/// This button is on the screen: the part of it that shows, all of it, and its name or path.
pub fn seen(shown: Rect, whole: Rect, name: &str) {
    // (Cut off by a list's edge: not before half of it shows.)
    if shown.w < 8.0 || shown.h < 8.0 || shown.w * shown.h < 0.5 * whole.w * whole.h { return; }
    let close = matches!(name.rsplit('/').next(), Some("CancelButton" | "CloseButton" | "Close" | "Cancel" | "CloseBtn" | "CancelBtn"));
    SEEN.with_borrow_mut(|s| s.push(Target { rect: shown, close }));
}

/// The last frame's buttons, once each, and whether to go on collecting.
pub fn turn(on: bool, size: Vec2, into: &mut Vec<Target>) {
    ON.set(on);
    into.clear();
    SEEN.with_borrow_mut(|s| {
        for t in s.drain(..) {
            let (at, r) = (t.rect.center(), t.rect);
            // (As large as the screen: "click anywhere", not a button to go to.)
            let fits = r.w * r.h < 0.35 * size.x * size.y && Rect::new(0.0, 0.0, size.x, size.y).contains(at);
            match into.iter_mut().find(|o| o.rect.center().distance_squared(at) < 36.0) {
                Some(same) => same.close |= t.close,
                None if fits => into.push(t),
                None => {}
            }
        }
    });
}

/// The next button in a direction (`way` has y down) from the one the pointer is on, or from the
/// pointer: straight ahead and near before off to the side.
pub fn next(targets: &[Target], from: Vec2, way: Vec2) -> Option<Vec2> {
    let on = targets.iter().map(|t| t.rect).filter(|r| r.contains(from)).min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)))
        .unwrap_or(Rect::new(from.x, from.y, 0.0, 0.0));
    // Both as (along, across), along growing the way it goes.
    let span = |r: Rect| {
        let (x, y) = ((r.x, r.right()), (r.y, r.bottom()));
        let (along, across) = if way.x != 0.0 { (x, y) } else { (y, x) };
        if way.x + way.y < 0.0 { ((-along.1, -along.0), across) } else { (along, across) }
    };
    let (a, c) = span(on);
    let mid = |s: (f32, f32)| (s.0 + s.1) / 2.0;
    targets.iter().filter_map(|t| {
        let (ta, tc) = span(t.rect);
        let ahead = mid(ta) - mid(a);
        if ahead < 8.0 { return None; }
        let gap = (ta.0 - a.1).max(0.0);
        let aside = (tc.0 - c.1).max(c.0 - tc.1).max(0.0);
        // (More aside than ahead is another direction.)
        // (Along a row, anything in the row comes first, however far.)
        let off_row = if way.x != 0.0 && aside > 0.0 { 1e5 } else { 0.0 };
        (aside <= ahead * 1.5).then_some((off_row + gap + aside * 3.0 + (mid(tc) - mid(c)).abs() * 0.3 + ahead * 0.1, t.rect.center()))
    }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, at)| at)
}
