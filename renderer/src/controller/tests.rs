//! Made-up pads, stepped frame by frame; what comes out is a list of events. A made-up match
//! (`Board`) answers `Field` and does with the events what the game does. The match's own
//! controls are tested in tests_play.rs.
use super::core::{Core, MatchView, Now, Out, Place, Refused};
use super::panel::{Can, Slot};
use super::play::{Ability, Field, Item, Tile, Tower};
use super::pad::{Axis, Button, Event, Pads};
use super::settings::Settings;
use super::shape;
use super::targets::{self, Target};
use macroquad::math::{Rect, Vec2, vec2};
use macroquad::prelude::KeyCode;
use serde_json::json;

#[derive(Clone, Debug, PartialEq)]
pub enum Did { Down, Up, Dropped, KeyDown(KeyCode), KeyUp(KeyCode), Pause, Ask(String), Take(String), Refuse(Refused) }

/// A window, a clock and a pointer that goes where it's told.
pub struct Desk { pub core: Core, pub settings: Settings, place: Place, pub board: Board, pub time: f64, pub dt: f32, pub pointer: Vec2, pub wheel: f32, pub did: Vec<Did>, pub moves: usize, pub size: Vec2, pub marked: Option<usize> }

struct List<'a> { pointer: &'a mut Vec2, wheel: &'a mut f32, did: &'a mut Vec<Did>, moves: &'a mut usize, mark: &'a mut Option<usize> }
impl Out for List<'_> {
    fn pointer(&mut self, at: Vec2) { *self.pointer = at; *self.moves += 1; }
    fn button(&mut self, down: bool) { self.did.push(if down { Did::Down } else { Did::Up }); }
    fn drop_button(&mut self) { self.did.push(Did::Dropped); }
    fn wheel(&mut self, notches: f32) { *self.wheel += notches; }
    fn key(&mut self, key: KeyCode, down: bool) { self.did.push(if down { Did::KeyDown(key) } else { Did::KeyUp(key) }); }
    fn pause(&mut self) { self.did.push(Did::Pause); }
    fn ask(&mut self, action: &str) { self.did.push(Did::Ask(action.into())); }
    fn refuse(&mut self, why: Refused) { self.did.push(Did::Refuse(why)); }
    fn take(&mut self, tower: &str) { self.did.push(Did::Take(tower.into())); }
    fn mark(&mut self, tile: usize) { *self.mark = Some(tile); }
}

pub const SIZE: Vec2 = vec2(1920.0, 1080.0);

/// A match of circles: what the game would answer, and what it would do with a click.
#[derive(Default)]
pub struct Board {
    pub view: MatchView,
    pub towers: Vec<(u64, Vec2)>,
    pub cash: f64,
    /// Nothing fits here.
    pub blocked: Vec<Rect>,
    /// The panel that lies over the map while a tower is selected.
    pub panel: Option<Rect>,
    pub lock_drop: bool,
    /// A mod's keys for the left stick.
    pub stick: Option<[KeyCode; 4]>,
    locked: Option<Vec2>,
    pressed: bool,
    /// Times the tower in hand was let go where it doesn't fit: it stays lying there.
    pub left_lying: usize,
    /// The ability bar: ready or not, and whether it wants a target.
    pub bar: Vec<(bool, bool)>,
    /// Which ones they are, if not 0, 1, 2 and so on.
    pub bar_ids: Vec<u64>,
    /// The shop has this many tiles in a row (0: one), shows this much of itself (0: all), is scrolled by this
    /// much and marks this tile.
    pub columns: usize,
    pub view_h: f32,
    pub scrolled: f32,
    pub marked: usize,
    /// The selected tower's panel: the cash an upgrade costs, tiers bought on each path (5 at most), and paths that are shut.
    pub price: f64,
    pub tiers: [usize; 3],
    pub shut: [bool; 3],
    /// It has no targeting.
    pub no_aim: bool,
    /// Clicks that landed on the HUD.
    pub hud_clicks: Vec<Vec2>,
}

/// The shop's side of the window, and Lock & Drop's tick.
pub const SHOP: f32 = 1600.0;
pub const TICK: Vec2 = vec2(1700.0, 900.0);
/// The tower panel's Sell button, the Powers button, the first tile and the first ability.
pub const SELL: Vec2 = vec2(1550.0, 1000.0);
pub const POWERS: Vec2 = vec2(1880.0, 1040.0);
pub const TILE: Vec2 = vec2(1650.0, 100.0);
pub const BAR: Vec2 = vec2(300.0, 1040.0);
/// The tower panel's first upgrade, and its targeting.
pub const UPGRADE: Vec2 = vec2(1400.0, 500.0);
pub const AIM: Vec2 = vec2(1480.0, 420.0);
const RADIUS: f32 = 30.0;

impl Board {
    fn over_hud(&self, at: Vec2) -> bool { at.x >= SHOP || self.view.selected.is_some() && self.panel.is_some_and(|r| r.contains(at)) }
    fn tower_at(&self, at: Vec2) -> Option<u64> { self.towers.iter().find(|t| t.1.distance(at) <= RADIUS).map(|t| t.0) }

    fn tile(&self, i: usize) -> Rect {
        let at = TILE + vec2(80.0 * (i % self.columns.max(1)) as f32, 80.0 * (i / self.columns.max(1)) as f32 - self.scrolled);
        Rect::new(at.x - 35.0, at.y - 35.0, 70.0, 70.0)
    }
    /// The top and the bottom of what shows of the shop.
    fn window(&self) -> (f32, f32) { (TILE.y - 40.0, TILE.y - 40.0 + if self.view_h > 0.0 { self.view_h } else { 10_000.0 }) }
    fn mark(&mut self, i: usize) {
        let (r, (top, bottom)) = (self.tile(i), self.window());
        self.marked = i;
        if r.y < top { self.scrolled -= top - r.y; } else if r.bottom() > bottom { self.scrolled += r.bottom() - bottom; }
    }

    /// As the game does it: a tower is put down (or selected) as the button comes up.
    fn take_in(&mut self, did: &[Did], pointer: Vec2) {
        for what in did {
            match what {
                Did::Down => self.pressed = true,
                Did::Dropped => self.pressed = false,
                Did::Up if self.pressed => {
                    self.pressed = false;
                    // (A popup's click.)
                    if self.view.modal { continue; }
                    if self.view.placing.is_some() {
                        let at = if !self.lock_drop { Some(pointer) } else if pointer.distance(TICK) < 40.0 { self.locked } else { self.locked = Some(pointer); None };
                        // (Let go off the map: the tower goes back to the shop.)
                        if at.is_some_and(|at| self.over_hud(at)) { self.view.placing = None; continue; }
                        self.left_lying += at.is_some_and(|at| !self.fits(at)) as usize;
                        if let Some(at) = at.filter(|at| self.fits(*at)) {
                            let id = 100 + self.towers.len() as u64;
                            self.towers.push((id, at));
                            (self.view.placing, self.view.selected, self.locked) = (None, Some(id), None);
                        }
                    } else if self.view.aiming {
                        self.view.aiming = false;
                    } else if self.over_hud(pointer) {
                        self.hud_clicks.push(pointer);
                    } else {
                        self.view.selected = self.tower_at(pointer).filter(|t| Some(*t) != self.view.selected);
                    }
                }
                Did::KeyDown(KeyCode::Escape) => if self.view.in_hand() { (self.view.placing, self.view.aiming) = (None, false) } else { self.view.selected = None },
                Did::Take(id) => (self.view.placing, self.view.selected) = (Some(id.clone()), None),
                Did::Ask(a) if a.starts_with("ability") => {
                    let (ready, aimed) = &mut self.bar[a["ability".len()..].parse::<usize>().unwrap() - 1];
                    if std::mem::take(ready) && *aimed { self.view.aiming = true; }
                }
                Did::Ask(a) if a.starts_with("upgrade") => { self.tiers[a.as_bytes()[7] as usize - b'1' as usize] += 1; self.cash -= self.price; }
                Did::Ask(a) if a == "sell" => { let s = self.view.selected.take(); self.towers.retain(|t| Some(t.0) != s); }
                _ => {}
            }
        }
    }
}

