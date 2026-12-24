//! The buttons on the screen, for the D-pad. The menus say so themselves: a node asked for its click
//! (`Node::clicked`) or drawn as a Button or another control (uitree.rs) is one, unless a popup has the input. Kept
//! only while a controller is connected; a frame's buttons are used in the next.
use macroquad::math::{Rect, Vec2};
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// The part of it that shows.
    pub rect: Rect,
    /// The button that closes a popup.
    pub close: bool,
    /// All of it, and the list it scrolls in, if it's in one.
    pub whole: Rect,
    pub list: Option<Rect>,
    /// The same button has the same number from frame to frame, wherever it moves (0: not known).
    pub id: u64,
    /// An option of an open dropdown's list: the list has the next click, wherever it goes.
    pub option: bool,
    /// A slider's handle.
    pub slider: bool,
}

impl Target {
    #[cfg(test)]
    pub fn new(rect: Rect, close: bool) -> Self { Self { rect, close, whole: rect, list: None, id: 0, option: false, slider: false } }
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static SEEN: RefCell<Vec<Target>> = const { RefCell::new(Vec::new()) };
}

/// Whether anybody wants to know: the one check without a controller.
pub fn watching() -> bool { ON.get() }

/// This button is on the screen: the part of it that shows, all of it, and its name or path.
pub fn seen(shown: Rect, whole: Rect, name: &str) { if ON.get() { add(shown, whole, None, name); } }

/// The same as it's drawn, when its place in a list is known as well.
pub fn drawn(shown: Rect, whole: Rect, list: Option<Rect>, name: &str) { add(shown, whole, Some(list), name); }

const MOST: usize = 20_000;

fn add(shown: Rect, whole: Rect, drawn: Option<Option<Rect>>, name: &str) {
    // (Lists scroll with the right stick; their scrollbars would only be in the way.)
    if name.contains("Scrollbar") { return; }
    let close = matches!(name.rsplit('/').next(), Some("CancelButton" | "CloseButton" | "Close" | "Cancel" | "CloseBtn" | "CancelBtn"));
    // (FNV-1a. `turn` makes it one of a kind.)
    let id = if drawn.is_some() { name.bytes().fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) } else { 0 };
    // (More than any screen has: whoever is drawing has stopped starting frames, as a loading screen might.)
    SEEN.with_borrow_mut(|s| if s.len() < MOST { s.push(Target { rect: shown, close, whole, list: drawn.flatten(), id, option: option(name), slider: name.rsplit('/').next().is_some_and(|n| n.contains("Slider")) }) });
}

#[cfg(test)]
pub fn seen_now() -> usize { SEEN.with_borrow(Vec::len) }

/// What comes next lies over everything so far and takes every click, as a popup does.
pub fn curtain() { if ON.get() { SEEN.with_borrow_mut(Vec::clear); } }

/// An option of an open dropdown's list (TMP_Dropdown: "Option" and its number).
fn option(name: &str) -> bool { name.rsplit('/').next().and_then(|n| n.strip_prefix("Option")).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) }

/// The last frame's buttons, once each, and whether to go on collecting. `away`: those that are
/// further up or down in a list, out of sight.
pub fn turn(on: bool, size: Vec2, into: &mut Vec<Target>, away: &mut Vec<Target>) {
    ON.set(on);
    into.clear();
    away.clear();
    let mut names = std::collections::HashMap::<u64, u64>::new();
    SEEN.with_borrow_mut(|s| {
        if !on { s.clear(); }
        if s.iter().any(|t| t.option) { s.retain(|t| t.option); }
        for mut t in s.drain(..) {
            if t.id != 0 {
                let n = names.entry(t.id).or_default();
                *n += 1;
                t.id = t.id.wrapping_add(n.wrapping_mul(0x9e37_79b9_7f4a_7c15)).max(1);
            }
            let (at, r) = (t.rect.center(), t.rect);
            // (Cut off by a list's edge: not before half of it shows.)
            if r.w < 8.0 || r.h < 8.0 || r.w * r.h < 0.5 * t.whole.w * t.whole.h {
                if t.id != 0 && t.list.is_some_and(|l| in_reach(t.whole, l)) { away.push(t); }
                continue;
            }
            // (As large as the screen: "click anywhere", not a button to go to.)
            let fits = r.w * r.h < 0.35 * size.x * size.y && Rect::new(0.0, 0.0, size.x, size.y).contains(at);
            match into.iter_mut().find(|o| o.rect.center().distance_squared(at) < 36.0) {
                Some(same) => {
                    same.close |= t.close;
                    if same.id == 0 && t.id != 0 { (same.id, same.whole, same.list) = (t.id, t.whole, t.list); }
                }
                None if fits => into.push(t),
                None => {}
            }
        }
    });
}

