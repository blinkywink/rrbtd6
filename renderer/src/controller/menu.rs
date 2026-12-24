//! The hand in the menus, in a match those that are open there: the left stick or the D-pad sends it to the next button
//! that way, and it glides there and rests just under the middle. In a list that goes on out of
//! sight the list scrolls along. LT held, or A held on something, moves it freely as in a match.
use super::core::{Core, DIRECTIONS, Now, Out, Place};
use super::settings::Settings;
use super::shape::Repeat;
use super::targets::{self, Target};
use macroquad::math::{Rect, Vec2};

/// How quick the glide is (a spring without a bounce): most of the way in a tenth of a second.
const GLIDE: f32 = 30.0;
/// The stick this far out goes to the next button, and is let go under the lower one, so a stick
/// that springs back past its middle doesn't count.
const PUSH: f32 = 0.5;
const LET_GO: f32 = 0.3;
/// Held it goes on, this many seconds from one button to the next.
const PACE: f64 = 0.16;
/// Held in one direction, the other has to be this much stronger to count.
const TURN: f32 = 1.4;
/// With nothing that way, the stick's other direction is meant if it's at least this strong.
const ASIDE: f32 = 0.35;
/// Seconds with no button under the hand before it goes to the nearest, and at least this long after
/// A, so a second press of A can't land on what has just opened.
const LOST: f64 = 0.2;
const AFTER_A: f64 = 0.35;
/// A held this long on a button starts to drag it.
const TAP: f64 = 0.2;
/// What a wheel notch usually scrolls, of the window's height, until the list has shown it.
const NOTCH: f32 = 0.14;
/// A list that hasn't moved for this long won't.
const STUCK: f64 = 0.2;

/// The button the hand is on, or on its way to.
#[derive(Clone, Copy, Debug)]
struct Goal { target: Target, moving: bool }

/// A list scrolling until the goal shows: since it last moved, where the goal was at first and in
/// the last frame, the notches sent up to this frame, the last one and the one before.
#[derive(Clone, Copy, Debug)]
struct Scroll { from: Target, moved: f64, first: f32, last: f32, sent: [f32; 3], notch: f32, still: u8 }

/// A flick that was made: from this button to that one.
#[derive(Clone, Copy, Debug)]
struct Step { from: Target, to: Target, way: Vec2 }
/// So many are remembered, and so many pages.
const STEPS: usize = 32;
const PAGES: usize = 12;

/// A page as its buttons have it (their numbers, sorted), and the one the hand was on.
#[derive(Clone, Debug, Default)]
struct Page { ids: Vec<u64>, on: Option<Target> }

impl Page {
    /// How much two pages have in common, 0 to 1.
    fn like(&self, ids: &[u64]) -> f32 {
        let both = ids.iter().filter(|id| self.ids.binary_search(id).is_ok()).count();
        both as f32 / self.ids.len().max(ids.len()).max(1) as f32
    }
}

#[derive(Default)]
pub struct Menu {
    /// The way the hand came, for going back it.
    steps: Vec<Step>,
    /// The page that's shown, those before it, and since when the hand is due where it was on this one.
    page: Page,
    pages: Vec<Page>,
    back: Option<(Target, f64)>,
    goal: Option<Goal>,
    speed: Vec2,
    /// Where the hand was last seen or put.
    put: Option<Vec2>,
    /// The direction the stick is held in, and its repeat.
    stick: Option<usize>,
    repeat: Repeat,
    /// It has to come back to its middle first.
    centre: bool,
    scroll: Option<Scroll>,
    /// A list that doesn't scroll.
    stuck: Option<Rect>,
    /// A was pressed for a goal that isn't there yet.
    pending: bool,
    /// The player has put the hand where it is without a button in mind.
    free: bool,
    lost: Option<f64>,
    pressed: f64,
}

impl Menu {
    #[cfg(test)]
    pub(super) fn remembers(&self) -> usize { self.steps.len() + self.pages.iter().map(|p| 1 + p.ids.len()).sum::<usize>() }
    pub(super) fn put(&mut self, at: Vec2) { self.put = Some(at); }
    /// Where the hand is as a frame starts. Not where it was left: a mouse has moved it, and it's the
    /// mouse's until the stick or the D-pad sends it off again.
    pub(super) fn moved_by_mouse(&mut self, at: Vec2) {
        if self.put.is_some_and(|put| at.distance(put) > 2.0) { *self = Self { free: true, pressed: self.pressed, page: std::mem::take(&mut self.page), pages: std::mem::take(&mut self.pages), ..Self::default() }; }
        self.put = Some(at);
    }
}