impl Field for Board {
    fn stick_keys(&self) -> Option<[KeyCode; 4]> { self.stick }
    fn state(&self, pointer: Vec2) -> MatchView {
        MatchView {
            can_cancel: self.view.can_cancel || self.view.in_hand() || self.view.selected.is_some(),
            on_tower: self.tower_at(pointer).is_some(),
            over_hud: self.over_hud(pointer),
            centre: vec2(SHOP / 2.0, SIZE.y / 2.0),
            unit: 4.0,
            over_list: pointer.x >= SHOP,
            sell: self.view.selected.map(|_| SELL),
            powers: Some(POWERS),
            confirm: (self.lock_drop && self.view.placing.is_some()).then_some(TICK),
            ..self.view.clone()
        }
    }
    fn towers(&self) -> Vec<Tower> { self.towers.iter().map(|&(id, at)| Tower { id, at, covered: self.over_hud(at) }).collect() }
    /// Hero, then ten more, each 100 dearer.
    fn shop(&self) -> Vec<Item> {
        let item = |id: String, cost, hero| Item { id, hero, can_buy: cost <= self.cash, dear: cost > self.cash };
        [item("Hero".into(), 600.0, true)].into_iter().chain((0..10).map(|i| item(format!("Tower{i}"), 200.0 + 100.0 * i as f64, false))).collect()
    }
    fn tile_at(&self, at: Vec2) -> Option<usize> { let (top, bottom) = self.window(); (0..11).find(|i| at.y > top && at.y < bottom && self.tile(*i).contains(at)) }
    fn tiles(&self) -> Vec<Tile> { let (top, bottom) = self.window(); (0..11).map(|i| self.tile(i)).map(|rect| Tile { rect, shows: rect.y >= top && rect.bottom() <= bottom }).collect() }
    fn marked(&self) -> usize { self.marked }
    fn panel_slots(&self) -> [Slot; 4] {
        std::array::from_fn(|i| if i == 3 { Slot { there: !self.no_aim, at: Some(AIM), can: Can::Yes } } else {
            Slot { there: true, at: Some(UPGRADE + vec2(0.0, 100.0 * i as f32)), can: if self.shut[i] || self.tiers[i] >= 5 { Can::No } else if self.cash < self.price { Can::Dear } else { Can::Yes } }
        })
    }
    fn abilities(&self) -> Vec<Ability> { self.bar.iter().enumerate().map(|(i, b)| Ability { id: self.bar_ids.get(i).copied().unwrap_or(i as u64), at: BAR + vec2(60.0 * i as f32, 0.0), ready: b.0 }).collect() }
    fn around(&self, tower: u64, off: Vec2) -> Option<Vec2> { self.towers.iter().find(|t| t.0 == tower).map(|t| t.1 + off * 4.0) }
    fn fits(&self, at: Vec2) -> bool {
        Rect::new(0.0, 0.0, SIZE.x, SIZE.y).contains(at) && !self.over_hud(at) && !self.blocked.iter().any(|r| r.contains(at)) && self.towers.iter().all(|t| t.1.distance(at) > RADIUS * 2.0)
    }
}

impl Desk {
    pub fn new(place: Place) -> Self {
        let mut core = Core::default();
        core.pads.apply(Event::Connected { pad: 0 });
        Self { core, settings: Settings::default(), place, board: Board { cash: 1000.0, ..Default::default() }, time: 100.0, dt: 1.0 / 60.0, pointer: vec2(800.0, 540.0), wheel: 0.0, did: Vec::new(), moves: 0, size: SIZE, marked: None }
    }
    pub fn send(&mut self, event: Event) -> &mut Self { self.core.pads.swap(self.settings.swaps()); self.core.pads.apply(event); self }
    pub fn hold(&mut self, button: Button) -> &mut Self { self.send(Event::Button { pad: 0, button, down: true }) }
    pub fn free(&mut self, button: Button) -> &mut Self { self.send(Event::Button { pad: 0, button, down: false }) }
    pub fn axis(&mut self, axis: Axis, value: f32) -> &mut Self { self.send(Event::Axis { pad: 0, axis, value }) }
    /// Pushes the right stick (y up) or lets it go.
    pub fn right(&mut self, x: f32, y: f32) -> &mut Self { self.axis(Axis::RightX, x).axis(Axis::RightY, y) }
    fn now(&mut self) -> Now {
        self.time += self.dt as f64;
        Now { dt: self.dt, time: self.time, size: self.size, pointer: self.pointer }
    }
    pub fn frame(&mut self) -> &mut Self {
        let (now, before) = (self.now(), self.did.len());
        let mut mark = None;
        let mut out = List { pointer: &mut self.pointer, wheel: &mut self.wheel, did: &mut self.did, moves: &mut self.moves, mark: &mut mark };
        if self.place == Place::Match { self.core.play(&self.board, now, &self.settings, &mut out) } else { self.core.step(self.place, &self.board.view, now, &self.settings, &mut out) }
        self.board.take_in(&self.did[before..], self.pointer);
        if let Some(i) = mark { self.board.mark(i); }
        self
    }
    /// A frame of a match that isn't the made-up one.
    pub fn play(&mut self, field: &dyn Field) -> Vec<Did> {
        let now = self.now();
        let mut mark = None;
        let mut out = List { pointer: &mut self.pointer, wheel: &mut self.wheel, did: &mut self.did, moves: &mut self.moves, mark: &mut mark };
        self.core.play(field, now, &self.settings, &mut out);
        self.marked = mark;
        self.did()
    }
    pub fn lose_focus(&mut self) {
        let mut mark = None;
        let mut out = List { pointer: &mut self.pointer, wheel: &mut self.wheel, did: &mut self.did, moves: &mut self.moves, mark: &mut mark };
        self.core.let_go(&mut out);
    }
    pub fn show(&mut self, place: Place) -> &mut Self { self.place = place; self }
    pub fn frames(&mut self, n: usize) -> &mut Self { for _ in 0..n { self.frame(); } self }
    /// What happened since the last call.
    pub fn did(&mut self) -> Vec<Did> { std::mem::take(&mut self.did) }
    pub fn tap(&mut self, button: Button) -> Vec<Did> { self.hold(button).frame().free(button).frame().frame(); self.did() }
}

