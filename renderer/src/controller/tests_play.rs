//! The match's controls against a made-up match (tests.rs `Board`).
use super::core::Place;
use super::pad::{Axis, Button, Event};
use super::play::{SELL_HOLD, towards};
use super::tests::{BAR, Desk, Did, POWERS, SELL, SHOP, TICK, TILE};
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
    let to = |from: Vec2, way: Vec2| towards(&towers, from, way).map(|t| t.id);
    assert_eq!(to(vec2(700.0, 450.0), vec2(0.0, 1.0)), Some(1));
    assert_eq!(to(vec2(700.0, 450.0), vec2(0.0, -1.0)), Some(3));
    assert_eq!(to(vec2(100.0, 600.0), vec2(1.0, 0.0)), Some(0), "the near one, not the far one");
    assert_eq!(to(vec2(100.0, 600.0), vec2(-1.0, 0.0)), None);
    assert_eq!(to(vec2(700.0, 900.0), vec2(1.0, 0.0)), Some(2), "straight above is not to the right");
}

#[test]
fn the_dpad_buys_for_the_selected_tower_and_does_nothing_else() {
    let mut d = row();
    let at = d.pointer;
    for b in [Button::Up, Button::Right, Button::Down, Button::Left] { assert_eq!(d.tap(b), []); }
    assert_eq!((d.pointer, d.board.view.selected), (at, None), "nothing selected: nothing moves, nothing is bought");
    d.board.view.selected = Some(2);
    assert_eq!([Button::Up, Button::Right, Button::Down, Button::Left].map(|b| d.tap(b)), [[ask("upgrade1")], [ask("upgrade2")], [ask("upgrade3")], [ask("targeting")]]);
    d.hold(Button::Up).frames(120);
    assert_eq!(d.did(), [ask("upgrade1")], "held, an upgrade is bought once");
    d.free(Button::Up);
    d.board.view.placing = Some("Tower0".into());
    assert_eq!(d.tap(Button::Up), []);
}

#[test]
fn y_sells_only_when_held() {
    let hold = |seconds: f64| {
        let mut d = row();
        d.board.view.selected = Some(1);
        let at = d.pointer;
        d.hold(Button::North).frame();
        assert_eq!(d.pointer, SELL, "the hand shows what's about to happen");
        d.axis(Axis::LeftX, 0.5).frames((seconds * 60.0) as usize).axis(Axis::LeftX, 0.0).free(Button::North).frame();
        if seconds < 1.0 { assert!(d.pointer.distance(at) < 80.0, "and goes back, also with the stick a little to one side"); }
        d.frames(60);
        (d.did(), d.board.towers.len())
    };
    assert_eq!(hold(0.05), (vec![], 4), "a tap is nothing");
    assert_eq!(hold(0.4), (vec![], 4));
    assert_eq!(hold(SELL_HOLD + 0.1), (vec![ask("sell")], 3));
    assert_eq!(hold(5.0), (vec![ask("sell")], 3), "one tower, however long");
    // Another tower on the way: nothing is sold.
    let mut d = row();
    d.board.view.selected = Some(1);
    d.hold(Button::North).frames(20);
    d.board.view.selected = Some(2);
    d.frames(60);
    assert_eq!(d.did(), []);
    // Unplugged halfway, or nothing selected: neither.
    d.free(Button::North).frame().hold(Button::North).frames(20).send(Event::Disconnected { pad: 0 }).frames(60);
    assert_eq!(d.did(), [Did::Pause]);
    let mut d = row();
    let at = d.pointer;
    d.hold(Button::North).frames(90);
    assert_eq!((d.did(), d.pointer), (vec![], at));
}