impl Core {
    /// Whether this screen has buttons to go to.
    pub(super) fn has_buttons(&self, place: Place) -> bool { place != Place::Match && !self.targets.is_empty() }

    /// One frame of the hand in a menu.
    pub(super) fn menu(&mut self, place: Place, now: Now, settings: &Settings, out: &mut impl Out) {
        self.track(now);
        let (stick, wheel) = self.sticks(settings);
        // (Freely: LT. The slower the further it's pulled, as in a match.)
        if self.pads.l2() > 0.2 {
            self.menu.stick = None;
            if self.point(now, settings, self.pads.l2(), self.friction(now), out) { self.dragged(); self.menu.free = true; }
        } else if let Some(way) = self.pushed(Vec2::new(stick.x, -stick.y), now) {
            self.head(way, now, out);
        }
        for (i, (button, way)) in DIRECTIONS.into_iter().enumerate() {
            let held = self.pads.held.has(button) || self.pads.pressed.has(button);
            if self.repeat[i].tick(held, now.time) { self.head([Some(way), None], now, out); }
        }
        if wheel.y != 0.0 { self.forget(); self.menu.free = false; }
        self.turn_page(place, now);
        self.settle(place, now);
        self.follow(now, out);
        self.glide(now, out);
    }

    /// The hand is wherever it is, on its way to nothing.
    pub(super) fn forget(&mut self) {
        (self.menu.goal, self.menu.scroll, self.menu.pending, self.menu.speed, self.menu.lost) = (None, None, false, Vec2::ZERO, None);
    }

    /// A has only just gone down on a button: maybe a tap, with the next push of the stick already on its way.
    pub(super) fn tapping(&self, place: Place, now: Now) -> bool { self.clicking() && self.has_buttons(place) && now.time - self.menu.pressed < TAP }

    /// The stick has moved what A holds: let go of A, it isn't a push as well.
    pub(super) fn dragged(&mut self) { self.forget(); self.menu.centre = true; }

    /// Another screen.
    pub(super) fn forget_menu(&mut self) { self.menu = Menu { pressed: self.menu.pressed, put: self.menu.put, page: std::mem::take(&mut self.menu.page), pages: std::mem::take(&mut self.menu.pages), ..Menu::default() }; }

    /// A: on the button the hand is on or on its way to, wherever it is by now. False: there's none.
    pub(super) fn press_goal(&mut self, now: Now, out: &mut impl Out) -> bool {
        if self.reach_goal(now, out) { return true; }
        if self.menu.goal.is_none() { return false; }
        self.press(now.time, out);
        true
    }

    /// The hand is on its way to a button.
    pub(super) fn heading(&self) -> bool { self.menu.goal.is_some() }

    /// For A: the hand is on its goal at once. True: that's still out of sight, and the click comes when it's there.
    pub(super) fn reach_goal(&mut self, now: Now, out: &mut impl Out) -> bool {
        self.menu.pressed = now.time;
        let Some(goal) = self.menu.goal else { return false };
        self.menu.pending = self.menu.scroll.is_some();
        if !self.menu.pending { self.arrive(goal.target, now, out); }
        self.menu.pending
    }

    fn arrive(&mut self, target: Target, now: Now, out: &mut impl Out) {
        let at = targets::rest(&self.targets, &target, now.size);
        if at != self.here { self.go(at, out); }
        self.menu.speed = Vec2::ZERO;
        self.menu.goal = Some(Goal { target, moving: false });
    }

    /// The goal as the screen has it now, or none if it's gone.
    fn track(&mut self, now: Now) {
        let Some(goal) = self.menu.goal else { return };
        let old = goal.target;
        let scrolling = self.menu.scroll.is_some();
        let known = self.targets.iter().chain(self.away.iter().filter(|_| scrolling)).find(|t| old.id != 0 && t.id == old.id)
            .filter(|t| scrolling || t.rect.center().distance(old.rect.center()) < 0.1 * now.size.y);
        // (A button with no number, or a new one in its place.)
        let there = || self.targets.iter().find(|t| t.rect.center().distance(old.rect.center()) < 0.25 * old.rect.w.min(old.rect.h));
        // (Its list has gone on scrolling: it's still that row, wherever it is now.)
        let carried = || self.targets.iter().chain(&self.away).find(|t| old.id != 0 && t.id == old.id && targets::same_list(t.list, old.list) && (t.whole.x - old.whole.x).abs() < 4.0);
        match known.or_else(there).copied() {
            Some(target) => self.menu.goal = Some(Goal { target, ..goal }),
            None => match carried().copied() { Some(t) => self.set_out(t, Some(t), now), None => self.forget() },
        }
    }