#[test]
fn dead_zones_are_round_and_start_from_zero() {
    for angle in 0..64 {
        let way = Vec2::from_angle(angle as f32 * 0.1);
        assert_eq!(shape::dead_zone(way * 0.149, 0.15), Vec2::ZERO);
        let just = shape::dead_zone(way * 0.16, 0.15);
        assert!(just.length() > 0.0 && just.length() < 0.02, "no jump at the edge");
        assert!((shape::dead_zone(way * 0.6, 0.15).normalize() - way).length() < 1e-4, "the direction is kept");
        assert!((shape::dead_zone(way * 0.9, 0.15).length() - 1.0).abs() < 1e-4, "a worn stick reaches full speed");
        assert!(shape::dead_zone(way * 1.4, 0.15).length() <= 1.0001, "a square stick's corners aren't faster");
    }
    for bad in [vec2(f32::NAN, 0.0), vec2(f32::INFINITY, 1.0)] { assert_eq!(shape::dead_zone(bad, 0.15), Vec2::ZERO); }
    assert_eq!(shape::curve(Vec2::ZERO, 2.0), Vec2::ZERO);
    assert!((shape::curve(vec2(0.5, 0.0), 2.0).x - 0.25).abs() < 1e-6);
}

#[test]
fn a_held_button_repeats_by_the_clock() {
    let count = |fps: f64| { let mut r = shape::Repeat::default(); (0..(2.0 * fps) as usize).filter(|i| r.tick(true, *i as f64 / fps)).count() };
    // Once at once, then from 0.35 s every 0.09 s for the rest of two seconds.
    assert!((18..=20).contains(&count(240.0)), "{}", count(240.0));
    assert!((15..=20).contains(&count(30.0)), "{}", count(30.0));
    let mut r = shape::Repeat::default();
    assert!(r.tick(true, 0.0) && !r.tick(true, 0.1) && r.tick(true, 5.0) && !r.tick(true, 5.01), "a long frame is one repeat");
    assert!(!r.tick(false, 5.02) && r.tick(true, 5.03), "let go and pressed again");
}

#[test]
fn a_pad_that_lies_still_does_nothing_at_all() {
    let mut d = Desk::new(Place::Match);
    // Sticks never rest at exactly zero.
    d.axis(Axis::LeftX, 0.08).axis(Axis::LeftY, -0.1).axis(Axis::RightY, 0.12).axis(Axis::L2, 0.02).frames(600);
    assert_eq!((d.did(), d.moves, d.wheel), (vec![], 0, 0.0));
}

#[test]
fn the_cursor_moves_by_time_and_stays_in_the_window() {
    let run = |fps: f32| { let mut d = Desk::new(Place::Front); d.dt = 1.0 / fps; d.pointer = vec2(100.0, 500.0); d.axis(Axis::LeftX, 1.0).frames((fps * 0.5) as usize); d.pointer };
    let (slow, fast) = (run(30.0), run(240.0));
    assert!((slow.x - fast.x).abs() < 2.0, "{slow} {fast}: not tied to the frame rate");
    assert!((fast.x - 100.0 - 0.5 * 0.9 * SIZE.x).abs() < 2.0, "{fast}");
    let mut d = Desk::new(Place::Front);
    d.axis(Axis::LeftX, -1.0).axis(Axis::LeftY, 1.0).frames(300);
    assert_eq!(d.pointer, Vec2::ZERO, "up and left, into the corner");
    // One very long frame (a map loading) is a small step.
    let mut d = Desk::new(Place::Front);
    d.dt = 8.0;
    d.axis(Axis::LeftX, 1.0).frame();
    assert!(d.pointer.x < SIZE.x * 0.5 + 100.0);
}

#[test]
fn the_left_trigger_and_the_slider_set_the_speed() {
    let run = |slider: f32, trigger: f32| {
        let mut d = Desk::new(Place::Match);
        d.pointer = vec2(0.0, 500.0);
        d.settings.cursor_speed = slider;
        d.axis(Axis::L2, trigger).axis(Axis::LeftX, 1.0).frames(10);
        d.pointer.x
    };
    let normal = run(0.5, 0.0);
    assert!((run(0.5, 1.0) / normal - 0.2).abs() < 0.01);
    assert!((run(0.5, 0.5) / normal - 0.6).abs() < 0.01, "further in, slower");
    assert!((run(0.0, 0.0) / normal - 0.25).abs() < 0.01);
    assert!(run(0.75, 0.0) / normal > 1.9);
}

#[test]
fn a_is_a_click_and_a_quick_tap_still_counts() {
    let mut d = Desk::new(Place::Match);
    d.hold(Button::South).frame();
    assert_eq!(d.did(), [Did::Down]);
    d.frames(30);
    assert_eq!(d.did(), [], "held, for dragging");
    d.free(Button::South).frame();
    assert_eq!(d.did(), [Did::Up]);
    // Down and up between two frames.
    d.hold(Button::South).free(Button::South).frame();
    assert_eq!(d.did(), [Did::Down]);
    d.frame();
    assert_eq!(d.did(), [Did::Up]);
}

#[test]
fn pressing_a_does_not_shake_the_cursor_off_its_target() {
    let mut d = Desk::new(Place::Match);
    let at = d.pointer;
    d.axis(Axis::LeftX, 0.4).hold(Button::South);
    // (The press takes effect after this frame's movement; the frames after it hold still.)
    d.frame();
    let pressed_at = d.pointer;
    assert!((pressed_at - at).length() < 8.0);
    d.frames(5);
    assert_eq!(d.pointer, pressed_at);
    d.axis(Axis::LeftX, 1.0).frames(3);
    assert!(d.pointer.x > pressed_at.x, "a full push drags at once");
}

#[test]
fn b_goes_back_but_never_quits_or_pauses() {
    let escape = [Did::KeyDown(KeyCode::Escape), Did::KeyUp(KeyCode::Escape)];
    for (place, game, back) in [
        (Place::Home, MatchView::default(), false),
        (Place::Title, MatchView::default(), false),
        (Place::End, MatchView::default(), false),
        (Place::Front, MatchView::default(), true),
        (Place::Menu { pause: true }, MatchView::default(), true),
        (Place::Menu { pause: false }, MatchView::default(), true),
        (Place::Match, MatchView::default(), false),
        (Place::Match, MatchView { can_cancel: true, ..Default::default() }, true),
        (Place::Match, MatchView { modal: true, ..Default::default() }, true),
    ] {
        let mut d = Desk::new(place);
        d.board.view = game.clone();
        assert_eq!(d.tap(Button::East), if back { &escape[..] } else { &[] }, "{place:?} {game:?}");
    }
}

