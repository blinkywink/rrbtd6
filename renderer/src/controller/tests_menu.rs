//! The hand in the menus (menu.rs): made-up pages and lists, a stick, and where the clicks land.
use super::core::Place;
use super::pad::{Axis, Button};
use super::targets::{self, Target};
use super::tests::{Desk, Did, SIZE};
use macroquad::math::{Rect, Vec2, vec2};

/// Four by three tiles, a back button in the corner and a wide button at the bottom.
fn tiles() -> Vec<Target> {
    let grid = (0..12).map(|i| Rect::new(300.0 + 340.0 * (i % 4) as f32, 200.0 + 240.0 * (i / 4) as f32, 300.0, 200.0));
    grid.chain([Rect::new(20.0, 20.0, 100.0, 100.0), Rect::new(800.0, 960.0, 320.0, 90.0)]).map(|r| Target::new(r, false)).collect()
}
fn on(d: &Desk) -> Option<usize> { targets::on(&d.core.targets, d.pointer).and_then(|r| d.core.targets.iter().position(|t| t.rect == r)) }
fn at(i: usize) -> Vec2 { targets::rest(&tiles(), &tiles()[i], SIZE) }
fn desk() -> Desk { let mut d = Desk::new(Place::Front); d.core.targets = tiles(); d.pointer = at(0); d.frames(40); d }
/// The left stick (y up) out for a moment and back.
fn flick(d: &mut Desk, x: f32, y: f32) { d.axis(Axis::LeftX, x).axis(Axis::LeftY, y).frames(4).axis(Axis::LeftX, 0.0).axis(Axis::LeftY, 0.0).frame(); }

#[test]
fn a_flick_of_the_stick_is_one_button_that_way() {
    let mut d = desk();
    for (x, y, to) in [(1.0, 0.0, 1), (0.9, 0.3, 2), (0.0, -1.0, 6), (-0.3, -0.8, 10), (0.2, -1.0, 13), (0.0, 1.0, 10), (0.0, 1.0, 6), (-1.0, 0.0, 5)] {
        flick(&mut d, x, y);
        d.frames(30);
        assert_eq!((on(&d), d.pointer), (Some(to), at(to)), "{x} {y}");
    }
    assert_eq!(d.did(), []);
}

#[test]
fn the_hand_glides_and_rests_under_the_middle() {
    let mut d = desk();
    d.axis(Axis::LeftX, 1.0);
    let (from, to) = (at(0).x, at(1).x);
    let path: Vec<f32> = (0..20).map(|_| { d.frame(); (d.pointer.x - from) / (to - from) }).collect();
    assert!(path.windows(2).all(|w| w[1] >= w[0]) && path.iter().all(|x| *x <= 1.0), "no way back and never too far: {path:?}");
    assert!(path[0] > 0.0 && path[0] < 0.2, "it doesn't jump: {path:?}");
    assert!(path[8] > 0.85 && path[14] > 0.97, "and is there in a moment: {path:?}");
    // Under the middle, on the button. A small button inside a card has its own spot.
    for (i, t) in tiles().iter().enumerate() {
        let p = at(i);
        assert!(t.rect.contains(p) && p.x == t.rect.center().x && p.y > t.rect.center().y + 10.0, "{i}");
    }
    let card = [Target::new(Rect::new(100.0, 100.0, 400.0, 300.0), false), Target::new(Rect::new(250.0, 270.0, 100.0, 80.0), false)];
    for t in &card { assert_eq!(targets::on(&card, targets::rest(&card, t, SIZE)), Some(t.rect)); }
}

#[test]
fn a_press_hits_the_button_the_hand_is_heading_for() {
    // At any moment of the glide, and a frame of it at a time.
    for wait in 0..20 {
        let mut d = desk();
        d.axis(Axis::LeftX, 1.0).frame().axis(Axis::LeftX, 0.0).frames(wait);
        d.hold(Button::South).frame();
        assert_eq!((d.did(), on(&d), d.pointer), (vec![Did::Down], Some(1), at(1)), "after {wait} frames");
        d.free(Button::South).frame();
        assert_eq!((d.did(), d.pointer), (vec![Did::Up], at(1)));
    }
    // Several at once: the last one counts.
    let mut d = desk();
    for _ in 0..3 { flick(&mut d, 1.0, 0.0); }
    d.hold(Button::South).frame();
    assert_eq!((d.did(), on(&d)), (vec![Did::Down], Some(3)));
}