    /// The direction the stick is pushed in, when that counts: as it goes out, turned, or held. The
    /// stronger one first, then the other if it's strong enough to be meant.
    fn pushed(&mut self, stick: Vec2, now: Now) -> Option<[Option<Vec2>; 2]> {
        let menu = &mut self.menu;
        let far = stick.length();
        if far < if menu.stick.is_some() { LET_GO } else { PUSH } {
            menu.stick = None;
            menu.centre &= far >= LET_GO;
            menu.repeat = Repeat::default();
            return None;
        }
        if menu.centre { return None; }
        let along = |i: usize| stick.dot(DIRECTIONS[i].1);
        let best = (0..4).max_by(|a, b| along(*a).total_cmp(&along(*b))).unwrap_or(0);
        let way = match menu.stick { Some(old) if along(old) > 0.0 && along(best) < TURN * along(old) => old, _ => best };
        if menu.stick != Some(way) { menu.repeat = Repeat::default(); }
        menu.stick = Some(way);
        if !menu.repeat.every(PACE, true, now.time) { return None; }
        let other = (0..4).filter(|i| i % 2 != way % 2).find(|i| along(*i) > ASIDE * far);
        Some([Some(DIRECTIONS[way].1), other.map(|i| DIRECTIONS[i].1)])
    }

    /// Off to the next button that way.
    fn head(&mut self, ways: [Option<Vec2>; 2], now: Now, out: &mut impl Out) {
        self.menu.free = false;
        self.menu.pending = false;
        self.menu.back = None;
        let from = self.menu.goal.map(|g| g.target).or_else(|| {
            let on = targets::on(&self.targets, self.here)?;
            self.targets.iter().find(|t| t.rect == on).copied()
        });
        let Some(from) = from else {
            // (The hand is nowhere, as when a screen has just opened: any way leads to a button.)
            if let Some(t) = self.nearest() { self.set_out(t, None, now); }
            return;
        };
        // (Back the way it came: of a row, or a column, the button it came from, though another may be nearer.)
        let same = |a: &Target, b: &Target| if a.id != 0 { a.id == b.id } else { a.rect.center().distance(b.rect.center()) < 4.0 };
        if self.menu.steps.last().is_some_and(|s| !same(&s.to, &from)) { self.menu.steps.clear(); }
        if let Some(s) = self.menu.steps.last().copied().filter(|s| ways[0] == Some(-s.way)) {
            let (to, old) = (self.following(&from, -s.way), self.targets.iter().chain(&self.away).find(|t| same(t, &s.from)).copied());
            let abreast = |a: Rect, b: Rect| if s.way.y != 0.0 { a.y < b.bottom() && b.y < a.bottom() } else { a.x < b.right() && b.x < a.right() };
            if let (Some(to), Some(old)) = (to, old) && abreast(to.whole, old.whole) {
                self.menu.steps.pop();
                self.set_out(old, Some(from), now);
                return;
            }
        }
        for way in ways.into_iter().flatten() {
            if let Some(to) = self.following(&from, way) {
                if self.menu.steps.len() == STEPS { self.menu.steps.remove(0); }
                self.menu.steps.push(Step { from, to, way });
                self.set_out(to, Some(from), now);
                return;
            }
        }
        // The end of the page: maybe there's more to scroll to.
        if let Some(way) = ways[0].filter(|w| w.y != 0.0) { out.wheel(-way.y * super::core::SCROLL_STEP); }
    }

    fn nearest(&self) -> Option<Target> {
        let (_, at) = targets::nearest(&self.targets, self.here)?;
        self.targets.iter().find(|t| t.rect.center() == at).copied()
    }

    /// The next button that way: up and down in a list first its next row, also one that's out of
    /// sight, then the rest of the screen.
    fn following(&self, from: &Target, way: Vec2) -> Option<Target> {
        let list = from.list.filter(|l| way.y != 0.0 && !targets::same_list(Some(*l), self.menu.stuck));
        if list.is_some() {
            let in_list = self.targets.iter().chain(&self.away).filter(|t| targets::same_list(t.list, list));
            if let Some(t) = targets::row(in_list.map(|t| (t.whole, t)), from.whole, way) { return Some(*t); }
        }
        // (Left and right stay in the row or leave the list: another of its rows is up or down.)
        let row = |t: &&Target| way.y != 0.0 || from.list.is_none() || !targets::same_list(t.list, from.list) || t.rect.y < from.rect.bottom() && t.rect.bottom() > from.rect.y;
        let next = targets::ahead(self.targets.iter().filter(row).map(|t| (t.rect, t)), from.rect, way);
        // (Nothing below but a button in the corner: that one, or there may be no way to it.)
        let far = || self.targets.iter().filter(|t| if way.y > 0.0 { t.rect.y >= from.rect.bottom() } else { t.rect.bottom() <= from.rect.y })
            .min_by(|a, b| { let far = |r: Rect| (r.center() - from.rect.center()).length(); far(a.rect).total_cmp(&far(b.rect)) });
        next.or_else(|| far().filter(|_| way.y != 0.0)).copied()
    }