#[test]
fn the_menu_button_pauses_and_resumes() {
    assert_eq!(Desk::new(Place::Match).tap(Button::Start), [Did::Pause]);
    assert_eq!(Desk::new(Place::Menu { pause: true }).tap(Button::Start), [Did::KeyDown(KeyCode::Escape), Did::KeyUp(KeyCode::Escape)]);
    assert_eq!(Desk::new(Place::Front).tap(Button::Start), [], "nothing to pause");
    let mut d = Desk::new(Place::Match);
    d.board.view.modal = true;
    assert_eq!(d.tap(Button::Start), [], "a popup is answered first");
}

#[test]
fn the_screens_main_rs_reports() {
    use crate::{frontend::{MenuPage, Screen}, menus::Menu};
    assert_eq!(Place::now(true, Some(Screen::Main), None), Place::Title);
    assert_eq!(Place::now(false, Some(Screen::Main), None), Place::Home);
    assert_eq!(Place::now(false, Some(Screen::Menu(MenuPage::Mods)), None), Place::Front);
    assert_eq!(Place::now(false, None, Some(Menu::Pause)), Place::Menu { pause: true });
    for end in [Menu::Victory, Menu::Defeat, Menu::CoopVictory, Menu::CoopDefeat] { assert_eq!(Place::now(false, None, Some(end)), Place::End); }
    assert_eq!(Place::now(false, None, None), Place::Match);
}

#[test]
fn unplugging_lets_go_without_placing_anything() {
    let mut d = Desk::new(Place::Match);
    d.hold(Button::South).axis(Axis::LeftX, 1.0).frames(3);
    assert_eq!(d.did(), [Did::Down]);
    d.send(Event::Disconnected { pad: 0 }).frame();
    assert_eq!(d.did(), [Did::Dropped, Did::Pause], "not Up: a release places the tower in hand");
    let at = d.pointer;
    d.frames(30);
    assert_eq!((d.did(), d.pointer), (vec![], at));
    // Back again: nothing is still held.
    d.send(Event::Connected { pad: 0 }).frames(5);
    assert_eq!((d.did(), d.pointer), (vec![], at));
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
}

#[test]
fn unplugging_does_not_pause_co_op_or_the_menus() {
    for (place, coop) in [(Place::Match, true), (Place::Front, false), (Place::End, false), (Place::Menu { pause: true }, false)] {
        let mut d = Desk::new(place);
        d.board.view.coop = coop;
        d.send(Event::Disconnected { pad: 0 }).frame();
        assert_eq!(d.did(), [], "{place:?}");
    }
    // Nor a match played with the mouse, when the pad beside it switches itself off.
    let mut d = Desk::new(Place::Match);
    d.core.mouse_last = true;
    d.send(Event::Disconnected { pad: 0 }).frame();
    assert_eq!(d.did(), []);
}

#[test]
fn losing_the_window_lets_go_of_everything() {
    let mut d = Desk::new(Place::Front);
    d.hold(Button::South).hold(Button::East).frame();
    assert_eq!(d.did(), [Did::Down, Did::KeyDown(KeyCode::Escape)]);
    let mut out = List { pointer: &mut d.pointer, wheel: &mut d.wheel, did: &mut d.did, moves: &mut d.moves, mark: &mut None };
    d.core.let_go(&mut out);
    assert_eq!(d.did(), [Did::Dropped, Did::KeyUp(KeyCode::Escape)]);
    d.frames(10);
    assert_eq!(d.did(), [], "still held on the pad, but not pressed again by itself");
}

#[test]
fn several_pads_are_one() {
    let mut d = Desk::new(Place::Match);
    d.send(Event::Connected { pad: 1 });
    // Steam's virtual pad and the real one report the same press a frame apart.
    d.hold(Button::South).frame().send(Event::Button { pad: 1, button: Button::South, down: true }).frame().free(Button::South).frame();
    d.send(Event::Button { pad: 1, button: Button::South, down: false }).frames(3);
    assert_eq!(d.did(), [Did::Down, Did::Up]);
    // Either stick steers; the one pushed further wins.
    d.axis(Axis::LeftX, 0.3).send(Event::Axis { pad: 1, axis: Axis::LeftX, value: -1.0 }).frames(30);
    assert!(d.pointer.x < 800.0);
    // One of two unplugged is no reason to stop.
    d.send(Event::Disconnected { pad: 1 }).frames(3);
    assert_eq!(d.did(), []);
    assert!(d.core.pads.connected());
}

#[test]
fn events_that_make_no_sense_are_harmless() {
    let mut p = Pads::default();
    p.apply(Event::Button { pad: 7, button: Button::South, down: true });
    p.apply(Event::Axis { pad: 7, axis: Axis::L2, value: 1.0 });
    p.apply(Event::Disconnected { pad: 7 });
    assert!(!p.connected() && !p.lost && p.held == Default::default(), "a pad nobody announced");
    p.apply(Event::Connected { pad: 0 });
    for value in [f32::NAN, f32::INFINITY, -9.0, 9.0] {
        p.apply(Event::Axis { pad: 0, axis: Axis::LeftX, value });
        assert!(p.left().is_finite() && p.left().length() <= 1.0);
    }
}

#[test]
fn a_finger_resting_on_a_trigger_presses_once() {
    let mut p = Pads::default();
    p.apply(Event::Connected { pad: 0 });
    let mut presses = 0;
    for value in [0.3, 0.36, 0.33, 0.36, 0.3, 0.37, 0.1, 0.5] {
        p.apply(Event::Axis { pad: 0, axis: Axis::R2, value });
        presses += p.pressed.has(Button::R2) as u32;
        p.end_frame();
    }
    assert_eq!(presses, 2);
}

#[test]
fn the_dpad_steps_and_the_right_stick_scrolls() {
    let mut d = Desk::new(Place::Front);
    let at = d.pointer;
    d.tap(Button::Right);
    assert_eq!(d.pointer, at + vec2(SIZE.y / 90.0, 0.0), "no buttons known: one tap, one step");
    d.tap(Button::Up);
    assert!(d.pointer.y < at.y, "up is up");
    d.axis(Axis::RightY, 1.0).frames(60);
    assert!((d.wheel - 12.0).abs() < 0.5, "{}", d.wheel);
    assert_eq!(d.did(), []);
}

#[test]
fn damaged_settings_cost_only_themselves() {
    let read = |v: serde_json::Value| Settings::load(&json!({ "controller": v }));
    let d = Settings::default();
    for junk in [json!(null), json!([]), json!("fast"), json!(3), json!({ "cursor_speed": "fast", "left_dead": null, "right_dead": {} })] { assert_eq!(read(junk), d); }
    assert_eq!(Settings::load(&json!({})), d);
    let odd = read(json!({ "cursor_speed": 1e30, "left_dead": -4, "right_dead": 0.3 }));
    assert_eq!((odd.cursor_speed, odd.left_dead, odd.right_dead), (1.0, 0.0, 0.3));
    let mine = Settings { cursor_speed: 0.8, left_dead: 0.1, right_dead: 0.25, swap_sticks: true, nintendo: true, no_hold: true, ..d.clone() };
    assert_eq!(read(mine.to_json()), mine);
    assert_eq!((d.speed() * 100.0).round(), 100.0);
    for layout in 0..3 {
        let mut one = Settings::default();
        one.lay_out(layout);
        assert_eq!(read(one.to_json()), one);
        assert_eq!(read(json!({ "layout": (["Default", "Left Hand", "Right Hand"][layout]), "swap_sticks": layout == 2, "buttons": 7 })), one, "its buttons, when they're damaged");
    }
    for junk in [json!(1), json!("Third Hand"), json!(["Left Hand"])] { assert_eq!(read(json!({ "layout": junk, "nintendo": 1, "no_hold": "yes" })), d); }
}