#[test]
fn the_bumpers_put_the_next_tower_in_hand() {
    let mut d = row();
    let placing = |d: &Desk| d.board.view.placing.clone();
    assert_eq!(d.tap(Button::R1), [take("Tower0")], "the first of the shop, not the hero");
    assert_eq!(d.tap(Button::R1), [take("Tower1")]);
    assert_eq!(d.tap(Button::R1), [take("Tower2")]);
    assert_eq!(d.tap(Button::L1), [take("Tower1")]);
    // Put down and picked up again: the same one, with either.
    for b in [Button::R1, Button::L1] {
        d.tap(Button::East);
        assert_eq!(placing(&d), None);
        assert_eq!(d.tap(b), [take("Tower1")]);
    }
    // 1000 cash: up to Tower8, then round to the hero, who's one of them.
    let mut all = Vec::new();
    for _ in 0..10 { d.tap(Button::R1); all.push(placing(&d).unwrap()); }
    assert_eq!(all, ["Tower2", "Tower3", "Tower4", "Tower5", "Tower6", "Tower7", "Tower8", "Hero", "Tower0", "Tower1"]);
    // Held, it runs on, by the clock.
    d.did();
    d.hold(Button::R1).frames(60).free(Button::R1).frame();
    assert!((6..=9).contains(&d.did().len()));
    // Bought with the mouse or a hotkey: that's the last one, too.
    d.board.view.placing = Some("Tower3".into());
    d.frame();
    d.board.view.placing = None;
    assert_eq!(d.tap(Button::R1), [take("Tower3")]);
}

#[test]
fn the_bumpers_skip_what_cannot_be_bought() {
    let mut d = row();
    d.board.cash = 350.0;
    assert_eq!((d.tap(Button::R1), d.tap(Button::R1), d.tap(Button::R1)), (vec![take("Tower0")], vec![take("Tower1")], vec![take("Tower0")]));
    d.board.cash = 250.0;
    d.board.view.placing = None;
    assert_eq!(d.tap(Button::R1), [take("Tower0")]);
    assert_eq!(d.tap(Button::R1), [], "the only one, and already in hand");
    d.board.view.placing = None;
    d.board.cash = 0.0;
    assert_eq!(d.tap(Button::R1), []);
}

#[test]
fn a_on_a_tile_takes_that_tower_to_the_map() {
    let mut d = row();
    d.pointer = TILE + vec2(5.0, 240.0);
    assert_eq!(d.tap(Button::South), [take("Tower2")]);
    assert!(d.pointer.x < SHOP);
    // The bumpers bring the hand back to the map too.
    d.tap(Button::East);
    d.pointer = vec2(SHOP + 200.0, 500.0);
    d.tap(Button::R1);
    assert!(d.pointer.x < SHOP);
    // Too dear: an ordinary click on the tile.
    d.tap(Button::East);
    d.board.cash = 0.0;
    d.pointer = TILE;
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
}

#[test]
fn a_places_only_where_it_fits() {
    let blocked = Rect::new(600.0, 420.0, 300.0, 120.0);
    let at = |p: Vec2| {
        let mut d = row();
        d.board.view.placing = Some("Tower0".into());
        d.board.blocked = vec![blocked];
        d.pointer = p;
        // The stick is still moving as A is pressed.
        d.hold(Button::South).frame().free(Button::South).axis(Axis::LeftX, 1.0).frame().axis(Axis::LeftX, 0.0).frames(5);
        assert_eq!(d.board.left_lying, 0);
        (d.board.towers.get(4).map(|t| t.1), d.did())
    };
    assert_eq!(at(vec2(300.0, 200.0)).0, Some(vec2(300.0, 200.0)), "just there");
    let near = at(vec2(700.0, 428.0)).0.expect("a little into the wall: just outside it");
    assert!(near.y < 420.0 && near.distance(vec2(700.0, 428.0)) <= 16.1, "{near}");
    assert_eq!(at(vec2(700.0, 480.0)), (None, vec![]), "far inside: no click, the tower stays in hand");
}

#[test]
fn lock_and_drop_takes_one_press() {
    let mut d = row();
    d.board.lock_drop = true;
    d.board.view.placing = Some("Tower0".into());
    d.pointer = vec2(500.0, 200.0);
    d.hold(Button::South).frame().free(Button::South).axis(Axis::LeftX, 1.0).frames(3).axis(Axis::LeftX, 0.0).frames(10);
    assert_eq!(d.board.towers.last().map(|t| t.1), Some(vec2(500.0, 200.0)), "the clicks land where they were meant");
    assert_eq!((d.board.view.placing.as_ref(), d.board.hud_clicks.len()), (None, 0));
    // Unplugged between the clicks: nothing is placed.
    d.board.view.placing = Some("Tower0".into());
    d.pointer = vec2(200.0, 200.0);
    d.hold(Button::South).frames(2).send(Event::Disconnected { pad: 0 }).frames(20);
    assert_eq!(d.board.towers.len(), 5);
    assert!(d.pointer.distance(TICK) > 1.0);
}

