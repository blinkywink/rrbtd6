//! The match's controls against a made-up match (tests.rs `Board`).
use super::core::Place;
use super::pad::{Axis, Button, Event};
use super::play::{SELL_HOLD, towards};
use super::tests::{Desk, Did, SHOP, SIZE, TICK};
use macroquad::math::{Rect, Vec2, vec2};
use macroquad::prelude::KeyCode;

fn ask(a: &str) -> Did { Did::Ask(a.into()) }
fn take(a: &str) -> Did { Did::Take(a.into()) }

/// Towers 0, 1 and 2 in a row, 3 above 1.
fn row() -> Desk {
    let mut d = Desk::new(Place::Match);
    d.board.towers = vec![(0, vec2(400.0, 600.0)), (1, vec2(700.0, 600.0)), (2, vec2(1000.0, 600.0)), (3, vec2(720.0, 300.0))];
    d.pointer = vec2(420.0, 610.0);
    d
}

/// One push of the right stick and back, long enough for the click it makes.
fn flick(d: &mut Desk, x: f32, y: f32) -> Option<u64> {
    d.right(x, y).frames(3).right(0.0, 0.0).frames(6);
    d.board.view.selected
}

#[test]
fn the_right_stick_hops_from_tower_to_tower() {
    let mut d = row();
    d.board.view.selected = Some(0);
    d.frame();
    assert_eq!(flick(&mut d, 1.0, 0.1), Some(1));
    assert_eq!(d.pointer, vec2(700.0, 600.0), "the cursor comes along");
    assert_eq!(flick(&mut d, 0.0, 1.0), Some(3), "up is up");
    assert_eq!(flick(&mut d, 0.0, 1.0), Some(3), "nothing further up: it stays, and stays selected");
    assert_eq!(flick(&mut d, 0.1, -1.0), Some(1));
    assert_eq!(flick(&mut d, 1.0, 0.0), Some(2));
    // Held, it keeps going, one tower at a time.
    d.right(-1.0, 0.0).frames(3);
    assert_eq!(d.board.view.selected, Some(1));
    d.frames(60);
    assert_eq!(d.board.view.selected, Some(0));
    assert!(d.board.hud_clicks.is_empty());
}

#[test]
fn a_hop_never_clicks_the_panel_that_lies_over_a_tower() {
    let mut d = row();
    d.board.panel = Some(Rect::new(900.0, 400.0, 300.0, 500.0));
    d.board.view.selected = Some(1);
    d.pointer = vec2(700.0, 600.0);
    d.frame();
    assert_eq!(flick(&mut d, 1.0, 0.0), Some(2), "closed the panel first");
    assert_eq!(d.board.hud_clicks, Vec::<Vec2>::new());
    // Something else lies there and doesn't go away: no click at all.
    let mut d = row();
    d.board.towers[2].1 = vec2(SHOP + 50.0, 600.0);
    d.board.view.selected = Some(1);
    d.frame();
    d.did();
    assert_eq!(flick(&mut d, 1.0, 0.0), None);
    d.frames(60);
    assert!(!d.did().contains(&Did::Down));
}

#[test]
fn hopping_needs_a_real_push_and_the_directions_make_sense() {
    let mut d = row();
    assert_eq!(flick(&mut d, 0.4, 0.0), None);
    let towers: Vec<_> = super::play::Field::towers(&d.board);
    let to = |from: Vec2, way: Vec2| towards(&towers, from, None, way).map(|t| t.id);
    assert_eq!(to(vec2(700.0, 450.0), vec2(0.0, 1.0)), Some(1));
    assert_eq!(to(vec2(700.0, 450.0), vec2(0.0, -1.0)), Some(3));
    assert_eq!(to(vec2(100.0, 600.0), vec2(1.0, 0.0)), Some(0), "the near one, not the far one");
    assert_eq!(to(vec2(100.0, 600.0), vec2(-1.0, 0.0)), None);
    assert_eq!(to(vec2(700.0, 900.0), vec2(1.0, 0.0)), Some(2), "straight above is not to the right");
}

#[test]
fn lb_walks_outward_from_the_cursor() {
    let mut d = row();
    let mut seen = Vec::new();
    for _ in 0..5 { d.tap(Button::L1); d.frames(4); seen.push(d.board.view.selected.unwrap()); }
    assert_eq!(seen, [0, 1, 3, 2, 0], "nearest first, all of them, and round again");
    // Moving starts over from the cursor.
    d.axis(Axis::LeftX, 1.0).frames(40).axis(Axis::LeftX, 0.0).frame();
    d.pointer = vec2(1010.0, 610.0);
    d.tap(Button::L1);
    d.frames(4);
    assert_eq!(d.board.view.selected, Some(2));
}