    /// Tests: the buttons that can't be got to from this one, by flicks and lists that scroll.
    #[cfg(test)]
    pub(crate) fn out_of_reach(&self, from: usize) -> Vec<Target> {
        let all: Vec<Target> = self.targets.iter().chain(&self.away).copied().collect();
        let (mut been, mut next) = (vec![false; all.len()], vec![from]);
        while let Some(i) = next.pop() {
            if std::mem::replace(&mut been[i], true) { continue; }
            // (On a row that was out of sight the list has scrolled there.)
            let by = lacking(&all[i]);
            let mut there = Core::default();
            for t in &all {
                let moved = if targets::same_list(t.list, all[i].list) { Rect::new(t.whole.x, t.whole.y - by, t.whole.w, t.whole.h) } else { t.whole };
                let rect = t.list.map_or(moved, |l| moved.intersect(l).unwrap_or(Rect::new(moved.x, l.y, 0.0, 0.0)));
                if rect.w * rect.h < 0.5 * moved.w * moved.h { there.away.push(Target { rect, whole: moved, ..*t }); } else { there.targets.push(Target { rect, whole: moved, ..*t }); }
            }
            let Some(from) = there.targets.iter().find(|t| t.id == all[i].id).copied() else { continue };
            next.extend(DIRECTIONS.iter().filter_map(|(_, way)| { let to = there.following(&from, *way)?; all.iter().position(|o| o.id == to.id) }));
        }
        all.iter().zip(been).filter(|(_, b)| !b).map(|(t, _)| *t).collect()
    }

    fn set_out(&mut self, target: Target, from: Option<Target>, now: Now) {
        self.menu.goal = Some(Goal { target, moving: true });
        self.menu.lost = None;
        self.menu.scroll = from.filter(|_| lacking(&target) != 0.0 && !targets::same_list(target.list, self.menu.stuck)).map(|from| {
            let notch = self.menu.scroll.map_or(NOTCH * now.size.y, |s| s.notch);
            Scroll { from, moved: now.time, first: target.whole.y, last: target.whole.y, sent: [0.0; 3], notch, still: 0 }
        });
    }

    /// Another page: the hand will go where it was on it, if it has been there.
    fn turn_page(&mut self, place: Place, now: Now) {
        let mut ids: Vec<u64> = self.targets.iter().chain(&self.away).map(|t| t.id).filter(|id| *id != 0).collect();
        if ids.is_empty() { return; }
        ids.sort_unstable();
        if self.menu.page.like(&ids) < 0.5 {
            let on = self.menu.pages.iter().rposition(|p| p.like(&ids) >= 0.7).and_then(|i| self.menu.pages.remove(i).on);
            let old = std::mem::replace(&mut self.menu.page, Page { ids, on });
            if old.on.is_some() {
                self.menu.pages.retain(|p| p.like(&old.ids) < 0.7);
                if self.menu.pages.len() == PAGES { self.menu.pages.remove(0); }
                self.menu.pages.push(old);
            }
            self.menu.steps.clear();
            // (Not at victory and defeat, where nothing is chosen for the player.)
            self.menu.back = on.filter(|_| place != Place::End && !self.mouse_last).map(|t| (t, now.time));
            if self.menu.back.is_some() { self.forget(); }
        } else {
            self.menu.page.ids = ids;
        }
        if let Some((t, since)) = self.menu.back {
            if now.time - since < LOST || now.time - self.menu.pressed < AFTER_A || self.clicking() { return; }
            self.menu.back = None;
            if let Some(to) = self.targets.iter().chain(&self.away).find(|o| o.id == t.id).copied() { let from = self.nearest(); self.set_out(to, from, now); }
        } else if let Some(goal) = self.menu.goal {
            self.menu.page.on = Some(goal.target);
        }
    }