#[test]
fn held_it_goes_on_and_a_stick_that_springs_back_does_not_count() {
    let mut d = desk();
    d.axis(Axis::LeftX, 1.0).frames(60);
    assert_eq!(on(&d), Some(3), "along the row, to its end");
    let mut d = desk();
    d.pointer = at(1);
    d.frames(40);
    flick(&mut d, 1.0, 0.0);
    d.axis(Axis::LeftX, -0.4).frames(3).axis(Axis::LeftX, 0.0).frames(30);
    assert_eq!(on(&d), Some(2));
    // Wobbling round a corner is still one direction; turned for good it's a new one.
    let mut d = desk();
    d.axis(Axis::LeftX, 0.75).axis(Axis::LeftY, -0.66).frames(3).axis(Axis::LeftX, 0.66).axis(Axis::LeftY, -0.75).frames(3);
    d.axis(Axis::LeftX, 0.0).axis(Axis::LeftY, 0.0).frames(30);
    assert_eq!(on(&d), Some(1));
    d.axis(Axis::LeftX, 1.0).frames(3).axis(Axis::LeftX, 0.0).axis(Axis::LeftY, -1.0).frames(3).axis(Axis::LeftY, 0.0).frames(30);
    assert_eq!(on(&d), Some(6));
}

#[test]
fn a_new_screen_has_the_hand_on_a_button_but_not_from_a_second_press() {
    let mut d = desk();
    d.tap(Button::South);
    // What it opened: nothing under the hand.
    let popup = vec![Target::new(Rect::new(700.0, 600.0, 200.0, 90.0), false), Target::new(Rect::new(1000.0, 600.0, 200.0, 90.0), false)];
    d.core.targets = popup.clone();
    let before = d.pointer;
    d.frames(5);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    assert_eq!(d.pointer, before, "a second A at once is a click where the hand was");
    d.frames(60);
    assert_eq!(d.pointer, targets::rest(&popup, &popup[0], SIZE));
    // A mouse that's moved after the controller was used keeps the hand, also on its way somewhere.
    let mut d = desk();
    d.axis(Axis::LeftX, 1.0).frames(3).axis(Axis::LeftX, 0.0).frame();
    for i in 0..60 { d.pointer = vec2(100.0 + 5.0 * i as f32, 1000.0); d.frame(); }
    d.frames(60);
    assert_eq!(d.pointer, vec2(395.0, 1000.0));
    flick(&mut d, 0.0, 1.0);
    d.frames(30);
    assert!(on(&d).is_some(), "until the stick is used again");
    // Not with the mouse, not where the player put it with LT, and not at the end of a match.
    let away = vec2(100.0, 1000.0);
    let mut mouse = desk();
    mouse.core.mouse_last = true;
    mouse.pointer = away;
    mouse.frames(60);
    assert_eq!(mouse.pointer, away);
    let mut free = desk();
    free.axis(Axis::L2, 1.0).axis(Axis::LeftY, -0.7).frames(40).axis(Axis::LeftY, 0.0).axis(Axis::L2, 0.0).frame();
    let put = free.pointer;
    assert!(put.y > at(0).y + 20.0);
    free.frames(60);
    assert_eq!(free.pointer, put);
    let mut end = desk();
    end.show(Place::End);
    end.pointer = away;
    end.frames(60);
    assert_eq!(end.pointer, away);
}