#[test]
fn unplugging_never_drops_the_tower_in_hand() {
    let mut d = row();
    d.pointer = vec2(200.0, 200.0);
    d.board.view.placing = Some("Tower0".into());
    d.hold(Button::South).frame().send(Event::Disconnected { pad: 0 }).frames(30);
    assert_eq!((d.board.towers.len(), d.board.view.placing.as_deref()), (4, Some("Tower0")));
    d.did();
    d.send(Event::Connected { pad: 0 }).frames(30);
    assert_eq!(d.did(), []);
}

/// Six abilities, the second still recharging, the fourth with a target.
fn bar() -> Desk {
    let mut d = row();
    d.board.bar = vec![(true, false), (false, false), (true, false), (true, true), (true, false), (true, false)];
    d
}
/// RT is a trigger: how far, not whether.
fn rt(d: &mut Desk) -> Vec<Did> { d.axis(Axis::R2, 1.0).frame().axis(Axis::R2, 0.0).frames(2); d.did() }
fn icon(i: usize) -> Vec2 { BAR + vec2(60.0 * i as f32, 0.0) }

#[test]
fn rt_goes_to_the_abilities_and_a_uses_them() {
    let mut d = bar();
    let at = d.pointer;
    assert_eq!((rt(&mut d), d.pointer), (vec![], icon(0)));
    assert_eq!((d.tap(Button::South), d.pointer), (vec![ask("ability1")], icon(2)), "on to the next that's ready");
    assert_eq!((d.tap(Button::South), d.pointer), (vec![ask("ability3")], icon(3)));
    // One to aim: the hand is back at once, and A aims.
    assert_eq!((d.tap(Button::South), d.pointer, d.board.view.aiming), (vec![ask("ability4")], at, true));
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    assert!(!d.board.view.aiming);
    // The last two: afterwards the hand is where it was.
    rt(&mut d);
    d.tap(Button::South);
    assert_eq!(d.pointer, icon(5));
    assert_eq!((d.tap(Button::South), d.pointer), (vec![ask("ability6")], at));
    assert_eq!((rt(&mut d), d.pointer), (vec![], at), "none ready: nothing happens");
}

#[test]
fn rt_again_is_the_next_ability_and_b_goes_back() {
    let mut d = bar();
    let at = d.pointer;
    let mut on = Vec::new();
    for _ in 0..6 { rt(&mut d); on.push(d.pointer); }
    assert_eq!(on, [0, 2, 3, 4, 5, 0].map(icon));
    d.board.view.selected = Some(1);
    assert_eq!((d.tap(Button::East), d.pointer, d.board.view.selected), (vec![], at, Some(1)), "B only takes the hand back");
    // The stick takes it along: A is a click again.
    rt(&mut d);
    d.axis(Axis::LeftY, 1.0).frames(20).axis(Axis::LeftY, 0.0).frame();
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    // With a tower in hand: used, and the tower is still there.
    let mut d = bar();
    d.board.view.placing = Some("Tower0".into());
    rt(&mut d);
    d.tap(Button::South);
    assert_eq!((d.board.view.placing.as_deref(), d.board.towers.len()), (Some("Tower0"), 4));
}

#[test]
fn from_the_abilities_the_other_buttons_carry_on() {
    let mut d = bar();
    let at = d.pointer;
    rt(&mut d);
    assert_eq!((d.tap(Button::R1), d.pointer), (vec![take("Tower0")], at));
    d.tap(Button::East);
    d.board.view.selected = Some(1);
    rt(&mut d);
    d.hold(Button::North).frames(40).free(Button::North).frames(3);
    assert_eq!((d.did(), d.pointer), (vec![ask("sell")], at));
    d.board.view.selected = Some(0);
    rt(&mut d);
    assert_eq!(flick(&mut d, 1.0, 0.0), Some(2));
}