/// A page: a title bar with two buttons, a column of three, a large card with a small button in it.
fn page() -> Vec<Target> {
    [(100.0, 50.0, 120.0, 60.0), (1700.0, 50.0, 120.0, 60.0), (300.0, 300.0, 400.0, 80.0), (300.0, 400.0, 400.0, 80.0), (300.0, 500.0, 400.0, 80.0), (1000.0, 300.0, 600.0, 400.0), (1500.0, 320.0, 60.0, 60.0)]
        .map(|(x, y, w, h)| Target::new(Rect::new(x, y, w, h), false)).to_vec()
}

#[test]
fn the_dpad_goes_from_button_to_button() {
    let mut d = Desk::new(Place::Front);
    d.core.targets = page();
    let c = |i: usize| targets::rest(&page(), &page()[i], SIZE);
    d.pointer = c(0);
    let mut go = |b: Button| { d.tap(b); d.frames(30); d.pointer };
    assert_eq!([Button::Down, Button::Down, Button::Down].map(&mut go), [c(2), c(3), c(4)]);
    assert_eq!([Button::Right, Button::Left].map(&mut go), [c(5), c(4)], "across and back");
    assert_eq!([Button::Up, Button::Up, Button::Up].map(&mut go), [c(3), c(2), c(0)]);
    assert_eq!([Button::Right, Button::Right].map(&mut go), [c(1), c(1)], "the end of the row");
    d.pointer = c(5);
    d.tap(Button::Up);
    d.frames(30);
    assert!(d.pointer == c(6) || d.pointer == c(1), "a button inside a card can be reached: {}", d.pointer);
    // Every button can be reached from every other.
    for from in 0..page().len() {
        let (mut seen, mut todo) = (vec![from], vec![from]);
        while let Some(i) = todo.pop() {
            for (_, way) in super::core::DIRECTIONS {
                let Some(at) = targets::next(&page(), c(i), way) else { continue };
                let j = page().iter().position(|t| t.rect.center() == at).unwrap();
                if !seen.contains(&j) { seen.push(j); todo.push(j); }
            }
        }
        assert_eq!(seen.len(), page().len(), "from {from}: {seen:?}");
    }
    assert_eq!(d.did(), [], "and none of it presses anything");
}

#[test]
fn the_dpad_scrolls_where_there_is_no_button_and_moves_a_held_slider() {
    let mut d = Desk::new(Place::Front);
    d.core.targets = page();
    d.core.targets.truncate(5);
    d.pointer = targets::rest(&d.core.targets, &page()[4], SIZE);
    let at = d.pointer;
    d.tap(Button::Down);
    assert_eq!((d.wheel, d.pointer), (-2.0, at));
    d.hold(Button::South).frames(14).hold(Button::Right).frame().free(Button::Right).frame();
    assert_eq!(d.pointer, at + vec2(12.0, 0.0));
    d.free(Button::South).frame();
    assert_eq!(d.did(), [Did::Down, Did::Up]);
}

#[test]
fn b_closes_a_popup_over_the_main_menu_with_its_own_button() {
    for (place, clicks) in [(Place::Home, true), (Place::Title, true), (Place::Front, false)] {
        let mut d = Desk::new(place);
        d.core.targets = page();
        d.core.targets[3].close = true;
        let did = d.tap(Button::East);
        assert_eq!(did == [Did::Down, Did::Up], clicks, "{did:?}");
        assert_eq!(d.pointer == page()[3].rect.center(), clicks);
        assert!(!clicks || !did.contains(&Did::KeyDown(KeyCode::Escape)));
    }
}

#[test]
fn the_bumpers_turn_pages() {
    let mut d = Desk::new(Place::Front);
    assert_eq!(d.tap(Button::R1), [Did::KeyDown(KeyCode::Right), Did::KeyUp(KeyCode::Right)]);
    assert_eq!(d.tap(Button::L1), [Did::KeyDown(KeyCode::Left), Did::KeyUp(KeyCode::Left)]);
}

#[test]
fn the_screens_say_which_buttons_they_have() {
    let (mut out, mut away) = (Vec::new(), Vec::new());
    let r = Rect::new;
    targets::turn(true, SIZE, &mut out, &mut away);
    assert!(targets::watching());
    let whole = |x: Rect, name: &str| targets::seen(x, x, name);
    let list = Some(r(100.0, 300.0, 300.0, 600.0));
    let page = || {
        whole(r(100.0, 100.0, 200.0, 50.0), "Page/PlayButton");
        whole(r(102.0, 101.0, 196.0, 48.0), "PlayButton");
        whole(r(0.0, 0.0, SIZE.x, SIZE.y), "Dim");
        whole(r(500.0, 100.0, 90.0, 50.0), "Popup/Buttons/CancelButton");
        targets::seen(r(100.0, 900.0, 200.0, 10.0), r(100.0, 900.0, 200.0, 80.0), "a row scrolled almost out");
        whole(r(-300.0, 100.0, 200.0, 50.0), "off the screen");
        targets::drawn(r(100.0, 800.0, 200.0, 80.0), r(100.0, 800.0, 200.0, 80.0), list, "Row");
        targets::drawn(r(100.0, 890.0, 200.0, 10.0), r(100.0, 890.0, 200.0, 80.0), list, "Row");
        targets::drawn(r(100.0, 900.0, 200.0, 0.0), r(700.0, 990.0, 200.0, 80.0), list, "Row");
    };
    page();
    targets::turn(true, SIZE, &mut out, &mut away);
    assert_eq!(out[..2], [Target::new(r(100.0, 100.0, 200.0, 50.0), false), Target::new(r(500.0, 100.0, 90.0, 50.0), true)]);
    assert_eq!((out.len(), away.len()), (3, 1), "the row below the edge of its list is known, the one beside the list isn't in reach");
    assert_eq!((out[2].list, away[0].list, away[0].whole.y), (list, list, 890.0));
    // The same numbers in the next frame, one each.
    let ids = [out[2].id, away[0].id];
    page();
    targets::turn(true, SIZE, &mut out, &mut away);
    assert_eq!([out[2].id, away[0].id], ids);
    assert!(ids[0] != ids[1] && !ids.contains(&0));
    page();
    targets::turn(false, SIZE, &mut out, &mut away);
    assert!(out.is_empty() && away.is_empty() && !targets::watching(), "unplugged: nobody asks");
}

