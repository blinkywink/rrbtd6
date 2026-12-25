//! The controls of a match, as the button sheet in docs/dev/CONTROLLER.md has them: towers from the
//! shop on the bumpers or the D-pad, jumping between towers, abilities, selling. Only
//! pointer, clicks and the hotkeys' names go out, and nothing is drawn: what a player sees is the
//! game's own hand, shop, tower panel and ability bar. What's on the map comes from `Field`, which
//! can look but not touch.
use super::beside::Beside;
use super::core::{Core, DIRECTIONS, MatchView, Now, Out, Refused, STICKY};
use super::pad::Button;
use super::panel::{Pick, Slot};
use super::settings::Settings;
use super::shape::Repeat;
use super::targets;
use macroquad::math::{Rect, Vec2};
use macroquad::prelude::KeyCode;

/// A tower that can be selected: where to click for it (screen), and whether part of the HUD lies
/// over that spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tower { pub id: u64, pub at: Vec2, pub covered: bool }

/// A tower in the shop, in the shop's order. `dear`: only the cash is missing.
#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub id: String, pub hero: bool, pub can_buy: bool, pub dear: bool }

/// The shop's tile of a tower: where it is, also when it's scrolled out of sight, and whether it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile { pub rect: Rect, pub shows: bool }

/// An ability in the bar, in the bar's order: which one it is, where its icon is, and whether it can be used now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ability { pub id: u64, pub at: Vec2, pub ready: bool }

/// The match as the controller sees it. Everything is a question; the lists cost something, and
/// they're asked for on the frames that need them.
pub trait Field {
    fn state(&self, pointer: Vec2) -> MatchView;
    fn towers(&self) -> Vec<Tower>;
    fn shop(&self) -> Vec<Item>;
    /// The shop's tile at this point of the screen, as a place in `shop`.
    fn tile_at(&self, at: Vec2) -> Option<usize>;
    /// All of its tiles, in the order of `shop`. None while it isn't there.
    fn tiles(&self) -> Vec<Tile>;
    /// The tile the shop marks.
    fn marked(&self) -> usize;
    /// The selected tower's panel: its three paths and its targeting.
    fn panel_slots(&self) -> [Slot; 4] { Default::default() }
    /// Empty while the bar isn't shown.
    fn abilities(&self) -> Vec<Ability>;
    /// The point of the screen this many map units from a tower's middle.
    fn around(&self, tower: u64, off: Vec2) -> Option<Vec2>;
    /// Whether the tower in hand could stand at this point of the screen.
    fn fits(&self, at: Vec2) -> bool;
    /// The keys the left stick holds in this match (a mod's `stick_keys`: up, left, down, right).
    fn stick_keys(&self) -> Option<[KeyCode; 4]> { None }
}

/// Radians the right stick may be off a tower's direction and still mean it, and how much being off
/// counts against being near. (Tried on made-up bases of 8 to 40 towers with a thumb that's 8 to
/// 22 degrees off: the tower that's meant is hit most often around here.)
const HOP_CONE: f32 = 1.05;
const HOP_AIM: f32 = 5.0;
/// Seconds between jumps while the stick is held, slow enough to stop at the right one. Turned
/// this far (radians) it's a new push.
const HOP_PACE: f64 = 0.2;
const HOP_TURN: f32 = 0.7;
const HOP_PUSH: f32 = 0.6;
const HOP_REST: f32 = 0.35;
/// Seconds between towers while a bumper is held: once round the shop in about three seconds, and
/// slow enough to stop within a tower or two of the right one.
const STEP_PACE: f64 = 0.13;
/// The hand is by the selected tower within this many map units of it.
const BY_TOWER: f32 = 12.0;
/// The left stick this far out leaves the abilities.
const LEAVE_PUSH: f32 = 0.35;
/// Seconds from tile to tile while the D-pad is held: the shop's length in under two seconds.
const TILE_PACE: f64 = 0.11;
/// Seconds from ability to ability while the D-pad is held.
const BAR_PACE: f64 = 0.16;
/// An ability that's gone from the bar takes the next presses of A with it for so long: they were meant for it.
pub(super) const GONE: f64 = 0.4;
/// Y held this long sells.
pub const SELL_HOLD: f64 = 0.5;
/// A place that fits this near (map units) will do, looked for in rings this far apart.
const NEAR: f32 = 4.0;
const NEAR_RING: f32 = 0.5;
/// The hotkeys go up to here (keybinds.rs).
const ABILITIES: usize = 12;