#[test]
fn the_dpad_upgrades_what_is_selected_and_hops_without_selecting() {
    let mut d = row();
    d.pointer = vec2(400.0, 600.0);
    assert_eq!((d.tap(Button::Right), d.pointer, d.board.view.selected), (vec![], vec2(700.0, 600.0), None), "pressing twice can't buy anything");
    assert_eq!(d.tap(Button::Right), []);
    d.board.view.selected = Some(2);
    assert_eq!([Button::Up, Button::Right, Button::Down, Button::Left].map(|b| d.tap(b)), [[ask("upgrade1")], [ask("upgrade2")], [ask("upgrade3")], [ask("targeting")]]);
    d.axis(Axis::L2, 1.0);
    assert_eq!(d.tap(Button::Left), [ask("reverse_targeting"), ask("targeting")]);
    // Held, an upgrade is bought once.
    d.axis(Axis::L2, 0.0).hold(Button::Up).frames(120);
    assert_eq!(d.did(), [ask("upgrade1")]);
}

#[test]
fn y_sells_only_when_held() {
    let hold = |seconds: f64| {
        let mut d = row();
        d.board.view.selected = Some(1);
        d.hold(Button::North).frames((seconds * 60.0) as usize).free(Button::North).frames(60);
        (d.did(), d.board.towers.len())
    };
    assert_eq!(hold(0.05), (vec![ask("special")], 4));
    assert_eq!(hold(0.35), (vec![], 4), "let go halfway: neither");
    assert_eq!(hold(SELL_HOLD + 0.1), (vec![ask("sell")], 3));
    assert_eq!(hold(5.0), (vec![ask("sell")], 3), "one tower, however long");
    // Another tower on the way starts over: nothing is sold.
    let mut d = row();
    d.board.view.selected = Some(1);
    d.hold(Button::North).frames(20);
    d.board.view.selected = Some(2);
    d.frames(60);
    assert_eq!(d.did(), []);
    // Unplugged halfway: nothing is sold.
    d.free(Button::North).frame().hold(Button::North).frames(20).send(Event::Disconnected { pad: 0 }).frames(60);
    assert_eq!(d.did(), [Did::Pause]);
}

#[test]
fn the_wheel_takes_the_tower_aimed_at() {
    let mut d = row();
    d.hold(Button::R1).frame().right(1.0, 0.0).frames(3);
    assert!(d.core.match_play.wheel.is_some());
    d.right(0.0, 0.0).frames(10).free(Button::R1).frames(2);
    assert_eq!(d.did(), [take("Primary2")], "to the right is the third of eight; the aim stays when the stick is let go");
    // Down is Magic; A takes too, and RB may still be held.
    d.tap(Button::East);
    d.hold(Button::R1).frame().hold(Button::Down).frame().free(Button::Down).right(0.0, 1.0).frames(3).hold(Button::South).frame().free(Button::South).right(0.0, 0.0).frames(30);
    assert_eq!(d.did(), [take("Magic0")]);
    assert!(d.core.match_play.wheel.is_none());
    d.free(Button::R1).frames(5);
    assert_eq!(d.did(), []);
    assert_eq!(d.board.view.placing.as_deref(), Some("Magic0"));
}

#[test]
fn the_wheel_can_be_closed_and_never_takes_what_costs_too_much() {
    let mut d = row();
    d.hold(Button::R1).frame().right(1.0, 0.0).frame().hold(Button::East).frame().free(Button::East).free(Button::R1).right(0.0, 0.0).frames(5);
    assert_eq!(d.did(), [], "B closes it, and is not also Escape");
    d.board.cash = 250.0;
    d.hold(Button::R1).frame().right(1.0, 0.0).frame().free(Button::R1).right(0.0, 0.0).frames(5);
    assert_eq!(d.did(), []);
    // Held without aiming, then let go: nothing.
    d.hold(Button::R1).frames(60).free(Button::R1).frames(5);
    assert_eq!(d.did(), []);
    // More than eight: the same direction again turns the page. LB is the hero.
    d.board.cash = 5000.0;
    d.hold(Button::R1).frame().hold(Button::Up).frame().free(Button::Up).right(0.0, 1.0).frame().free(Button::R1).right(0.0, 0.0).frames(5);
    assert_eq!(d.did(), [take("Primary8")]);
    d.tap(Button::East);
    d.hold(Button::R1).frame().hold(Button::L1).frame().free(Button::L1).free(Button::R1).frames(5);
    assert_eq!(d.did(), [take("Hero")]);
}