    /// No button under the hand: it goes to the nearest, unless the player has put it there or a
    /// match has just ended (nothing is chosen for the player).
    fn settle(&mut self, place: Place, now: Now) {
        if self.menu.goal.is_some() || self.menu.back.is_some() || self.menu.free || self.mouse_last || place == Place::End || self.clicking() || self.match_play.busy() { self.menu.lost = None; return; }
        let since = *self.menu.lost.get_or_insert(now.time);
        if now.time - since < LOST || now.time - self.menu.pressed < AFTER_A { return; }
        let on = targets::on(&self.targets, self.here);
        if let Some(t) = self.targets.iter().find(|t| Some(t.rect) == on).copied().or_else(|| self.nearest()) { self.set_out(t, None, now); }
    }

    /// Scrolls the goal's list until all of it shows.
    fn follow(&mut self, now: Now, out: &mut impl Out) {
        let (Some(goal), Some(mut s)) = (self.menu.goal, self.menu.scroll) else { return };
        let y = goal.target.whole.y;
        if (y - s.last).abs() > 0.5 { (s.moved, s.still) = (now.time, 0); } else { s.still = s.still.saturating_add(1); }
        s.last = y;
        // (What a notch does here, from what the notches of two frames ago have done.)
        let ratio = (s.first - y) / s.sent[2];
        if s.sent[2].abs() > 0.2 && (5.0..2000.0).contains(&ratio) { s.notch = ratio; }
        let lack = lacking(&goal.target);
        let shows = self.targets.iter().any(|t| t.id == goal.target.id && t.id != 0);
        let stuck = now.time - s.moved > STUCK;
        let mut notches = 0.0;
        if lack.abs() >= 1.0 && !stuck {
            notches = lack / s.notch * (1.0 - (-18.0 * now.dt.clamp(0.0, 0.05)).exp());
            out.wheel(-notches);
        }
        s.sent = [s.sent[0] + notches, s.sent[0], s.sent[1]];
        self.menu.scroll = Some(s);
        // (All of it shows and it holds still: near the list's end there may be no room beyond it.)
        let whole = goal.target.list.is_none_or(|l| goal.target.whole.y >= l.y - 1.0 && goal.target.whole.bottom() <= l.bottom() + 1.0);
        if shows && s.still >= 2 && (lack.abs() < 1.0 || stuck || whole && self.menu.pending) {
            self.menu.scroll = None;
            if std::mem::take(&mut self.menu.pending) {
                self.arrive(goal.target, now, out);
                self.match_play.click_here(out);
            }
        } else if stuck && !shows {
            // This list doesn't scroll after all. On to what's in sight.
            self.menu.stuck = goal.target.list;
            self.menu.pending = false;
            self.menu.scroll = None;
            let next = targets::ahead(self.targets.iter().map(|t| (t.rect, t)), s.from.rect, if s.from.whole.y < s.first { Vec2::Y } else { Vec2::NEG_Y }).copied();
            self.set_out(next.unwrap_or(s.from), None, now);
        }
    }

    /// One frame nearer.
    fn glide(&mut self, now: Now, out: &mut impl Out) {
        let Some(goal) = self.menu.goal else { return };
        if self.match_play.busy() { return; }
        let mut at = targets::rest(&self.targets, &goal.target, now.size);
        // (Still out of sight: to the list's edge, where it will come up.)
        if let Some(l) = goal.target.list.filter(|_| self.menu.scroll.is_some()) { at.y = at.y.clamp(l.y + 4.0, (l.bottom() - 4.0).max(l.y + 4.0)); }
        let at = at.clamp(Vec2::ZERO, (now.size - Vec2::ONE).max(Vec2::ZERO));
        if !goal.moving && at == self.here { return; }
        let (dt, off) = (now.dt.clamp(0.0, 0.05), self.here - at);
        let (fade, push) = ((-GLIDE * dt).exp(), self.menu.speed + off * GLIDE);
        let to = (at + (off + push * dt) * fade).clamp(Vec2::ZERO, (now.size - Vec2::ONE).max(Vec2::ZERO));
        self.menu.speed = (self.menu.speed - push * GLIDE * dt) * fade;
        let there = to.distance(at) < 0.75 && self.menu.speed.length() < 60.0;
        self.slide(if there { at } else { to }, out);
        if there { self.menu.speed = Vec2::ZERO; }
        self.menu.goal = Some(Goal { moving: !there, ..goal });
    }
}

/// How far its list has to scroll (down the list is more than 0) until all of it shows, with a
/// little of what comes next.
fn lacking(t: &Target) -> f32 {
    let Some(l) = t.list else { return 0.0 };
    let w = t.whole;
    let room = (w.h * 0.3).min(40.0).min((l.h - w.h) / 2.0).max(0.0);
    if w.bottom() + room > l.bottom() { w.bottom() + room - l.bottom() } else if w.y - room < l.y { w.y - room - l.y } else { 0.0 }
}