#[test]
fn held_on_something_a_moves_it_freely() {
    let mut d = desk();
    d.hold(Button::South).frames(10).axis(Axis::LeftX, 0.6).frames(12);
    let there = d.pointer;
    assert!(there.x > at(0).x + 5.0 && on(&d) == Some(0), "a slider under the hand follows the stick: {there}");
    // Let go with the stick still out: the hand stays, until it's pushed again.
    d.free(Button::South).frame();
    assert_eq!(d.did(), [Did::Down, Did::Up]);
    d.frames(60);
    assert_eq!(on(&d), Some(0));
    d.axis(Axis::LeftX, 0.0).frame();
    flick(&mut d, 1.0, 0.0);
    d.frames(30);
    assert_eq!(on(&d), Some(1));
    // A tap with the next flick already under way: both count, and the click doesn't slip.
    let mut d = desk();
    d.hold(Button::South).frames(3).axis(Axis::LeftX, 1.0).frames(3);
    assert_eq!(d.pointer, at(0));
    d.free(Button::South).frames(5).axis(Axis::LeftX, 0.0).frames(30);
    assert_eq!((d.did(), on(&d)), (vec![Did::Down, Did::Up], Some(1)));
}

/// A list of rows in a frame with a button above and one below it, as the game scrolls one: so many
/// pixels a notch, taking effect in the frame after or the one after that.
struct List { rows: usize, notch: f32, late: usize, by: f32, coming: Vec<f32>, wheel: f32 }
const FRAME: Rect = Rect { x: 600.0, y: 200.0, w: 700.0, h: 600.0 };
impl List {
    fn new(rows: usize, notch: f32, late: usize) -> Self { Self { rows, notch, late, by: 0.0, coming: vec![0.0; late], wheel: 0.0 } }
    fn row(&self, i: usize) -> Rect { Rect::new(FRAME.x + 20.0, FRAME.y + 10.0 + 110.0 * i as f32 - self.by, 660.0, 100.0) }
    fn show(&mut self, d: &mut Desk) {
        self.coming.push(d.wheel - self.wheel);
        self.wheel = d.wheel;
        let room = (10.0 + 110.0 * self.rows as f32 - FRAME.h).max(0.0);
        self.by = (self.by - self.coming.remove(0) * self.notch).clamp(0.0, room);
        let above = Rect::new(600.0, 60.0, 200.0, 80.0);
        let below = Rect::new(800.0, 900.0, 300.0, 100.0);
        // (Twice, as in the game: the numbers are given as a frame's buttons are taken.)
        let (mut out, mut away) = (Vec::new(), Vec::new());
        targets::turn(true, SIZE, &mut out, &mut away);
        for (r, name) in [(above, "Back"), (below, "Ok")] { targets::drawn(r, r, None, name); }
        for i in 0..self.rows {
            let r = self.row(i);
            let shown = r.intersect(FRAME).unwrap_or(Rect::new(r.x, FRAME.y, 0.0, 0.0));
            targets::drawn(shown, r, Some(FRAME), "Row");
        }
        targets::turn(true, SIZE, &mut d.core.targets, &mut d.core.away);
    }
    fn under(&self, p: Vec2) -> Option<usize> { if FRAME.contains(p) { (0..self.rows).find(|i| self.row(*i).contains(p)) } else { None } }
    fn run(&mut self, d: &mut Desk, frames: usize) { for _ in 0..frames { self.show(d); d.frame(); } }
}

#[test]
fn a_long_list_scrolls_along_under_the_hand() {
    for (notch, late) in [(40.0, 0), (75.0, 1), (150.0, 0), (150.0, 1), (300.0, 0), (300.0, 1)] {
        let (mut d, mut l) = (Desk::new(Place::Front), List::new(30, notch, late));
        d.pointer = l.row(0).center();
        l.run(&mut d, 40);
        // Row by row, flick by flick, to the last one: every time all of the row shows.
        for i in 1..30 {
            d.axis(Axis::LeftY, -1.0);
            l.run(&mut d, 4);
            d.axis(Axis::LeftY, 0.0);
            l.run(&mut d, 45);
            assert_eq!(l.under(d.pointer), Some(i), "{notch} a notch, {late} late");
            let r = l.row(i);
            assert!(r.y >= FRAME.y - 1.0 && r.bottom() <= FRAME.bottom() + 1.0, "{notch} {late}: row {i} is cut off, {r:?}");
        }
        // Past the last row the button under the list, and all the way back up.
        d.axis(Axis::LeftY, -1.0);
        l.run(&mut d, 4);
        d.axis(Axis::LeftY, 0.0);
        l.run(&mut d, 45);
        assert_eq!(on(&d).map(|i| d.core.targets[i].rect.y), Some(900.0));
        d.hold(Button::Up);
        l.run(&mut d, 400);
        d.free(Button::Up);
        l.run(&mut d, 60);
        assert_eq!(on(&d).map(|i| d.core.targets[i].rect.y), Some(60.0), "{notch} {late}");
        assert_eq!(l.by, 0.0);
        assert_eq!(d.did(), []);
    }
}