#[test]
fn a_tap_on_the_wheels_button_takes_the_last_tower_again() {
    let mut d = row();
    assert_eq!(d.tap(Button::R1), [], "nothing yet");
    // Bought with the mouse or a hotkey: it counts too.
    d.board.view.placing = Some("Primary3".into());
    d.frame();
    d.board.view.placing = None;
    assert_eq!(d.tap(Button::R1), [take("Primary3")]);
}

#[test]
fn a_tower_taken_over_the_shop_starts_on_the_map() {
    let mut d = row();
    d.pointer = vec2(SHOP + 100.0, 200.0);
    d.hold(Button::R1).frame().right(1.0, 0.0).frame().free(Button::R1).right(0.0, 0.0).frames(3);
    assert!(d.pointer.x < SHOP);
}

#[test]
fn a_tower_let_go_where_it_does_not_fit_moves_to_where_it_does() {
    let mut d = row();
    d.board.view.placing = Some("Primary0".into());
    d.board.blocked = vec![Rect::new(600.0, 420.0, 300.0, 120.0)];
    d.pointer = vec2(640.0, 520.0);
    let (at, blocked) = (d.pointer, d.board.blocked[0]);
    d.axis(Axis::LeftX, 0.3).frames(4).axis(Axis::LeftX, 0.0).frames(30);
    assert!(!blocked.contains(d.pointer) && d.pointer.distance(at) < 48.0, "{}", d.pointer);
    d.tap(Button::South);
    assert_eq!(d.board.towers.len(), 5);
    // Off: it stays where it was put. Too far from anywhere: it stays too.
    for (pull, tall) in [(false, 120.0), (true, 900.0)] {
        let mut d = row();
        d.settings.pull = pull;
        d.board.view.placing = Some("Primary0".into());
        d.board.blocked = vec![Rect::new(0.0, 500.0 - tall / 2.0, 1600.0, tall)];
        d.pointer = vec2(640.0, 510.0);
        d.axis(Axis::LeftX, 0.3).frames(4).axis(Axis::LeftX, 0.0).frame();
        let at = d.pointer;
        d.frames(30);
        assert_eq!(d.pointer, at);
    }
}

#[test]
fn a_press_where_it_does_not_fit_never_leaves_the_tower_lying_there() {
    let mut d = row();
    d.board.view.placing = Some("Primary0".into());
    d.board.blocked = vec![Rect::new(600.0, 420.0, 300.0, 120.0)];
    d.pointer = vec2(640.0, 440.0);
    assert_eq!(d.tap(Button::South), []);
    d.frames(30);
    assert!(!d.board.blocked[0].contains(d.pointer), "it moved to where it fits");
    // Dragged there with A held, and let go.
    d.pointer = vec2(580.0, 440.0);
    d.hold(Button::South).frame().axis(Axis::LeftX, 1.0).frames(3).axis(Axis::LeftX, 0.0).free(Button::South).frame();
    assert_eq!(d.did(), [Did::Down, Did::Dropped]);
    assert_eq!((d.board.left_lying, d.board.towers.len()), (0, 4));
    d.frames(30).tap(Button::South);
    assert_eq!(d.board.towers.len(), 5);
}

#[test]
fn with_something_in_hand_the_right_stick_and_dpad_are_fine() {
    let mut d = row();
    d.settings.pull = false;
    d.board.view.aiming = true;
    d.pointer = vec2(200.0, 200.0);
    let at = d.pointer;
    d.tap(Button::Right);
    assert_eq!(d.pointer, at + vec2(SIZE.y / 450.0, 0.0));
    let run = |axis| { let mut d = row(); d.board.view.aiming = true; d.pointer = vec2(100.0, 200.0); d.frame().axis(axis, 1.0).frames(20); d.pointer.x - 100.0 };
    let (coarse, fine) = (run(Axis::LeftX), run(Axis::RightX));
    assert!((fine / coarse - 0.25).abs() < 0.02, "{fine} {coarse}");
}