/// A click that's still to come, one step a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act { To(Vec2), Down, Up }

/// The hand is on the ability bar: on which one, its place there, and where it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Visit { id: u64, on: usize, used: bool, pub(super) back: Vec2 }

/// The hand is on the shop's tiles: on which one, where it was put, and where it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Browse { on: usize, at: Vec2, back: Vec2 }

/// What the D-pad moves while it's held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Moves { #[default] Nothing, Shop, InHand }

/// Y is held on this tower: since when, and where the hand came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sale { tower: u64, since: f64, back: Vec2 }

#[derive(Default)]
pub struct Play {
    /// The last tower taken in hand, by any device.
    last_tower: Option<String>,
    /// LB's and RB's repeat.
    step: [Repeat; 2],
    /// The right stick has been back at its centre since the match began.
    right_free: bool,
    hop_repeat: Repeat,
    /// It had a tower in hand when it last hopped, and which one it's beside.
    carries: bool,
    pub(super) beside: Option<Beside>,
    /// Which way the last jump went.
    hop_way: Vec2,
    /// On the way to selecting this tower: since when, and whether what's over it was closed.
    pub(super) hop: Option<(u64, f64, bool)>,
    pub(super) visit: Option<Visit>,
    /// The hand is on the selected tower's panel, and when an upgrade was last bought there.
    pub(super) pick: Option<Pick>,
    pub(super) bought: f64,
    /// A does nothing until then: what it was meant for has just gone.
    pub(super) quiet: Option<f64>,
    browse: Option<Browse>,
    /// The D-pad's job, and whether it's still held from the one before: that push is spent.
    moves: Moves,
    spent: bool,
    pub(super) sale: Option<Sale>,
    acts: std::collections::VecDeque<Act>,
    /// Where on the map the hand was last, and whether something was being aimed.
    map_at: Option<Vec2>,
    aimed: bool,
    /// A tower was taken in this frame, which `MatchView` doesn't know yet: no click on the map.
    pub(super) took: bool,
}

impl Play {
    pub fn busy(&self) -> bool { !self.acts.is_empty() }
    /// A click where the hand is, over the next frames.
    pub fn click_here(&mut self, out: &mut impl Out) {
        self.acts.push_back(Act::Up);
        out.button(true);
    }

    /// Nothing goes on by itself: a hold or a click half done.
    pub fn stop(&mut self, out: &mut impl Out) {
        // (The button is down when its Up is what's left.)
        if self.acts.front() == Some(&Act::Up) { out.drop_button(); }
        *self = Self { last_tower: self.last_tower.take(), ..Self::default() };
    }
}