#[test]
fn x_plays_view_opens_powers_and_b_puts_back() {
    let mut d = row();
    assert_eq!(d.tap(Button::West), [ask("play")]);
    assert_eq!(d.tap(Button::Select), [Did::Down, Did::Up]);
    assert_eq!(d.board.hud_clicks, [POWERS]);
    assert_eq!(d.tap(Button::East), [], "nothing to cancel: a match is never paused by B");
    d.board.view.placing = Some("Tower0".into());
    assert_eq!(d.tap(Button::East), [Did::KeyDown(KeyCode::Escape), Did::KeyUp(KeyCode::Escape)]);
    assert_eq!(d.board.view.placing, None);
}

#[test]
fn a_popup_takes_the_buttons_back() {
    let mut d = bar();
    rt(&mut d);
    d.board.view.modal = true;
    d.board.view.selected = Some(1);
    for b in [Button::Up, Button::Left, Button::North, Button::West, Button::R1, Button::L1, Button::Select] { assert_eq!(d.tap(b), [], "{b:?}"); }
    assert_eq!(rt(&mut d), []);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
}

#[test]
fn stick_clicks_do_nothing() {
    let mut d = bar();
    d.board.view.selected = Some(1);
    let at = d.pointer;
    for b in [Button::L3, Button::R3] { assert_eq!((d.tap(b), d.pointer), (vec![], at)); }
}

#[test]
fn over_a_list_the_right_stick_scrolls() {
    let mut d = row();
    d.pointer = vec2(SHOP + 100.0, 500.0);
    d.frame().right(0.0, -1.0).frames(60);
    assert!(d.wheel < -10.0);
    assert_eq!((d.did(), d.board.view.selected), (vec![], None));
}

#[test]
fn with_powers_open_the_dpad_walks_its_buttons() {
    let mut d = row();
    d.board.view.in_menu = true;
    d.board.view.selected = Some(1);
    d.core.targets = [500.0, 600.0].map(|y| super::targets::Target { rect: Rect::new(1700.0, y, 80.0, 80.0), close: false }).to_vec();
    d.pointer = vec2(1740.0, 540.0);
    assert_eq!((d.tap(Button::Down), d.pointer), (vec![], vec2(1740.0, 640.0)), "and buys no upgrade");
    d.board.view.in_menu = false;
    assert_eq!(d.tap(Button::Down), [ask("upgrade3")]);
}

#[test]
fn changed_buttons_do_their_new_job_in_a_match() {
    let mut d = row();
    d.settings.buttons.set("sell", Button::R1);
    d.settings.buttons.set("ability3", Button::L3);
    d.settings.buttons.set("slow", Button::Up);
    d.board.bar = vec![(true, false); 3];
    assert_eq!(d.tap(Button::North), [take("Tower0")], "Y has RB's old job");
    d.tap(Button::East);
    d.board.view.selected = Some(1);
    d.hold(Button::R1).frames(40).free(Button::R1).frames(2);
    assert_eq!(d.did(), [ask("sell")]);
    assert_eq!(d.tap(Button::L3), [ask("ability3")]);
    let run = |d: &mut Desk| { d.pointer = vec2(100.0, 200.0); d.axis(Axis::LeftX, 1.0).frames(10).axis(Axis::LeftX, 0.0).frame(); d.pointer.x - 100.0 };
    let full = run(&mut d);
    d.hold(Button::Up);
    assert!((run(&mut d) / full - 0.2).abs() < 0.01);
    // In a menu the D-pad is the D-pad.
    d.free(Button::Up).frame();
}

#[test]
fn the_sticks_can_be_swapped() {
    let mut d = row();
    d.settings.swap_sticks = true;
    d.frame().axis(Axis::LeftX, 1.0).frames(3).axis(Axis::LeftX, 0.0).frames(6);
    assert_eq!(d.board.view.selected, Some(1), "the left stick jumps");
    let at = d.pointer;
    d.right(1.0, 0.0).frames(10);
    assert!(d.pointer.x > at.x + 50.0, "the right one moves the hand");
}