#[test]
fn a_press_while_the_list_scrolls_waits_for_its_row() {
    for (notch, late) in [(75.0, 0), (150.0, 1), (300.0, 1)] {
        for wait in 0..30 {
            let (mut d, mut l) = (Desk::new(Place::Front), List::new(20, notch, late));
            d.pointer = l.row(4).center();
            l.run(&mut d, 40);
            d.axis(Axis::LeftY, -1.0);
            l.run(&mut d, 2);
            d.axis(Axis::LeftY, 0.0);
            l.run(&mut d, wait);
            let was = d.did();
            assert_eq!(was, []);
            d.hold(Button::South);
            let mut hit = None;
            for n in 0..60 {
                l.show(&mut d);
                d.frame();
                if n == 2 { d.free(Button::South); }
                if d.did().contains(&Did::Down) { assert_eq!(hit, None); l.show(&mut d); hit = Some(l.under(d.pointer)); }
            }
            assert_eq!(hit, Some(Some(5)), "{notch} a notch, {late} late, {wait} frames in");
        }
    }
}

#[test]
fn a_list_that_does_not_scroll_is_left() {
    let (mut d, mut l) = (Desk::new(Place::Front), List::new(20, 0.0, 0));
    d.pointer = l.row(4).center();
    l.run(&mut d, 40);
    d.hold(Button::Down);
    l.run(&mut d, 4);
    d.free(Button::Down);
    l.run(&mut d, 60);
    assert_eq!(on(&d).map(|i| d.core.targets[i].rect.y), Some(900.0), "the button under it");
    d.tap(Button::South);
    assert_eq!(d.did.len(), 0);
}

#[test]
fn whatever_is_pushed_every_press_lands_on_a_button() {
    use Button::*;
    for seed in 1..=60u32 {
        let mut n = seed * 131;
        let mut roll = |k: usize| { n = n.wrapping_mul(1103515245).wrapping_add(12345); (n >> 16) as usize % k };
        let (mut d, mut l) = (Desk::new(Place::Front), List::new(5 + roll(40), [40.0, 75.0, 150.0, 300.0][roll(4)], roll(2)));
        d.pointer = l.row(0).center();
        l.run(&mut d, 40);
        let (mut down, mut presses, mut dragged) = (false, 0, false);
        for _ in 0..3000 {
            match roll(10) {
                0 | 1 => { d.axis([Axis::LeftX, Axis::LeftY][roll(2)], roll(201) as f32 / 100.0 - 1.0); }
                2 => { d.axis(Axis::LeftX, 0.0).axis(Axis::LeftY, 0.0); }
                3 => { d.hold([Up, Down, Left, Right][roll(4)]); }
                4 | 5 => { d.free([Up, Down, Left, Right][roll(4)]); }
                6 => { d.hold(South); }
                7 | 8 => { d.free(South); }
                _ => {}
            }
            d.dt = if roll(100) == 0 { 0.3 } else { 1.0 / [30.0, 60.0, 144.0][seed as usize % 3] };
            l.show(&mut d);
            dragged &= on(&d).is_none();
            d.frame();
            for what in d.did() {
                match what {
                    // (Where it is as the game hears it. With A held it's a drag, which may end anywhere.)
                    Did::Down => { assert!(!down && (dragged || on(&d).is_some()), "seed {seed}: {}", d.pointer); (down, presses) = (true, presses + 1); }
                    Did::Up => { assert!(down); (down, dragged) = (false, on(&d).is_none()); }
                    other => panic!("seed {seed}: {other:?}"),
                }
            }
        }
        assert!(presses > 50, "seed {seed}: {presses}");
    }
}