/// The controller can only press what a mouse and keyboard can: no part of it names the
/// simulation or its commands, so there is no other way in.
#[test]
fn the_controller_has_no_way_to_the_simulation() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/controller");
    for file in std::fs::read_dir(dir).unwrap().flatten().filter(|f| !f.file_name().to_string_lossy().starts_with("tests")) {
        let text = std::fs::read_to_string(file.path()).unwrap();
        for name in ["crate::game", "crate::coop", "rrbtd6_coop", "coop_input", "engine::", "&mut Game)", "&mut Game,"] {
            assert!(!text.contains(name), "{:?} mentions {name}", file.file_name());
        }
    }
}

#[test]
fn a_button_that_is_waited_for_does_nothing_else() {
    let mut d = Desk::new(Place::Front);
    let listen = |d: &mut Desk| {
        d.time += d.dt as f64;
        let now = Now { dt: d.dt, time: d.time, size: SIZE, pointer: d.pointer };
        d.core.listen(now, &mut List { pointer: &mut d.pointer, wheel: &mut d.wheel, did: &mut d.did, moves: &mut d.moves, mark: &mut None })
    };
    // A opened the wait and is still held: it comes up as ever, once.
    d.frame().hold(Button::South).frame();
    d.did.clear();
    assert_eq!(listen(&mut d), None);
    d.free(Button::South);
    assert_eq!((listen(&mut d), listen(&mut d), d.did.clone()), (None, None, vec![Did::Up]));
    let at = (d.pointer, d.wheel);
    d.hold(Button::Down);
    assert_eq!((listen(&mut d), listen(&mut d)), (Some(Button::Down), None));
    // Held a moment longer, back in the menu: no step from that press.
    d.frame();
    assert_eq!((d.pointer, d.wheel, d.did.len()), (at.0, at.1, 1));
    d.free(Button::Down).frame().hold(Button::East);
    assert_eq!((listen(&mut d), d.did.len()), (Some(Button::East), 1));
}

#[test]
fn from_nowhere_any_way_on_the_dpad_leads_to_a_button() {
    for (from, way) in [(vec2(900.0, 1000.0), Button::Down), (vec2(20.0, 20.0), Button::Up), (vec2(1900.0, 900.0), Button::Right), (vec2(900.0, 540.0), Button::Left)] {
        let mut d = Desk::new(Place::Front);
        d.core.targets = page();
        d.pointer = from;
        d.tap(way);
        d.frames(30);
        assert!(targets::on(&page(), d.pointer).is_some(), "{from} {way:?}: {}", d.pointer);
        assert_eq!((d.wheel, d.did()), (0.0, vec![]));
    }
}

#[test]
fn every_button_of_any_page_is_reached_with_the_dpad_alone() {
    let mut n = 11u32;
    let mut roll = |k: usize| { n = n.wrapping_mul(1103515245).wrapping_add(12345); (n >> 16) as usize % k };
    let (mut all, mut found) = (0, 0);
    for _ in 0..150 {
        let mut page: Vec<Target> = Vec::new();
        let count = 4 + roll(12);
        while page.len() < count {
            let (w, h) = ([60.0, 120.0, 250.0, 500.0][roll(4)], [60.0, 100.0, 160.0][roll(3)]);
            let rect = Rect::new(roll(1920 - w as usize) as f32, roll(1080 - h as usize) as f32, w, h);
            let wide = Rect::new(rect.x - 5.0, rect.y - 5.0, w + 10.0, h + 10.0);
            if page.iter().all(|t| !t.rect.overlaps(&wide)) { page.push(Target::new(rect, false)); }
        }
        for from in 0..count {
            let (mut seen, mut todo) = (vec![from], vec![from]);
            while let Some(i) = todo.pop() {
                for (_, way) in super::core::DIRECTIONS {
                    let Some(at) = targets::next(&page, page[i].rect.center(), way) else { continue };
                    let j = page.iter().position(|t| t.rect.center() == at).unwrap();
                    if !seen.contains(&j) { seen.push(j); todo.push(j); }
                }
            }
            all += count;
            found += seen.len();
        }
    }
    assert!(found as f32 >= 0.995 * all as f32, "{found} of {all}");
}

#[test]
fn a_press_just_beside_a_button_is_on_it() {
    let mut d = Desk::new(Place::Front);
    d.core.targets = page();
    let edge = page()[2].rect;
    d.pointer = vec2(edge.x - 8.0, edge.y + 10.0);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    assert_eq!(d.pointer, edge.center());
    d.core.mouse_last = true;
    // Further off it's a click where the hand is, for whatever is there.
    d.pointer = vec2(edge.x - 40.0, edge.y + 10.0);
    let at = d.pointer;
    assert_eq!((d.tap(Button::South), d.pointer), (vec![Did::Down, Did::Up], at));
}

#[test]
fn the_hand_is_slower_over_a_small_button() {
    let run = |from: Vec2| {
        let mut d = Desk::new(Place::Front);
        d.core.targets = page();
        d.pointer = from;
        // (LT: freely.)
        d.axis(Axis::L2, 1.0).axis(Axis::LeftX, 1.0).frame();
        d.pointer.x - from.x
    };
    let (open, small, card) = (run(vec2(800.0, 900.0)), run(page()[0].rect.center()), run(vec2(1100.0, 600.0)));
    assert!((small / open - 0.6).abs() < 0.01 && (card / open - 1.0).abs() < 0.01, "{open} {small} {card}");
}

#[test]
fn a_press_meant_for_the_match_chooses_nothing_as_it_ends() {
    let mut d = Desk::new(Place::Match);
    d.frame().hold(Button::South).frame();
    assert_eq!(d.did(), [Did::Down]);
    // Defeat comes while A is down, then A again at once: neither is a click there.
    d.show(Place::End).frame().free(Button::South).frames(2);
    assert_eq!(d.did(), [Did::Dropped]);
    assert_eq!(d.tap(Button::South), []);
    // A moment later it is, and any other screen takes it at once.
    d.frames(30);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    d.show(Place::Front).frame();
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
}

#[test]
fn y_held_in_the_menus_is_shift() {
    let shift = |down| if down { Did::KeyDown(KeyCode::LeftShift) } else { Did::KeyUp(KeyCode::LeftShift) };
    let mut d = Desk::new(Place::Front);
    d.hold(Button::North).frame();
    assert_eq!(d.tap(Button::South), [shift(true), Did::Down, Did::Up]);
    d.free(Button::North).frame();
    assert_eq!(d.did(), [shift(false)]);
    // Never left down: another screen, a match that starts, a pad that goes.
    for next in [Place::Home, Place::Match] {
        d.show(Place::Front).hold(Button::North).frame().show(next).frame();
        assert_eq!(d.did(), [shift(true), shift(false)], "{next:?}");
        d.free(Button::North).frames(2).did();
    }
    d.show(Place::Front).hold(Button::North).frame().send(Event::Disconnected { pad: 0 }).frame();
    assert_eq!(d.did(), [shift(true), shift(false)]);
}