/// The best tower in a direction: near before far, ahead before to the side. `way` has y down.
pub fn towards(towers: &[Tower], from: Vec2, way: Vec2) -> Option<&Tower> {
    let way = way.normalize_or_zero();
    let cost = |t: &Tower| {
        let d = t.at - from;
        let off = d.perp_dot(way).abs().atan2(d.dot(way));
        (d.length() > 1.0 && off <= HOP_CONE).then_some(d.length() * (1.0 + HOP_AIM * off * off))
    };
    towers.iter().filter_map(|t| Some((t, cost(t)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(t, _)| t)
}

/// The nearest point where it fits, `at` itself first, then outward ring by ring.
fn near_fit(field: &dyn Field, at: Vec2, unit: f32) -> Option<Vec2> {
    if field.fits(at) { return Some(at); }
    (1..=(NEAR / NEAR_RING) as usize).find_map(|ring| {
        let n = 8 + ring * 2;
        (0..n).map(|k| at + Vec2::from_angle(k as f32 / n as f32 * std::f32::consts::TAU) * (ring as f32 * NEAR_RING * unit)).find(|p| field.fits(*p))
    })
}

impl Core {
    /// One frame of a match.
    pub fn play(&mut self, field: &dyn Field, now: Now, settings: &Settings, out: &mut impl Out) {
        let game = field.state(now.pointer);
        if !game.modal { self.screen = Some((super::core::Place::Match, now.time)); }
        self.shift(false, out);
        self.steer(field.stick_keys().filter(|_| !game.modal), out);
        if self.unplugged(!game.coop && !game.modal, out) { return; }
        self.no_hold = settings.no_hold;
        // A popup or a text field: as in a menu.
        if game.modal {
            (self.match_play.visit, self.match_play.sale, self.match_play.hop, self.match_play.browse, self.match_play.pick) = (None, None, None, None, None);
            self.step(super::core::Place::Popup, &game, now, settings, out);
            return;
        }
        // (The game hears the button come up this frame or later: until the next one it's still that click.)
        let pressing = self.clicking();
        // (A held on the HUD and taken onto the map with a tower in hand would put it down where it
        // happens to be. Only `buttons` places.)
        if pressing && game.placing.is_some() && !game.over_hud { self.unpress(out); }
        self.lift(now, out);
        // (A click that's under way, or the Sell button, keeps the hand: the stick waits.)
        let busy = !self.match_play.acts.is_empty() || self.match_play.sale.is_some();
        self.acts(out);
        if self.came_up { return; }
        self.hands = settings.buttons.read(&self.pads);
        for action in std::mem::take(&mut self.hands.others) { out.ask(&action); }
        if let Some(id) = &game.placing && self.match_play.last_tower.as_ref() != Some(id) { self.match_play.last_tower = Some(id.clone()); }
        // (Something else has the D-pad now, or a mouse has moved the hand off its tile.)
        if game.in_hand() || game.selected.is_some() || game.in_menu || self.match_play.browse.is_some_and(|b| b.at.distance(self.here) > 2.0) { self.match_play.browse = None; }
        // (Slower over a tower, so it's easier to stop on one. Not while looking for a place.)
        let drag = if game.on_tower && !game.in_hand() && !game.over_hud { STICKY } else if game.over_hud { self.friction(now) } else { 1.0 };
        // (Off the abilities or the shop the stick goes on where the hand was, not from the bottom of the screen.
        // It takes a real push: a thumb that only rests there mustn't send A to the map.)
        if !busy && self.sticks(settings).0.length() > LEAVE_PUSH { self.leave(out); }
        let menu = self.at_menu(&game);
        if menu {
            if !busy && !pressing { self.menu(super::core::Place::Popup, now, settings, out); }
        } else if !busy && self.match_play.visit.is_none() && self.match_play.browse.is_none() && self.match_play.pick.is_none() && self.point(now, settings, self.hands.l2, drag, out) { self.match_play.hop = None; }
        // What's picked on the HUD to be aimed (an ability, a Power, a target point) is aimed on the
        // map: the hand goes back there, once the click that picked it is over. (Not the mouse's.)
        if !game.over_hud && !busy && !menu && self.match_play.visit.is_none() { self.match_play.map_at = Some(self.here); }
        if !busy && !pressing {
            if game.aiming && !self.match_play.aimed && game.over_hud && !self.mouse_last && self.match_play.visit.is_none() {
                let at = self.map_spot(field, &game);
                self.go(at, out);
            }
            self.match_play.aimed = game.aiming;
        }

        self.match_play.took = false;
        self.match_play.quiet = self.match_play.quiet.filter(|until| now.time < *until);
        self.sell(&game, now, out);
        self.abilities(field, &game, now, out);
        self.shop(field, &game, now, out);
        self.browse(field, &game, now, out);
        self.buttons(field, &game, now, out);
        self.hop(field, &game, now, settings, out);
        self.pads.end_frame();
    }

    /// Powers, Geraldo's shop or the bloon menu is open: there the hand goes from button to button as in any
    /// menu. The stick brings it there and moves it freely over the map, the D-pad starts from anywhere.
    fn at_menu(&mut self, game: &MatchView) -> bool {
        let there = game.in_menu && !game.in_hand() && !self.match_play.took && self.match_play.visit.is_none() && self.match_play.sale.is_none();
        if !there { self.forget_menu(); }
        there && (game.over_hud || self.heading() || DIRECTIONS.iter().any(|(b, _)| self.pads.held.has(*b) || self.pads.pressed.has(*b)))
    }

    /// Where the hand goes from the HUD: where it was on the map, or its middle.
    pub(super) fn map_spot(&self, field: &dyn Field, game: &MatchView) -> Vec2 {
        self.match_play.map_at.filter(|at| !field.state(*at).over_hud).unwrap_or(game.centre)
    }

    /// Clicks that take more than one frame.
    pub(super) fn acts(&mut self, out: &mut impl Out) {
        // (Lock & Drop's trip to its tick and back is over before the drawn hand would leave.)
        if self.match_play.busy() { self.hold_trail(); }
        while let Some(act) = self.match_play.acts.pop_front() {
            match act {
                Act::To(at) => self.go(at, out),
                Act::Down => { out.button(true); return; }
                Act::Up => { out.button(false); self.came_up = true; return; }
            }
        }
    }

    fn click(&mut self, clicks: impl IntoIterator<Item = Act>, out: &mut impl Out) {
        self.match_play.acts.extend(clicks);
        self.acts(out);
    }

    /// The hand goes back from the ability bar, the shop or the tower's panel.
    pub(super) fn leave(&mut self, out: &mut impl Out) {
        let shop = self.match_play.browse.take().map(|b| b.back).or(self.match_play.pick.take().map(|p| p.back));
        if let Some(back) = self.match_play.visit.take().map(|v| v.back).or(shop) { self.go(back, out); }
    }

    /// Whether the D-pad does this now. What's held as its job changes is over: a tower picked with
    /// D-pad down still held doesn't start to slide down the map.
    fn moves(&mut self, what: Moves) -> bool {
        let play = &mut self.match_play;
        if play.moves != what {
            play.moves = what;
            play.spent = DIRECTIONS.iter().any(|(b, _)| self.pads.held.has(*b) && !self.pads.pressed.has(*b));
            if what != Moves::Nothing { self.repeat = Default::default(); }
        }
        play.spent &= DIRECTIONS.iter().any(|(b, _)| self.pads.held.has(*b));
        what != Moves::Nothing && !play.spent
    }

    /// Whether this direction of the D-pad is pushed, also for less than a frame. (Not one that has
    /// been given another job.)
    fn way(&self, button: Button) -> bool { (self.pads.held.has(button) || self.pads.pressed.has(button)) && (self.hands.held.has(button) || self.hands.pressed.has(button)) }

    /// With no tower selected and none in hand the D-pad goes through the shop's tiles: first to the
    /// one that's marked, then up, down, left and right from there, and the shop scrolls along. A
    /// takes the tower to the map. All tiles count, also the grey ones, so down is always a row.
    fn browse(&mut self, field: &dyn Field, game: &MatchView, now: Now, out: &mut impl Out) {
        // (A click or a jump that's under way selects something in a moment.)
        let can = !game.in_hand() && !self.match_play.took && game.selected.is_none() && !game.in_menu && self.match_play.visit.is_none() && self.match_play.hop.is_none();
        if !self.moves(if game.in_hand() || self.match_play.took { Moves::InHand } else if can { Moves::Shop } else { Moves::Nothing }) || !can || !self.free() {
            if !can { self.match_play.browse = None; }
            return self.on_tile(field, out);
        }
        for (i, (button, way)) in DIRECTIONS.into_iter().enumerate() {
            if !self.repeat[i].every(TILE_PACE, self.way(button), now.time) { continue; }
            let tiles = field.tiles();
            let next = match self.match_play.browse.map(|b| b.on).or_else(|| field.tile_at(self.here)) {
                Some(on) => tiles.get(on).and_then(|t| targets::ahead(tiles.iter().enumerate().filter(|(_, t)| t.rect.w > 0.0).map(|(i, t)| (t.rect, i)), t.rect, way)).or(Some(on)),
                None => Some(field.marked()),
            };
            let Some(on) = next.filter(|on| tiles.get(*on).is_some_and(|t| t.rect.w > 0.0)) else { continue };
            let back = self.match_play.browse.map_or_else(|| self.map_spot(field, game), |b| b.back);
            self.match_play.browse = Some(Browse { on, at: self.here, back });
        }
        self.on_tile(field, out);
    }

    /// The hand stays on its tile, wherever the shop scrolls it. At its lower edge, so the
    /// picture and the price can be seen.
    fn on_tile(&mut self, field: &dyn Field, out: &mut impl Out) {
        let Some(b) = self.match_play.browse else { return };
        let Some(tile) = field.tiles().get(b.on).copied() else { self.match_play.browse = None; return };
        out.mark(b.on);
        // (Out of sight for a frame, until the shop has scrolled.)
        if !tile.shows { return; }
        let at = tile.rect.center() + Vec2::new(0.0, tile.rect.h * 0.42);
        if at.distance(self.here) > 0.5 { self.go(at, out); }
        self.match_play.browse = Some(Browse { at, ..b });
    }

    /// Y, held: the hand goes to the panel's own Sell button, and after a moment the tower is sold.
    /// Let go before that, or another tower selected: nothing is.
    fn sell(&mut self, game: &MatchView, now: Now, out: &mut impl Out) {
        if let Some(tower) = game.selected && self.hands.pressed.has(Button::North) && self.match_play.acts.is_empty() {
            self.leave(out);
            self.match_play.hop = None;
            self.match_play.sale = Some(Sale { tower, since: now.time, back: self.here });
            if let Some(at) = game.sell { self.go(at, out); }
        }
        let Some(sale) = self.match_play.sale else { return };
        let mine = game.selected == Some(sale.tower);
        // (Still held: a tap just before a frame that took long isn't a hold.)
        let held = self.hands.held.has(Button::North);
        let done = mine && (self.no_hold || held && now.time - sale.since >= SELL_HOLD);
        if mine && !done && held { return; }
        self.match_play.sale = None;
        if done { out.ask("sell"); }
        self.go(sale.back, out);
    }

    /// RT: the hand goes to the next ability that's ready. A uses it and goes on to the next; with
    /// none left, or one to aim, the hand goes back where it was. On the bar the D-pad's left and right
    /// go along it, as along a menu's buttons, and round its ends.
    fn abilities(&mut self, field: &dyn Field, game: &MatchView, now: Now, out: &mut impl Out) {
        let pressed = self.hands.pressed;
        let next = |after: Option<usize>, again: bool, back: bool| {
            let all = field.abilities();
            let n = all.len().min(ABILITIES);
            let step = |i: usize| match after { None => i, Some(a) if back => a + 2 * n - 1 - i, Some(a) => a + 1 + i };
            (0..n).map(|i| step(i) % n).find(|&i| all[i].ready && (again || Some(i) != after)).map(|i| (i, all[i]))
        };
        // The bar changes with the towers: the hand goes with its ability. If that's gone, to the one in its place.
        if let Some(v) = self.match_play.visit {
            let all = field.abilities();
            match all.iter().position(|a| a.id == v.id) {
                Some(on) if on != v.on => { self.match_play.visit = Some(Visit { on, ..v }); self.go(all[on].at, out); }
                Some(_) => {}
                None => {
                    if !v.used { self.match_play.quiet = Some(now.time + GONE); }
                    match next(v.on.checked_sub(1), true, false) {
                        Some((on, a)) => { self.match_play.visit = Some(Visit { id: a.id, on, used: false, back: v.back }); self.go(a.at, out); }
                        None => { self.leave(out); return; }
                    }
                }
            }
        }
        if let Some(v) = self.match_play.visit {
            if game.aiming && v.used { self.leave(out); return; }
            if v.used {
                match next(Some(v.on), false, false) {
                    Some((on, a)) => { self.match_play.visit = Some(Visit { id: a.id, on, used: false, ..v }); self.go(a.at, out); }
                    None => { self.leave(out); return; }
                }
            }
        }
        if pressed.has(Button::R2) && self.match_play.acts.is_empty() && self.match_play.sale.is_none() {
            let was = self.match_play.visit;
            let from = self.match_play.browse.take().map(|b| b.back).or(self.match_play.pick.map(|p| p.back));
            if let Some((on, a)) = next(was.map(|v| v.on), true, false) {
                self.match_play.hop = None;
                self.match_play.visit = Some(Visit { id: a.id, on, used: false, back: was.map(|v| v.back).or(from).unwrap_or(self.here) });
                self.match_play.pick = None;
                self.go(a.at, out);
            }
        }
        for (i, button, back) in [(1, Button::Right, false), (3, Button::Left, true)] {
            let Some(v) = self.match_play.visit else { break };
            if self.repeat[i].every(BAR_PACE, self.hands.held.has(button), now.time) && let Some((on, a)) = next(Some(v.on), true, back) {
                self.match_play.visit = Some(Visit { id: a.id, on, ..v });
                self.go(a.at, out);
            }
        }
        if let Some(v) = self.match_play.visit.as_mut() && pressed.has(Button::South) && self.match_play.quiet.is_none() {
            v.used = true;
            out.ask(&format!("ability{}", v.on + 1));
        }
    }

    /// RB and LB: the next and the previous tower that can be bought, straight in hand. With none
    /// in hand either gives the last one again.
    fn shop(&mut self, field: &dyn Field, game: &MatchView, now: Now, out: &mut impl Out) {
        let mut by = 0;
        for (i, (button, way)) in [(Button::L1, -1), (Button::R1, 1)].into_iter().enumerate() {
            if self.match_play.step[i].every(STEP_PACE, self.hands.held.has(button) || self.hands.pressed.has(button), now.time) { by = way; }
        }
        if by == 0 || !self.match_play.acts.is_empty() || self.match_play.sale.is_some() { return; }
        let shop = field.shop();
        let n = shop.len() as isize;
        let place = |id: Option<&String>| id.and_then(|id| shop.iter().position(|i| i.id == *id));
        // Where to start looking, itself included.
        let on = place(game.placing.as_ref()).or(self.match_play.browse.map(|b| b.on));
        let start = match (on, place(self.match_play.last_tower.as_ref())) {
            (Some(i), _) => i as isize + by,
            (None, Some(last)) => last as isize,
            (None, None) => shop.iter().position(|i| !i.hero && i.can_buy).unwrap_or(0) as isize,
        };
        let Some(i) = (0..n).map(|k| (start + k * by).rem_euclid(n) as usize).find(|&i| shop[i].can_buy) else {
            if game.placing.is_none() && [Button::L1, Button::R1].iter().any(|b| self.hands.pressed.has(*b)) { out.refuse(Refused::Cash); }
            return;
        };
        if game.placing.as_ref() == Some(&shop[i].id) { return; }
        self.leave(out);
        self.take(&shop[i], out);
        if field.state(self.here).over_hud { let at = self.map_spot(field, game); self.go(at, out); }
    }

    fn take(&mut self, item: &Item, out: &mut impl Out) {
        out.take(&item.id);
        self.match_play.hop = None;
        self.match_play.took = true;
        self.match_play.last_tower = Some(item.id.clone());
    }

    /// Nothing is under way: no click, not even one that began in this frame, and no sale.
    pub(super) fn free(&self) -> bool { self.match_play.acts.is_empty() && self.match_play.sale.is_none() && !self.clicking() }

    fn buttons(&mut self, field: &dyn Field, game: &MatchView, now: Now, out: &mut impl Out) {
        let pressed = self.hands.pressed;
        if pressed.has(Button::Start) { out.pause(); }
        if pressed.has(Button::West) { out.ask("play"); }
        if pressed.has(Button::East) && self.free() {
            if self.match_play.visit.is_some() || self.match_play.browse.is_some() { self.leave(out); } else if game.can_cancel {
                // (From its panel the hand goes back to the map, and the tower is let go of, in one press.)
                self.leave(out);
                self.tap(KeyCode::Escape, out);
            }
        }
        if pressed.has(Button::Select) && self.free() && let Some(at) = game.powers {
            (self.match_play.visit, self.match_play.browse, self.match_play.pick) = (None, None, None);
            self.click([Act::To(at), Act::Down, Act::Up], out);
        }
        let panel = self.panel(field, game, now, out);
        if pressed.has(Button::South) && !panel && self.match_play.quiet.is_none() && self.free() && self.match_play.visit.is_none() && !self.match_play.took && !(self.at_menu(game) && self.reach_goal(now, out)) {
            let at = self.here;
            let over_hud = field.state(at).over_hud;
            if let Some(b) = self.match_play.browse {
                let Some(item) = field.shop().into_iter().nth(b.on) else { return };
                if item.can_buy { self.leave(out); self.take(&item, out); } else if item.dear { out.refuse(Refused::Cash); }
            } else if over_hud && let Some(item) = field.tile_at(at).and_then(|i| field.shop().into_iter().nth(i)).filter(|i| i.can_buy) {
                // (A mouse drags a tile onto the map.)
                self.take(&item, out);
                let at = self.map_spot(field, game);
                self.go(at, out);
            } else if game.placing.is_some() && !over_hud {
                // Where it doesn't fit, a click would only leave the tower lying there: none, then, but
                // the game says so as it does to a mouse.
                if let Some(to) = near_fit(field, at, game.unit) {
                    self.go(to, out);
                    // Lock & Drop: a click puts it down, one on the tick keeps it. Both at once here.
                    let tick = game.confirm.into_iter().flat_map(|tick| [Act::To(tick), Act::Down, Act::Up, Act::To(to)]);
                    self.click([Act::Down, Act::Up].into_iter().chain(tick), out);
                } else {
                    out.refuse(Refused::Place);
                }
            } else {
                self.press(now.time, out);
            }
        }
        if game.in_hand() {
            if self.free() && self.match_play.visit.is_none() && !self.match_play.spent { self.nudge(game, now, out); }
        }
    }

    /// With something in hand the D-pad moves it by one unit of the map, held on and on.
    fn nudge(&mut self, game: &MatchView, now: Now, out: &mut impl Out) {
        for (i, (button, way)) in DIRECTIONS.into_iter().enumerate() {
            if self.repeat[i].tick(self.way(button), now.time) {
                let to = (self.here + way * game.unit.max(1.0)).clamp(Vec2::ZERO, (now.size - Vec2::ONE).max(Vec2::ZERO));
                self.slide(to, out);
            }
        }
    }

    /// Whether the right stick is pushed for a jump now: as it goes out, turned another way, or held.
    fn jumps(&mut self, stick: Vec2, now: f64) -> bool {
        let play = &mut self.match_play;
        let held = stick.length() >= HOP_PUSH;
        let turned = held && play.hop.is_none() && play.hop_way.length_squared() > 0.0 && stick.angle_between(play.hop_way).abs() > HOP_TURN;
        if turned { play.hop_repeat = Repeat::default(); }
        if !held { play.hop_way = Vec2::ZERO; }
        play.hop_repeat.every(HOP_PACE, held, now)
    }

    /// The right stick jumps from tower to tower; over a list it scrolls.
    fn hop(&mut self, field: &dyn Field, game: &MatchView, now: Now, settings: &Settings, out: &mut impl Out) {
        let stick = self.sticks(settings).1;
        // (Pushed before the tower was in hand, or still as it's placed: that push was for something else.)
        if std::mem::replace(&mut self.match_play.carries, game.placing.is_some()) != game.placing.is_some() { (self.match_play.right_free, self.match_play.beside) = (false, None); }
        if stick.length() < HOP_REST { self.match_play.right_free = true; }
        if game.placing.is_some() {
            if !self.match_play.took && self.match_play.right_free && self.free() && self.jumps(stick, now.time) {
                self.match_play.hop_way = stick;
                self.hop_beside(field, game, Vec2::new(stick.x, -stick.y), out);
            }
            return;
        }
        // (While something is aimed only the hand goes, and A aims.)
        if !self.match_play.took && self.match_play.right_free && self.match_play.sale.is_none() {
            // (The shop goes where the stick scrolls it, and the hand stays there.)
            if game.over_list && stick.length() >= HOP_REST { self.match_play.browse = None; }
            if game.over_list && !game.aiming && self.match_play.hop.is_none() && self.match_play.visit.is_none() {
                self.scroll(now, settings, out);
            } else if self.jumps(stick, now.time) {
                self.match_play.hop_way = stick;
                let towers = field.towers();
                let here = self.match_play.visit.map(|v| v.back).or(self.match_play.browse.map(|b| b.back)).or(self.match_play.pick.map(|p| p.back)).unwrap_or(self.here);
                // (From the selected tower while the hand is still by it or at its panel, else from the hand.)
                let from = towers.iter().find(|t| Some(t.id) == game.selected).map(|t| t.at)
                    .filter(|at| !game.aiming && (game.over_hud || here.distance(*at) < BY_TOWER * game.unit)).unwrap_or(here);
                if let Some(t) = towards(&towers, from, Vec2::new(stick.x, -stick.y)) {
                    (self.match_play.visit, self.match_play.browse, self.match_play.pick) = (None, None, None);
                    if game.aiming { self.go(t.at, out); } else { self.match_play.hop = Some((t.id, now.time, false)); }
                }
            }
        }
        let Some((id, since, closed)) = self.match_play.hop else { return };
        if !self.match_play.acts.is_empty() || self.clicking() { return; }
        let tower = field.towers().into_iter().find(|t| t.id == id);
        match tower {
            // (Selected already: a click would let go of it.)
            Some(t) if game.selected == Some(id) => { self.go(t.at, out); self.match_play.hop = None; }
            Some(t) if !t.covered => {
                self.go(t.at, out);
                self.match_play.click_here(out);
                self.match_play.hop = None;
            }
            // The panel of the tower that's selected lies over it: that closes first, and the click
            // waits until the way is clear. A click now could land on Sell.
            Some(_) if now.time - since < 0.4 => {
                if !closed && game.selected.is_some() { self.tap(KeyCode::Escape, out); self.match_play.hop = Some((id, since, true)); }
                else if !closed { self.match_play.hop = None; }
            }
            _ => self.match_play.hop = None,
        }
    }
}