#[test]
fn lock_and_drop_takes_one_press() {
    let mut d = row();
    d.board.lock_drop = true;
    d.board.view.placing = Some("Primary0".into());
    d.pointer = vec2(500.0, 200.0);
    // The stick is still moving as A is pressed: the clicks land where they were meant.
    d.hold(Button::South).frame().free(Button::South).axis(Axis::LeftX, 1.0).frames(3).axis(Axis::LeftX, 0.0).frames(10);
    assert_eq!(d.board.towers.last().map(|t| t.1), Some(vec2(500.0, 200.0)));
    assert_eq!((d.board.view.placing.as_ref(), d.board.hud_clicks.len()), (None, 0));
    // Where it doesn't fit: no click, it only moves over.
    d.did();
    d.board.view.placing = Some("Primary0".into());
    d.pointer = vec2(505.0, 200.0);
    d.tap(Button::South);
    assert_eq!((d.did(), d.board.towers.len()), (vec![], 5));
    // Unplugged between the clicks: nothing is placed.
    d.pointer = vec2(200.0, 200.0);
    d.hold(Button::South).frames(2).send(Event::Disconnected { pad: 0 }).frames(20);
    assert_eq!(d.board.towers.len(), 5);
    assert!(d.pointer.distance(TICK) > 1.0);
}

#[test]
fn unplugging_never_drops_the_tower_in_hand() {
    let mut d = row();
    d.pointer = vec2(200.0, 200.0);
    d.board.view.placing = Some("Primary0".into());
    d.hold(Button::South).axis(Axis::LeftX, 1.0).frames(5).send(Event::Disconnected { pad: 0 }).frames(30);
    assert_eq!((d.board.towers.len(), d.board.view.placing.as_deref()), (4, Some("Primary0")));
    // In the middle of the wheel: it closes and takes nothing.
    let mut d = row();
    d.hold(Button::R1).frame().right(1.0, 0.0).frame().send(Event::Disconnected { pad: 0 }).frames(5);
    assert_eq!((d.did(), d.core.match_play.wheel), (vec![Did::Pause], None));
    d.send(Event::Connected { pad: 0 }).frames(30);
    assert_eq!(d.did(), []);
}

#[test]
fn rt_makes_every_button_an_ability() {
    let mut d = row();
    d.board.view.selected = Some(1);
    d.axis(Axis::R2, 1.0).frame();
    use Button::*;
    let all = [South, East, West, North, Up, Right, Down, Left, L1, R1, L3, R3].map(|b| d.tap(b));
    for (i, did) in all.into_iter().enumerate() { assert_eq!(did, [ask(&format!("ability{}", i + 1))]); }
    assert_eq!((d.board.view.selected, d.board.towers.len(), d.core.match_play.wheel), (Some(1), 4, None), "nothing sold, bought or closed");
    // An ability that needs a target: A is the click, RT held or not.
    d.board.view.aiming = true;
    assert_eq!(d.tap(South), [Did::Down, Did::Up]);
    // Let go with Y still down: that's no sell.
    d.did();
    d.hold(North).frames(5).axis(Axis::R2, 0.0).frames(90);
    assert_eq!(d.did(), [ask("ability4")]);
}

#[test]
fn x_plays_and_b_puts_back() {
    let mut d = row();
    assert_eq!(d.tap(Button::West), [ask("play")]);
    assert_eq!(d.tap(Button::East), [], "nothing to cancel: a match is never paused by B");
    d.board.view.placing = Some("Primary0".into());
    assert_eq!(d.tap(Button::East), [Did::KeyDown(KeyCode::Escape), Did::KeyUp(KeyCode::Escape)]);
    assert_eq!(d.board.view.placing, None);
    d.board.view.placing = Some("Primary0".into());
    assert_eq!(d.tap(Button::L1).len(), 2, "LB too");
    assert_eq!((d.board.view.placing.as_ref(), d.board.view.selected), (None, None));
}

#[test]
fn a_popup_takes_the_buttons_back() {
    let mut d = row();
    d.hold(Button::R1).frame();
    d.board.view.modal = true;
    d.frame().free(Button::R1).frame();
    assert_eq!((d.did(), d.core.match_play.wheel), (vec![], None));
    d.board.view.selected = Some(1);
    for b in [Button::Up, Button::Left, Button::North, Button::West, Button::R1, Button::L1] { assert_eq!(d.tap(b), [], "{b:?}"); }
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
}

#[test]
fn over_the_hud_the_right_stick_scrolls() {
    let mut d = row();
    d.pointer = vec2(SHOP + 100.0, 500.0);
    d.frame().right(0.0, -1.0).frames(60);
    assert!(d.wheel < -10.0);
    assert_eq!((d.did(), d.board.view.selected), (vec![], None));
}