/// What the screen shows, as the controller has it a frame later.
fn shown(draw: impl Fn()) -> Vec<Target> {
    let (mut out, mut away) = (Vec::new(), Vec::new());
    targets::turn(true, SIZE, &mut out, &mut away);
    draw();
    targets::turn(true, SIZE, &mut out, &mut away);
    out
}

#[test]
fn a_popup_or_an_open_dropdown_has_the_hand_to_itself() {
    let (yes, no, under) = (Rect::new(1000.0, 700.0, 300.0, 100.0), Rect::new(600.0, 700.0, 300.0, 100.0), Rect::new(1000.0, 850.0, 300.0, 100.0));
    let popup = shown(|| {
        targets::seen(under, under, "Shop/Tile");
        targets::drawn(under, under, None, "Upgrade");
        targets::curtain();
        for (r, name) in [(yes, "ConfirmButton"), (no, "CancelButton")] { targets::drawn(r, r, None, name); }
    });
    assert_eq!(popup.iter().map(|t| t.rect).collect::<Vec<_>>(), [yes, no]);
    // In a match too: a flick is one button, and the first one goes to the nearest.
    let mut d = Desk::new(Place::Match);
    (d.board.view.modal, d.core.targets, d.pointer) = (true, popup, vec2(1700.0, 500.0));
    d.frames(40);
    assert!(yes.contains(d.pointer), "{}", d.pointer);
    flick(&mut d, -1.0, 0.0);
    d.frames(30);
    assert!(no.contains(d.pointer), "{}", d.pointer);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    assert_eq!(d.tap(Button::R1), [], "no pages to turn");
    // The rows under a dropdown's list take no click while it's open.
    let options = [0.0, 70.0, 140.0].map(|y| Rect::new(900.0, 300.0 + y, 300.0, 70.0));
    let row = Rect::new(1220.0, 370.0, 90.0, 70.0);
    let open = shown(|| {
        targets::drawn(row, row, None, "HitBox");
        for (i, r) in options.into_iter().enumerate() { targets::drawn(r, r, None, &format!("Option{i}")); }
        targets::seen(row, row, "Rows/HitBox");
    });
    assert_eq!(open.iter().map(|t| t.rect).collect::<Vec<_>>(), options);
    assert_eq!(shown(|| targets::drawn(row, row, None, "Options")).len(), 1, "a button that's only called that");
}

/// Popups dim the screen behind them. Each says that nothing behind takes a click now, or is no popup.
#[test]
fn everything_that_dims_the_screen_is_a_curtain() {
    const NO_POPUP: [(&str, usize); 2] = [("mod_editor.rs", 1), ("startup.rs", 0)];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = 0;
    for file in std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "rs")) {
        let name = file.file_name().to_string_lossy().into_owned();
        let text: String = std::fs::read_to_string(file.path()).unwrap().replace("0.0", "0.").split_whitespace().collect();
        let dims = text.matches("draw_rectangle(0.,0.,screen_width(),screen_height(),").count();
        let backdrops = NO_POPUP.iter().find(|n| n.0 == name).map_or(0, |n| n.1);
        let curtains = text.matches("crate::controller::curtain();").count();
        assert!(curtains >= dims.saturating_sub(backdrops), "{name}: a popup that dims the screen calls crate::controller::curtain() before it draws or asks for its buttons, so a controller's hand stays on them");
        seen += dims;
    }
    assert!(seen >= 15, "the search still finds them: {seen}");
}