/// Whether scrolling this list up or down could show that button.
fn in_reach(whole: Rect, list: Rect) -> bool {
    let across = whole.right().min(list.right()) - whole.x.max(list.x);
    whole.w >= 8.0 && whole.h >= 8.0 && list.h >= 40.0 && whole.h <= list.h && across >= 0.5 * whole.w
}

/// The same list: the frame it shows in is the same.
pub fn same_list(a: Option<Rect>, b: Option<Rect>) -> bool {
    a.zip(b).is_some_and(|(a, b)| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.w - b.w).abs() + (a.h - b.h).abs() < 2.0)
}

/// Where the hand rests on a button: under its middle, so the fingertip points at it and covers
/// neither its picture nor its text, but always on that button and nothing that lies over it.
pub fn rest(targets: &[Target], t: &Target, size: Vec2) -> Vec2 {
    let (r, c) = (t.rect, t.rect.center());
    let low = (r.h * 0.3).min(size.y * 0.05);
    [low, low * 0.5, 0.0, -low].into_iter().map(|y| c + Vec2::new(0.0, y)).find(|at| on(targets, *at) == Some(r)).unwrap_or(c)
}

/// The button under this point (the smallest, where one lies on another).
pub fn on(targets: &[Target], at: Vec2) -> Option<Rect> {
    targets.iter().map(|t| t.rect).filter(|r| r.contains(at)).min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)))
}

/// The nearest button and how far off its edge is.
pub fn nearest(targets: &[Target], at: Vec2) -> Option<(f32, Vec2)> {
    let off = |r: Rect| at.distance(at.clamp(Vec2::new(r.x, r.y), Vec2::new(r.right(), r.bottom())));
    targets.iter().map(|t| (off(t.rect), t.rect.center())).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The next button in a direction (`way` has y down) from the one the pointer is on, or from the
/// pointer: where its middle is.
pub fn next(targets: &[Target], from: Vec2, way: Vec2) -> Option<Vec2> {
    let on = on(targets, from).unwrap_or(Rect::new(from.x, from.y, 0.0, 0.0));
    ahead(targets.iter().map(|t| (t.rect, t)), on, way).map(|t| t.rect.center())
}

/// The next of these in a direction from `on`: straight ahead and near before off to the side.
pub fn ahead<T>(all: impl Iterator<Item = (Rect, T)>, on: Rect, way: Vec2) -> Option<T> {
    // Both as (along, across), along growing the way it goes.
    let span = |r: Rect| {
        let (x, y) = ((r.x, r.right()), (r.y, r.bottom()));
        let (along, across) = if way.x != 0.0 { (x, y) } else { (y, x) };
        if way.x + way.y < 0.0 { ((-along.1, -along.0), across) } else { (along, across) }
    };
    let (a, c) = span(on);
    let mid = |s: (f32, f32)| (s.0 + s.1) / 2.0;
    all.filter_map(|(rect, t)| {
        let (ta, tc) = span(rect);
        let ahead = mid(ta) - mid(a);
        if ahead < 8.0 { return None; }
        let gap = (ta.0 - a.1).max(0.0);
        let aside = (tc.0 - c.1).max(c.0 - tc.1).max(0.0);
        // (Along a row, anything in the row comes first, however far. More aside than ahead is
        // another direction: up and down it isn't taken, since a list scrolls there; left and right
        // it's the last choice, so no button is out of reach.)
        let steep = aside > ahead * 1.5;
        let off_row = if way.x == 0.0 || aside <= 0.0 { 0.0 } else if steep { 1e6 } else { 1e5 };
        (way.x != 0.0 || !steep).then_some((off_row + gap + aside * 3.0 + (mid(tc) - mid(c)).abs() * 0.3 + ahead * 0.1, t))
    }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, t)| t)
}

/// Up or down a list: as `ahead`, and no row in between is left out because what it holds is further to the
/// side (a list of settings has a switch here and a slider's handle there).
pub fn row<T: Copy>(all: impl Iterator<Item = (Rect, T)> + Clone, on: Rect, way: Vec2) -> Option<T> {
    let mut best = ahead(all.clone().map(|a| (a.0, a)), on, way);
    let gap = |a: Rect, b: Rect| if way.y > 0.0 { b.y - a.bottom() } else { a.y - b.bottom() };
    // (The nearest to the side in the first row that lies wholly between.)
    while let Some(next) = all.clone().filter(|(r, _)| gap(on, *r) >= -1.0 && best.is_none_or(|(b, _)| gap(*r, b) >= -1.0)).min_by(|a, b| {
        let far = |r: Rect| (gap(on, r) / (0.5 * r.h)).floor() * 1e5 + (r.center().x - on.center().x).abs();
        far(a.0).total_cmp(&far(b.0))
    }) { best = Some(next); }
    best.map(|(_, t)| t)
}