#[test]
fn a_cat_in_the_menus_breaks_nothing() {
    use Button::*;
    const ALL: [Button; 14] = [South, East, West, North, L1, R1, Select, Start, L3, R3, Up, Right, Down, Left];
    const PLACES: [Place; 7] = [Place::Title, Place::Home, Place::Front, Place::Menu { pause: true }, Place::Menu { pause: false }, Place::End, Place::Match];
    for seed in 1..=150u32 {
        let mut n = seed * 77;
        let mut roll = |k: usize| { n = n.wrapping_mul(1103515245).wrapping_add(12345); (n >> 16) as usize % k };
        let mut d = Desk::new(Place::Title);
        (d.settings.nintendo, d.settings.no_hold) = (seed % 5 == 0, seed % 3 == 0);
        d.settings.lay_out(seed as usize % 4 % 3);
        let (mut down, mut shift, mut place, mut on) = (false, false, Place::Title, true);
        for _ in 0..4000 {
            match roll(12) {
                0..=3 if on => { d.hold(ALL[roll(14)]); }
                4..=7 if on => { d.free(ALL[roll(14)]); }
                8 if on => { d.axis([Axis::LeftX, Axis::LeftY, Axis::RightY, Axis::L2][roll(4)], roll(201) as f32 / 100.0 - 1.0); }
                9 if roll(20) == 0 => { place = PLACES[roll(7)]; d.show(place); }
                10 if roll(40) == 0 => { d.send(if on { Event::Disconnected { pad: 0 } } else { Event::Connected { pad: 0 } }); on = !on; }
                11 if roll(10) == 0 => d.core.targets = (0..roll(12)).map(|_| Target::new(Rect::new(roll(1800) as f32, roll(1000) as f32, 20.0 + roll(300) as f32, 20.0 + roll(80) as f32), roll(6) == 0)).filter(|t| Rect::new(0.0, 0.0, SIZE.x, SIZE.y).contains(t.rect.center())).map(|t| Target { slider: t.rect.w < 100.0, ..t }).collect(),
                _ => {}
            }
            d.frame();
            assert!(d.pointer.is_finite() && Rect::new(0.0, 0.0, SIZE.x, SIZE.y).contains(d.pointer), "seed {seed}: {}", d.pointer);
            for what in d.did() {
                match what {
                    Did::Down => { assert!(!down, "seed {seed}: down twice"); down = true; }
                    Did::Up | Did::Dropped => { assert!(down, "seed {seed}: up without down"); down = false; }
                    Did::KeyDown(KeyCode::Escape) => assert!(!matches!(place, Place::Title | Place::Home | Place::End), "seed {seed}: Escape at {place:?}"),
                    Did::KeyDown(KeyCode::LeftShift) => { assert!(!shift && place == Place::Front); shift = true; }
                    Did::KeyUp(KeyCode::LeftShift) => { assert!(shift); shift = false; }
                    _ => {}
                }
            }
            assert!(!shift || place == Place::Front, "seed {seed}");
        }
        for b in ALL { d.free(b); }
        for a in [Axis::LeftX, Axis::LeftY, Axis::RightY, Axis::L2] { d.axis(a, 0.0); }
        d.frames(60).did();
        let at = d.pointer;
        d.frames(60);
        assert_eq!((d.did(), d.pointer), (vec![], at), "seed {seed}");
    }
}

/// Every pad event of these seconds, brought to the game in frames as long as `frames` says, over and over.
pub fn played(mut d: Desk, events: &[(f64, Event)], frames: &[f64]) -> Desk {
    let (mut left, mut t) = (events.iter().peekable(), 0.0);
    for i in 0.. {
        d.dt = frames[i % frames.len()] as f32;
        t += frames[i % frames.len()];
        let mut inbox = Vec::new();
        while let Some((_, e)) = left.next_if(|(at, _)| *at <= t) { super::arrive(&mut inbox, *e); }
        for e in inbox { d.core.pads.arrive(e); }
        let busy = d.core.match_play.busy();
        d.core.pads.intake(busy, false);
        d.frame();
        if left.peek().is_none() && !d.core.pads.waits() && i > 60 { break; }
    }
    d
}
fn taps(buttons: &[Button], every: f64) -> Vec<(f64, Event)> {
    buttons.iter().enumerate().flat_map(|(i, b)| [(0.0, true), (0.4 * every, false)].map(|(later, down)| {
        let event = match b { Button::R2 => Event::Axis { pad: 0, axis: Axis::R2, value: down as u8 as f32 }, _ => Event::Button { pad: 0, button: *b, down } };
        (0.01 + i as f64 * every + later, event)
    })).collect()
}