#[test]
fn no_row_of_a_list_is_skipped() {
    // As in Settings > Advanced: a switch, a dropdown and a slider's handle, each at its own place.
    let frame = Rect::new(600.0, 200.0, 1060.0, 700.0);
    let rows = [(880.0, 120.0), (640.0, 380.0), (625.0, 60.0), (880.0, 120.0), (30.0, 60.0), (880.0, 120.0)].iter().enumerate()
        .map(|(i, (x, w))| Rect::new(frame.x + x, 220.0 + 110.0 * i as f32, *w, 75.0)).collect::<Vec<_>>();
    let section = Rect::new(200.0, 400.0, 300.0, 80.0);
    let mut d = Desk::new(Place::Front);
    d.core.targets = shown(|| { targets::drawn(section, section, None, "Section"); for r in &rows { targets::drawn(*r, *r, Some(frame), "Row"); } });
    d.pointer = rows[0].center();
    d.frames(40);
    for (y, order) in [(-1.0, vec![1, 2, 3, 4, 5]), (1.0, vec![4, 3, 2, 1, 0])] {
        for i in order { flick(&mut d, 0.0, y); d.frames(30); assert_eq!(on(&d), Some(i + 1), "row {i}, going {y}"); }
    }
    // Right of a row's only control there's nothing; left is the way out of the list.
    for _ in 0..2 { flick(&mut d, 0.0, -1.0); d.frames(30); }
    flick(&mut d, 1.0, 0.0);
    d.frames(30);
    assert_eq!(on(&d), Some(3));
    flick(&mut d, -1.0, 0.0);
    d.frames(30);
    assert_eq!(on(&d), Some(0));
}

/// From every button to every other, on pages of every kind: a grid with uneven rows, a list of rows with one to four
/// things in them that goes on out of sight, a card with buttons on it, and buttons strewn round the edge.
#[test]
fn there_is_a_way_from_every_button_to_every_other() {
    let mut n = 11u32;
    let mut roll = |k: usize| { n = n.wrapping_mul(1103515245).wrapping_add(12345); (n >> 16) as usize % k };
    let (mut pages, mut bad) = (0, Vec::new());
    for page in 0..600 {
        let mut all: Vec<(Rect, Option<Rect>)> = Vec::new();
        let fits = |all: &[(Rect, Option<Rect>)], r: Rect| all.iter().all(|(o, _)| !o.overlaps(&Rect::new(r.x - 6.0, r.y - 6.0, r.w + 12.0, r.h + 12.0)));
        match page % 3 {
            0 => for y in 0..2 + roll(3) {
                let (columns, w) = (1 + roll(5), 120.0 + roll(120) as f32);
                for x in 0..columns { all.push((Rect::new(960.0 + (x as f32 - columns as f32 / 2.0) * (w + 40.0), 220.0 + 210.0 * y as f32, w, 100.0 + roll(80) as f32), None)); }
            },
            1 => {
                let list = Rect::new(500.0, 200.0, 900.0, 600.0);
                for y in 0..3 + roll(25) {
                    let mut x = 500.0 + roll(500) as f32;
                    for _ in 0..1 + roll(4) {
                        let w = 40.0 + roll(260) as f32;
                        if x + w > 1400.0 { break; }
                        all.push((Rect::new(x, 215.0 + 95.0 * y as f32, w, 40.0 + roll(40) as f32), Some(list)));
                        x += w + 10.0 + roll(200) as f32;
                    }
                }
            }
            _ => for i in 0..4 {
                let card = Rect::new(300.0 + 340.0 * i as f32, 260.0, 300.0, 380.0);
                all.push((card, None));
                for k in 0..roll(3) { all.push((Rect::new(card.x + 20.0 + 140.0 * k as f32, card.y + 290.0, 110.0, 60.0), None)); }
            },
        }
        for _ in 0..roll(9) {
            let r = [Rect::new(20.0 + roll(1700) as f32, 40.0, 130.0, 110.0), Rect::new(20.0 + roll(1700) as f32, 930.0, 150.0, 110.0), Rect::new(20.0, 200.0 + roll(600) as f32, 120.0, 90.0), Rect::new(1770.0, 200.0 + roll(600) as f32, 120.0, 90.0)][roll(4)];
            if fits(&all, r) { all.push((r, None)); }
        }
        let mut d = Desk::new(Place::Front);
        let draw = || for (i, (r, list)) in all.iter().enumerate() { targets::drawn(list.map_or(*r, |l| r.intersect(l).unwrap_or(Rect::new(r.x, l.y, 0.0, 0.0))), *r, *list, &format!("Node{i}")); };
        let (mut out, mut away) = (Vec::new(), Vec::new());
        targets::turn(true, SIZE, &mut out, &mut away);
        draw();
        targets::turn(true, SIZE, &mut d.core.targets, &mut d.core.away);
        pages += 1;
        for from in 0..d.core.targets.len() + d.core.away.len() {
            for lost in d.core.out_of_reach(from) { bad.push((page, d.core.targets.iter().chain(&d.core.away).nth(from).unwrap().whole, lost.whole)); }
        }
    }
    let on: std::collections::BTreeSet<_> = bad.iter().map(|b| b.0).collect();
    assert!(bad.is_empty(), "{} of {pages} pages, {on:?}\n{:#?}", on.len(), &bad[..bad.len().min(4)]);
}

#[test]
fn back_the_way_it_came_is_the_same_button() {
    // Three buttons, one wide one under them: up again goes to the one it came from. (Three that stand closer in a column: always the next.)
    let mut d = Desk::new(Place::Front);
    d.core.targets = [0.0, 400.0, 800.0].map(|x| Rect::new(400.0 + x, 300.0, 200.0, 100.0)).into_iter().chain([Rect::new(500.0, 500.0, 900.0, 100.0)]).map(|r| Target::new(r, false)).collect();
    d.pointer = vec2(1300.0, 350.0);
    d.frames(30);
    for (x, y, to) in [(0.0, -1.0, 3), (0.0, 1.0, 2), (-1.0, 0.0, 1), (1.0, 0.0, 2), (0.0, -1.0, 3), (0.0, 1.0, 2)] { flick(&mut d, x, y); d.frames(30); assert_eq!(on(&d), Some(to)); }
    d.core.targets = [500.0, 700.0, 600.0].map(|y| Target::new(Rect::new(400.0, y, 200.0, 60.0), false)).to_vec();
    d.pointer = vec2(500.0, 530.0);
    d.core.targets.truncate(2);
    flick(&mut d, 0.0, -1.0);
    d.frames(30);
    assert_eq!(on(&d), Some(1));
    d.core.targets.push(Target::new(Rect::new(400.0, 600.0, 200.0, 60.0), false));
    flick(&mut d, 0.0, 1.0);
    d.frames(30);
    assert_eq!(on(&d), Some(2), "one that has come between isn't skipped");
}

#[test]
fn a_screen_that_comes_back_has_the_hand_where_it_was() {
    let page = |name: &'static str, n: usize| shown(move || for i in 0..n { let r = Rect::new(200.0 + 250.0 * (i % 6) as f32, 200.0 + 250.0 * (i / 6) as f32, 200.0, 200.0); targets::drawn(r, r, None, &format!("{name}{i}")); });
    let (home, heroes, popup) = (page("Home", 12), page("Hero", 9), page("Yes", 2));
    let mut d = Desk::new(Place::Front);
    (d.core.targets, d.pointer) = (home.clone(), home[0].rect.center());
    d.frames(40);
    for _ in 0..4 { flick(&mut d, 1.0, 0.0); d.frames(25); }
    assert_eq!((on(&d), d.tap(Button::South)), (Some(4), vec![Did::Down, Did::Up]));
    // Another page, a popup over it, and back again, step by step.
    d.core.targets = heroes.clone();
    d.frames(40);
    flick(&mut d, -1.0, 0.0);
    flick(&mut d, 0.0, -1.0);
    d.frames(40);
    let hero = on(&d);
    assert_ne!(hero, Some(4));
    d.tap(Button::South);
    d.core.targets = popup;
    d.frames(60);
    d.tap(Button::East);
    d.core.targets = heroes;
    d.frames(60);
    assert_eq!(on(&d), hero);
    d.core.targets = home.clone();
    d.frames(60);
    assert_eq!(on(&d), Some(4));
    // Whoever moves it first has it.
    d.core.targets = page("Other", 8);
    d.frames(60);
    d.core.targets = home;
    d.frames(4);
    flick(&mut d, 0.0, -1.0);
    d.frames(60);
    assert_eq!(on(&d), Some(10));
}