#[test]
fn no_press_is_lost_or_out_of_turn_in_a_long_frame() {
    use Button::*;
    // As a game without a hitch has them, frame by frame, and with frames of up to half a second.
    let hitches: [&[f64]; 5] = [&[1.0 / 30.0], &[0.3], &[0.016, 0.016, 0.25], &[0.5, 0.004], &[0.1, 0.02]];
    let same = |start: &dyn Fn() -> Desk, events: &[(f64, Event)], what: &dyn Fn(&mut Desk) -> String| {
        let smooth = what(&mut played(start(), events, &[1.0 / 240.0]));
        for h in hitches { assert_eq!(what(&mut played(start(), events, h)), smooth, "{h:?}"); }
        smooth
    };
    let shop = || Desk::new(Place::Match);
    let clicks = |d: &mut Desk| format!("{:?}", d.did.iter().filter(|x| matches!(x, Did::Down | Did::Up)).collect::<Vec<_>>());
    assert_eq!(same(&|| Desk::new(Place::Front), &taps(&[South; 5], 0.12), &clicks).matches("Down").count(), 5);
    // Three towers on in the shop, down it goes, and its first upgrade: in that order.
    let first = same(&shop, &taps(&[R1, R1, R1, South, Up, South], 0.12), &|d| format!("{:?} {:?}", d.board.towers.len(), d.did));
    assert!(first.starts_with('1') && first.ends_with("Ask(\"upgrade1\")]"), "{first}");
    // Three abilities with the trigger, which is an axis.
    let bar = || { let mut d = Desk::new(Place::Match); d.board.bar = vec![(true, false); 6]; d };
    let used = |d: &mut Desk| format!("{:?}", d.did);
    assert_eq!(same(&bar, &taps(&[R2, R2, South, R2, South, South], 0.12), &used), r#"[Ask("ability2"), Ask("ability4"), Ask("ability5")]"#);
}

#[test]
fn a_quick_flick_counts_in_a_long_frame_too() {
    let flick = |at: f64| [(0.0, 0.4), (0.01, 1.0), (0.05, 0.6), (0.07, 0.0)].map(|(t, x)| (at + t, Event::Axis { pad: 0, axis: Axis::LeftX, value: x }));
    let events: Vec<_> = (0..3).flat_map(|i| flick(0.01 + 0.15 * i as f64)).collect();
    for h in [&[1.0 / 240.0][..], &[1.0 / 30.0], &[0.3], &[0.5, 0.004]] {
        let mut d = Desk::new(Place::Front);
        d.core.targets = (0..6).map(|i| Target::new(Rect::new(100.0 + 200.0 * i as f32, 500.0, 150.0, 150.0), false)).collect();
        d.pointer = vec2(175.0, 575.0);
        let mut d = played(d, &events, h);
        d.dt = 1.0 / 60.0;
        d.frames(40);
        assert!(d.core.targets[3].rect.contains(d.pointer), "{h:?}: {}", d.pointer);
    }
}

#[test]
fn what_was_waiting_is_gone_with_the_window() {
    let mut d = Desk::new(Place::Front);
    for (_, e) in taps(&[Button::South; 4], 0.1) { d.core.pads.arrive(e); }
    d.core.pads.arrive(Event::Disconnected { pad: 0 });
    d.core.pads.release();
    d.core.pads.intake(false, false);
    assert!(d.core.pads.lost && !d.core.pads.waits() && !d.core.pads.connected());
}

#[test]
fn a_nintendo_controller_has_a_where_it_says_a() {
    for place in [Place::Front, Place::Match] {
        let mut d = Desk::new(place);
        d.settings.nintendo = true;
        assert_eq!(d.tap(Button::East), [Did::Down, Did::Up]);
        if place == Place::Match { d.board.view.selected = Some(1); }
        d.tap(Button::South);
        d.settings.nintendo = false;
        assert_eq!(d.tap(Button::South).first(), Some(&Did::Down));
    }
    // Switched with that very press: the button that's down is let go, and nothing else comes of it.
    let mut d = Desk::new(Place::Front);
    d.hold(Button::South).frames(3);
    d.settings.nintendo = true;
    d.axis(Axis::LeftX, 0.0).frames(30).free(Button::South).frames(5);
    assert_eq!(d.did(), [Did::Down, Did::Up]);
}

#[test]
fn without_holding_a_slider_is_let_go_with_a_second_press() {
    let mut d = Desk::new(Place::Front);
    d.settings.no_hold = true;
    d.core.targets = page();
    d.core.targets.truncate(5);
    d.core.targets[4].slider = true;
    d.pointer = targets::rest(&d.core.targets, &page()[4], SIZE);
    let at = d.pointer;
    assert_eq!(d.tap(Button::South), [Did::Down]);
    d.frames(30).tap(Button::Right);
    assert_eq!((d.did(), d.pointer), (vec![], at + vec2(12.0, 0.0)));
    for end in [Button::South, Button::East] {
        assert_eq!(d.tap(end), [Did::Up], "and that press is nothing more");
        d.pointer = at;
        assert_eq!(d.tap(Button::South), [Did::Down]);
    }
    d.show(Place::Menu { pause: true }).frame();
    assert_eq!(d.did(), [Did::Dropped], "another screen: it's let go");
    // Any other button is a click as ever.
    d.core.targets[4].slider = false;
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
}

#[test]
fn an_hour_of_play_leaves_nothing_behind() {
    use Button::*;
    const ALL: [Button; 14] = [South, East, West, North, L1, R1, Select, Start, L3, R3, Up, Right, Down, Left];
    let mut n = 11u32;
    let mut roll = |k: usize| { n = n.wrapping_mul(1103515245).wrapping_add(12345); (n >> 16) as usize % k };
    let mut d = Desk::new(Place::Front);
    d.board.bar = vec![(true, false); 4];
    let (mut most, mut down) = (0, false);
    for i in 0..216_000 {
        // Another screen, or a match, every few seconds, each with buttons of its own.
        if i % 240 == 0 {
            d.show([Place::Front, Place::Match, Place::Popup, Place::Menu { pause: true }][roll(4)]);
            d.board.view.selected = Some(roll(3) as u64).filter(|_| roll(2) == 0);
            d.core.targets = (0..12).map(|k| Target { id: (i * 100 + k + 1) as u64, ..Target::new(Rect::new(100.0 + 280.0 * (k % 6) as f32, 200.0 + 300.0 * (k / 6) as f32, 200.0, 80.0), false) }).collect();
        }
        match roll(8) {
            0..=1 => { d.core.pads.arrive(Event::Button { pad: 0, button: ALL[roll(14)], down: true }); }
            2..=3 => { d.core.pads.arrive(Event::Button { pad: 0, button: ALL[roll(14)], down: false }); }
            4 => { d.core.pads.arrive(Event::Axis { pad: 0, axis: [Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::L2, Axis::R2][roll(5)], value: roll(201) as f32 / 100.0 - 1.0 }); }
            // The window loses the keyboard, or the computer has slept for a while.
            5 if roll(400) == 0 => d.lose_focus(),
            6 if roll(400) == 0 => d.time += 9000.0,
            _ => {}
        }
        let busy = d.core.match_play.busy();
        d.core.pads.intake(busy, false);
        d.frame();
        for what in d.did() { match what { Did::Down => { assert!(!down); down = true; } Did::Up | Did::Dropped => { assert!(down); down = false; } _ => {} } }
        most = most.max(d.core.kept_in_mind());
    }
    assert!(most < 200, "{most}");
    d.lose_focus();
    d.show(Place::Front).frames(120).did();
    let at = d.pointer;
    assert_eq!((d.frames(120).did(), d.pointer), (vec![], at));
}

#[test]
fn what_is_drawn_without_a_frame_starting_does_not_pile_up() {
    let r = Rect::new(100.0, 100.0, 100.0, 50.0);
    let (mut some, mut away) = (Vec::new(), Vec::new());
    targets::turn(true, SIZE, &mut some, &mut away);
    for _ in 0..100_000 { targets::drawn(r, r, None, "Button"); }
    assert!(targets::seen_now() <= 20_000);
    targets::turn(true, SIZE, &mut some, &mut away);
    assert_eq!((targets::seen_now(), some.len()), (0, 1));
}

/// Steam passes a pad on as one of its own, and on some systems the real one is heard as well, a few milliseconds apart.
#[test]
fn a_pad_that_is_there_twice_presses_once() {
    for lag in [0.0, 0.004, 0.015, 0.03] {
        for fps in [30.0, 60.0, 240.0] {
            let mut d = Desk::new(Place::Match);
            d.core.pads.apply(Event::Connected { pad: 1 });
            let mut events = Vec::new();
            for i in 0..10 { for pad in 0..2 { for (after, down) in [(0.0, true), (0.07, false)] {
                events.push((0.1 + 0.2 * i as f64 + lag * pad as f64 + after, Event::Button { pad, button: Button::North, down }));
                events.push((0.15 + 0.2 * i as f64 + lag * pad as f64 + after, Event::Button { pad, button: Button::West, down }));
            } } }
            events.sort_by(|a, b| a.0.total_cmp(&b.0));
            let d = played(d, &events, &vec![1.0 / fps; (3.0 * fps) as usize]);
            assert_eq!(d.did.iter().filter(|x| **x == Did::Ask("play".into())).count(), 10, "{lag} {fps}");
        }
    }
}

#[test]
fn a_pad_that_comes_back_with_a_button_down_presses_nothing() {
    let mut d = Desk::new(Place::Front);
    d.hold(Button::South).frames(5);
    d.send(Event::Disconnected { pad: 0 }).frames(5);
    assert_eq!(d.did(), [Did::Down, Did::Dropped]);
    // (Still down as it's plugged in again: only the button coming up is heard.)
    d.send(Event::Connected { pad: 0 }).frames(5).free(Button::South).frames(5);
    assert_eq!(d.did(), []);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
}
