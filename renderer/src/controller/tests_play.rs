//! The match's controls against a made-up match (tests.rs `Board`).
use super::core::{Place, Refused};
use super::pad::{Axis, Button, Event};
use super::play::{SELL_HOLD, Tower, towards};
use super::tests::{AIM, BAR, Desk, Did, POWERS, SELL, SHOP, TICK, TILE, UPGRADE};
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
    d.pointer = vec2(700.0, 600.0);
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

/// The panel's four, as `Board` has them.
fn slot(i: usize) -> Vec2 { if i == 3 { AIM } else { UPGRADE + vec2(0.0, 100.0 * i as f32) } }

#[test]
fn the_dpad_goes_to_an_upgrade_and_a_buys_it() {
    let mut d = row();
    for b in [Button::Up, Button::Right, Button::Down, Button::Left] { assert_eq!(d.tap(b), []); }
    assert_eq!(d.board.view.selected, None, "nothing selected: nothing is bought");
    let mut d = row();
    let at = d.pointer;
    d.board.view.selected = Some(2);
    for (i, (b, what)) in [(Button::Up, "upgrade1"), (Button::Right, "upgrade2"), (Button::Down, "upgrade3"), (Button::Left, "targeting"), (Button::Down, "upgrade3")].into_iter().enumerate() {
        assert_eq!((d.tap(b), d.pointer), (vec![], slot(if i == 4 { 2 } else { i })), "it only goes there, from any of them");
        assert_eq!(d.tap(Button::South), [ask(what)]);
        assert_eq!(d.tap(Button::South), [ask(what)], "and stays, for the next tier");
    }
    // Held, or pressed again: nothing is bought either.
    d.hold(Button::Up).frames(120).free(Button::Up).frame().tap(Button::Up);
    assert_eq!((d.did(), d.pointer), (vec![], slot(0)));
    // B lets go of the tower at once, and the hand is back where it was on the map.
    d.tap(Button::East);
    assert_eq!((d.board.view.selected, d.pointer), (None, at));
    // The left stick goes on from there, with the tower still selected.
    d.board.view.selected = Some(2);
    d.tap(Button::Right);
    d.axis(Axis::LeftX, 0.3).frames(20);
    assert_eq!(d.pointer, slot(1), "a thumb that only rests on it changes nothing");
    d.axis(Axis::LeftX, 1.0).frame().axis(Axis::LeftX, 0.0).frame();
    assert!(d.pointer.distance(at) < 60.0 && d.board.view.selected == Some(2));
    // With a tower in hand the D-pad moves that.
    d.board.view.placing = Some("Tower0".into());
    d.did();
    assert_eq!(d.tap(Button::Up), []);
}

#[test]
fn a_fast_double_a_buys_two_tiers_and_never_a_third() {
    for gap in 1..8 { for frame in [1.0 / 240.0, 1.0 / 60.0, 1.0 / 30.0, 0.2] {
        let mut d = row();
        d.board.view.selected = Some(1);
        d.dt = frame;
        d.tap(Button::Down);
        for _ in 0..2 { d.hold(Button::South).frames(gap).free(Button::South).frames(gap); }
        d.frames(60);
        assert_eq!((d.did(), d.board.tiers, d.board.view.selected), (vec![ask("upgrade3"); 2], [0, 0, 2], Some(1)));
    } }
    // Up, A, A inside one long frame is two tiers as well.
    let mut d = row();
    d.board.view.selected = Some(1);
    let events: Vec<_> = [Button::Up, Button::South, Button::South].into_iter().enumerate().flat_map(|(i, b)| [(0, true), (1, false)].map(|(k, down)| (0.1 + 0.02 * (2 * i + k) as f64, Event::Button { pad: 0, button: b, down }))).collect();
    let d = super::tests::played(d, &events, &[0.3, 1.0 / 60.0]);
    assert_eq!((d.did, d.board.tiers), (vec![ask("upgrade1"); 2], [2, 0, 0]));
}

#[test]
fn a_on_an_upgrade_that_cannot_be_bought_does_nothing_else() {
    let mut d = row();
    d.board.view.selected = Some(1);
    (d.board.cash, d.board.price) = (250.0, 100.0);
    d.tap(Button::Up);
    assert_eq!([(); 4].map(|_| d.tap(Button::South)), [vec![ask("upgrade1")], vec![ask("upgrade1")], vec![Did::Refuse(Refused::Cash)], vec![Did::Refuse(Refused::Cash)]], "the game's own words for no cash");
    d.board.cash = 1e6;
    d.board.shut[2] = true;
    d.tap(Button::Down);
    assert_eq!((d.tap(Button::South), d.pointer, d.board.view.selected), (vec![], slot(2), Some(1)), "a closed path: nothing, and no click on what's there");
    // At the top of its path too, however often.
    d.tap(Button::Up);
    for _ in 0..9 { d.tap(Button::South); }
    assert_eq!((d.board.tiers, d.board.hud_clicks.len()), ([5, 0, 0], 0));
}

#[test]
fn a_meant_for_a_panel_that_is_gone_does_nothing() {
    // The tower goes (sold by a partner, or eaten) as A comes down.
    let mut d = row();
    let at = d.pointer;
    d.board.view.selected = Some(2);
    d.tap(Button::Up);
    d.board.view.selected = None;
    assert_eq!((d.tap(Button::South), d.pointer, d.board.view.selected), (vec![], at, None));
    d.frames(30);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up], "a moment later it's a click again");
    // Left on a tower without targeting: that A isn't for the upgrade the hand was on.
    let mut d = row();
    (d.board.view.selected, d.board.no_aim) = (Some(2), true);
    d.tap(Button::Up);
    assert_eq!((d.tap(Button::Left), d.pointer, d.tap(Button::South), d.board.view.selected), (vec![], at, vec![], Some(2)));
    // An upgrade that asks first (the temple, a Paragon): the second A doesn't answer.
    for place in [Place::Match, Place::Menu { pause: false }] {
        let mut d = row();
        d.board.view.selected = Some(2);
        d.tap(Button::Up);
        d.hold(Button::South).frame().free(Button::South);
        assert_eq!(d.did(), [ask("upgrade1")]);
        d.board.view.modal = place == Place::Match;
        d.show(place);
        d.core.targets = vec![super::targets::Target::new(Rect::new(slot(0).x - 50.0, slot(0).y - 50.0, 100.0, 100.0), false)];
        d.frames(5);
        assert_eq!(d.tap(Button::South), [], "{place:?}");
        d.frames(30);
        assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    }
}

#[test]
fn from_the_panel_the_other_buttons_carry_on() {
    let fresh = || { let mut d = bar(); d.board.view.selected = Some(1); d.pointer = vec2(690.0, 610.0); d.tap(Button::Up); assert_eq!(d.pointer, slot(0)); d };
    // To the abilities, and from them back to the map.
    let mut d = fresh();
    rt(&mut d);
    assert_eq!(d.pointer, icon(0));
    d.tap(Button::East);
    assert_eq!(d.pointer, vec2(690.0, 610.0));
    // Selling, let go too early: back to the map, and A there is a click on it.
    let mut d = fresh();
    d.hold(Button::North).frames(10);
    assert_eq!(d.pointer, SELL);
    d.free(Button::North).frames(3);
    assert_eq!((d.did(), d.pointer), (vec![], vec2(690.0, 610.0)));
    // The next tower from the shop is in hand over the map.
    let mut d = fresh();
    assert_eq!((d.tap(Button::R1), d.pointer), (vec![take("Tower0")], vec2(690.0, 610.0)));
    // The right stick goes on from the tower, and the D-pad has that one's panel.
    let mut d = fresh();
    assert_eq!(flick(&mut d, 1.0, 0.0), Some(2));
    d.tap(Button::Down);
    assert_eq!((d.pointer, d.tap(Button::South)), (slot(2), vec![ask("upgrade3")]));
    // A mouse takes the hand away: A clicks where it is.
    let mut d = fresh();
    d.pointer = vec2(200.0, 200.0);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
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
fn a_tap_of_y_before_a_slow_frame_sells_nothing() {
    let mut d = row();
    d.board.view.selected = Some(1);
    d.hold(Button::North).frame().free(Button::North);
    d.dt = 0.8;
    d.frames(3);
    assert_eq!(d.did(), []);
    assert_eq!(d.board.view.selected, Some(1));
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
    assert_eq!(d.tap(Button::R1), [Did::Refuse(Refused::Cash)], "the game says there isn't enough cash");
    assert_eq!(d.hold(Button::L1).frames(90).free(Button::L1).did(), [Did::Refuse(Refused::Cash)], "once");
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
    assert_eq!(at(vec2(700.0, 480.0)), (None, vec![Did::Refuse(Refused::Place)]), "far inside: no click, the tower stays in hand");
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
fn the_drawn_hand_follows_a_jump_and_is_never_ahead_of_a_stick() {
    let mut d = bar();
    let from = d.pointer;
    let drawn = |d: &Desk| d.pointer + d.core.behind(d.time);
    d.axis(Axis::R2, 1.0).frame().axis(Axis::R2, 0.0);
    assert_eq!((d.pointer, drawn(&d)), (icon(0), from), "the pointer is there at once, the eye sees it leave");
    let mut last = f32::MAX;
    for _ in 0..12 { d.frame(); let off = drawn(&d).distance(icon(0)); assert!(off < last || off == 0.0); last = off; }
    assert!(last < 10.0, "{last}");
    d.frames(20);
    assert_eq!(drawn(&d), d.pointer);
    // The stick moves both, and Lock & Drop's trip to the tick and back isn't seen.
    let mut d = row();
    d.axis(Axis::LeftX, 1.0).frames(5);
    assert_eq!(drawn(&d), d.pointer);
    let mut d = row();
    (d.board.lock_drop, d.board.view.placing) = (true, Some("Tower0".into()));
    d.pointer = vec2(300.0, 200.0);
    d.frame().hold(Button::South);
    for _ in 0..8 { d.frame(); assert!(drawn(&d).distance(vec2(300.0, 200.0)) < 2.0, "{}", drawn(&d)); }
    assert_eq!(d.board.towers.len(), 5);
}

#[test]
fn on_the_ability_bar_the_dpad_goes_along_it() {
    let mut d = bar();
    d.board.view.selected = Some(1);
    rt(&mut d);
    let mut go = |b| { let did = d.tap(b); assert_eq!(did, [], "no upgrade, no targeting"); d.pointer };
    assert_eq!([Button::Right, Button::Right, Button::Left, Button::Left, Button::Left].map(&mut go), [2, 3, 2, 0, 5].map(icon), "only what's ready, and round the end");
    assert_eq!(d.tap(Button::South), [ask("ability6")]);
    // Held it goes on.
    let mut d = bar();
    rt(&mut d);
    d.hold(Button::Right).frames(50).free(Button::Right).frame();
    assert_eq!(d.pointer, icon(5));
    // Off the bar the D-pad has the tower's panel again, and up and down go there from it too.
    let mut d = bar();
    d.board.view.selected = Some(1);
    rt(&mut d);
    let at = d.pointer;
    assert_eq!((d.tap(Button::Up), d.pointer != at, d.tap(Button::South)), (vec![], true, vec![ask("upgrade1")]));
    d.tap(Button::Right);
    assert_eq!(d.tap(Button::South), [ask("upgrade2")]);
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
    d.core.targets = [500.0, 600.0].map(|y| super::targets::Target::new(Rect::new(1700.0, y, 80.0, 80.0), false)).to_vec();
    d.pointer = vec2(1740.0, 540.0);
    assert_eq!((d.tap(Button::Down), d.frames(30).pointer.y > 640.0), (vec![], true), "and buys no upgrade");
    d.board.view.in_menu = false;
    d.tap(Button::Down);
    assert_eq!((d.pointer, d.did()), (slot(2), vec![]));
}

#[test]
fn a_bar_that_changes_never_uses_another_ability() {
    // The hand is on the third of five when the first goes, or a new one comes in front, as A goes down.
    let on_third = || { let mut d = row(); d.board.bar = vec![(true, false); 5]; d.board.bar_ids = vec![10, 11, 12, 13, 14]; for _ in 0..3 { rt(&mut d); } d };
    for (ids, name) in [(vec![11, 12, 13, 14], "ability2"), (vec![9, 10, 11, 12, 13, 14], "ability4")] {
        let mut d = on_third();
        d.board.bar = vec![(true, false); ids.len()];
        d.board.bar_ids = ids;
        assert_eq!(d.tap(Button::South), [ask(name)]);
    }
    // Its own tower is sold: A does nothing just then, and uses the one the hand goes to a moment later.
    let gone = |left: usize| { let mut d = on_third(); d.board.bar = vec![(true, false); left]; d.board.bar_ids = [10, 11, 13, 14][..left].to_vec(); d };
    let mut d = gone(4);
    assert_eq!(d.tap(Button::South), []);
    d.frames(30);
    assert_eq!((d.pointer, d.tap(Button::South)), (BAR + vec2(120.0, 0.0), vec![ask("ability3")]));
    // With none left the hand goes back to the map, and that A does nothing there either.
    let mut d = gone(0);
    assert_eq!((d.tap(Button::South), d.pointer), (vec![], vec2(420.0, 610.0)));
    d.frames(30);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
}

#[test]
fn an_open_menu_in_a_match_is_a_menu() {
    let list = Rect::new(1640.0, 100.0, 260.0, 700.0);
    let slots = [0, 1, 2, 3].map(|i| Rect::new(1650.0 + 120.0 * (i % 2) as f32, 220.0 + 120.0 * (i / 2) as f32, 100.0, 100.0));
    let on = |d: &Desk| slots.iter().position(|r| r.contains(d.pointer));
    let open = || {
        let mut d = row();
        d.board.view.in_menu = true;
        d.core.targets = slots.iter().zip(1..).map(|(r, id)| super::targets::Target { list: Some(list), id, ..super::targets::Target::new(*r, false) }).collect();
        d.pointer = slots[0].center();
        d.frames(5);
        d
    };
    // The stick goes from one to the next.
    let mut d = open();
    for (x, y, to) in [(1.0, 0.0, 1), (0.0, -1.0, 3), (-1.0, 0.0, 2), (0.0, 1.0, 0)] {
        d.axis(Axis::LeftX, x).axis(Axis::LeftY, y).frames(4).axis(Axis::LeftX, 0.0).axis(Axis::LeftY, 0.0).frames(30);
        assert_eq!((on(&d), d.did()), (Some(to), vec![]), "{x} {y}");
    }
    // A right after the push presses the one it goes to, at any moment.
    for wait in 0..15 {
        let mut d = open();
        d.axis(Axis::LeftX, 1.0).frame().axis(Axis::LeftX, 0.0).frames(wait).hold(Button::South).frame();
        assert_eq!((d.did(), on(&d)), (vec![Did::Down], Some(1)), "{wait} frames in");
    }
    // Over the map the stick moves the hand freely, and the D-pad brings it to the menu.
    let mut d = open();
    d.pointer = vec2(900.0, 540.0);
    d.frames(60);
    assert_eq!(d.pointer, vec2(900.0, 540.0), "it isn't pulled there");
    d.axis(Axis::LeftX, 0.8).frames(5).axis(Axis::LeftX, 0.0).frames(30);
    assert!(d.pointer.x > 910.0 && d.pointer.x < SHOP);
    d.tap(Button::Right);
    d.frames(30);
    assert!(on(&d).is_some());
    // Closed: all as before.
    d.board.view.in_menu = false;
    d.pointer = vec2(900.0, 540.0);
    d.axis(Axis::LeftX, 0.8).frames(5).axis(Axis::LeftX, 0.0).frames(60);
    assert!(d.pointer.x > 910.0 && d.pointer.x < SHOP);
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

#[test]
fn off_the_abilities_the_stick_carries_on_where_the_hand_was() {
    let mut d = bar();
    let at = d.pointer;
    // A thumb that only rests on the stick: the hand stays, and A still means the ability.
    rt(&mut d);
    d.axis(Axis::LeftX, 0.3).frames(20);
    assert_eq!((d.pointer, d.tap(Button::South)), (icon(0), vec![ask("ability1")]));
    d.axis(Axis::LeftX, 1.0).frames(5).axis(Axis::LeftX, 0.0).frame();
    assert!(d.pointer.x > at.x + 20.0 && d.pointer.x < at.x + 300.0 && d.pointer.y == at.y, "{} from {at}", d.pointer);
}

#[test]
fn what_is_picked_on_the_hud_is_aimed_on_the_map() {
    for (mouse, back) in [(false, true), (true, false)] {
        let mut d = row();
        d.frame();
        let at = d.pointer;
        // A Power's button, say: pressed there, then to be aimed.
        d.pointer = vec2(SHOP + 100.0, 700.0);
        d.frames(3);
        let hud = d.pointer;
        d.core.mouse_last = mouse;
        d.board.view.aiming = true;
        d.frame();
        assert_eq!(d.pointer, if back { at } else { hud }, "picked with the mouse: {mouse}");
        // Once: from there it goes where it's sent.
        d.pointer = hud;
        d.frames(3);
        assert_eq!(d.pointer, hud);
    }
    // Not while A is down, or in the frame it comes up: that release would be the aim.
    let mut d = row();
    d.frame();
    d.pointer = vec2(SHOP + 100.0, 700.0);
    let hud = d.pointer;
    d.hold(Button::South).frame();
    d.board.view.aiming = true;
    d.frames(5);
    assert_eq!(d.pointer, hud);
    d.did.clear();
    d.free(Button::South).frame();
    assert_eq!((d.did(), d.pointer), (vec![Did::Up], hud));
    // (This made-up match takes any release as the aim; the real one waits for a press on the map.)
    d.board.view.aiming = true;
    d.frame();
    assert_ne!(d.pointer, hud);
    // A tile's tower too.
    let mut d = row();
    d.frame();
    let at = d.pointer;
    d.pointer = TILE + vec2(5.0, 240.0);
    d.tap(Button::South);
    assert_eq!(d.pointer, at);
}

#[test]
fn a_held_or_turned_right_stick_jumps_on() {
    let mut d = Desk::new(Place::Match);
    d.board.towers = (0..8).map(|i| (i, vec2(200.0 + 150.0 * i as f32, 600.0))).chain([(20, vec2(350.0, 400.0))]).collect();
    d.board.view.selected = Some(0);
    d.pointer = vec2(200.0, 600.0);
    // Held a second: a few towers on, not at the end of the row.
    d.frame().right(1.0, 0.0).frames(60);
    let on = d.board.view.selected.unwrap();
    assert!((3..=5).contains(&on), "{on}");
    d.right(0.0, 0.0).frames(6);
    // Out to the right and rolled up without letting go: right, then up.
    d.board.view.selected = Some(0);
    d.pointer = vec2(200.0, 600.0);
    d.right(1.0, 0.0).frames(6).right(0.0, 1.0).frames(6).right(0.0, 0.0).frames(6);
    assert_eq!(d.board.view.selected, Some(20));
}

#[test]
fn in_a_crowd_the_tower_ahead_beats_the_nearer_one_to_the_side() {
    let at = |id, x: f32, y: f32| Tower { id, at: vec2(x, y), covered: false };
    let from = vec2(500.0, 500.0);
    let towers = [at(1, 560.0, 560.0), at(2, 600.0, 505.0), at(3, 560.0, 440.0), at(4, 900.0, 500.0)];
    let to = |degrees: f32| towards(&towers, from, Vec2::from_angle(degrees.to_radians())).map(|t| t.id);
    assert_eq!([-60.0, -45.0, -35.0, -15.0, 0.0, 15.0, 35.0, 45.0, 60.0].map(to), [3, 3, 3, 2, 2, 2, 1, 1, 1].map(Some));
}

#[test]
fn the_right_stick_aims_from_tower_to_tower() {
    let mut d = bar();
    d.board.view.aiming = true;
    d.frame();
    d.right(1.0, 0.0).frames(3).right(0.0, 0.0).frames(6);
    assert_eq!((d.did(), d.pointer, d.board.view.aiming), (vec![], vec2(700.0, 600.0), true), "only the hand goes");
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    // With a tower in hand it does nothing.
    let mut d = row();
    d.board.view.placing = Some("Tower0".into());
    let at = d.pointer;
    d.right(1.0, 0.0).frames(30);
    assert_eq!(d.pointer, at);
}

#[test]
fn a_jump_starts_at_the_hand_when_it_has_left_the_selected_tower() {
    let mut d = row();
    d.board.view.selected = Some(0);
    d.pointer = vec2(850.0, 600.0);
    d.frame();
    assert_eq!(flick(&mut d, 1.0, 0.0), Some(2), "from the hand, not from the tower far on the left");
    d.pointer = vec2(560.0, 600.0);
    d.board.view.selected = Some(0);
    assert_eq!((flick(&mut d, -1.0, 0.0), d.pointer), (Some(0), vec2(400.0, 600.0)), "back to the selected one, which stays selected");
}

/// A cat on the controller: whatever is pressed, in any order and at any moment, nothing gets stuck
/// and nothing is sold or bought that wasn't asked for.
#[test]
fn the_dpad_moves_what_is_in_hand_a_little() {
    let mut d = row();
    d.board.view.placing = Some("Tower0".into());
    d.board.view.selected = Some(1);
    d.pointer = vec2(300.0, 200.0);
    let tap = |d: &mut Desk, b| { d.hold(b).frame().free(b).frames(2); d.pointer };
    let unit = 4.0;
    assert_eq!(tap(&mut d, Button::Right), vec2(300.0 + unit, 200.0));
    assert_eq!(tap(&mut d, Button::Up), vec2(300.0 + unit, 200.0 - unit));
    assert_eq!(tap(&mut d, Button::Left), vec2(300.0, 200.0 - unit));
    assert_eq!(tap(&mut d, Button::Down), vec2(300.0, 200.0));
    // Held it goes on, and nothing is bought meanwhile.
    d.hold(Button::Right).frames(60).free(Button::Right).frame();
    assert!(d.pointer.x > 300.0 + 4.0 * unit && d.pointer.x < 300.0 + 12.0 * unit, "{}", d.pointer);
    assert!(d.did().iter().all(|x| !matches!(x, Did::Ask(_))));
    // Still held as the tower is put down, it doesn't buy an upgrade either.
    d.hold(Button::Up).frames(3).hold(Button::South).frame().free(Button::South).frames(4);
    d.board.view.placing = None;
    d.board.view.selected = Some(1);
    d.frames(30);
    assert!(d.did().iter().all(|x| !matches!(x, Did::Ask(_))));
}

#[test]
fn a_cat_on_the_controller_breaks_nothing() {
    use Button::*;
    const ALL: [Button; 14] = [South, East, West, North, L1, R1, Select, Start, L3, R3, Up, Right, Down, Left];
    const AXES: [Axis; 6] = [Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::RightY, Axis::L2, Axis::R2];
    for seed in 1..=150u32 {
        let mut n = seed;
        let mut roll = |k: usize| { n = n.wrapping_mul(1103515245).wrapping_add(12345); (n >> 16) as usize % k };
        let mut d = bar();
        d.board.cash = 1e6;
        d.board.panel = Some(Rect::new(1200.0, 200.0, 400.0, 850.0));
        d.board.lock_drop = seed % 3 == 0;
        (d.settings.nintendo, d.settings.no_hold) = (seed % 5 == 0, seed % 7 == 0);
        d.settings.lay_out(seed as usize % 8 % 3);
        d.settings.swap_sticks = seed % 4 == 0;
        let (mut down, mut keys, mut north) = (false, Vec::new(), 0);
        let mut on = true;
        for _ in 0..4000 {
            match roll(12) {
                0..=3 if on => { d.hold(ALL[roll(14)]); }
                4..=7 if on => { d.free(ALL[roll(14)]); }
                8..=9 if on => { d.axis(AXES[roll(6)], roll(201) as f32 / 100.0 - 1.0); }
                10 if roll(40) == 0 => { d.send(if on { Event::Disconnected { pad: 0 } } else { Event::Connected { pad: 0 } }); on = !on; }
                11 if roll(10) == 0 => for b in &mut d.board.bar { b.0 = true; },
                11 if roll(30) == 0 => d.board.view.modal = !d.board.view.modal,
                _ => {}
            }
            let selected = d.board.view.selected;
            // (Now and then a frame takes long.)
            d.dt = if roll(50) == 0 { 0.7 } else { 1.0 / 60.0 };
            d.frame();
            north = if d.core.pads.held.has(North) { north + 1 } else { 0 };
            assert!(d.pointer.is_finite() && Rect::new(0.0, 0.0, 1920.0, 1080.0).contains(d.pointer), "{}", d.pointer);
            for what in d.did() {
                match what {
                    Did::Down => { assert!(!down, "seed {seed}: down twice"); down = true; }
                    Did::Up | Did::Dropped => { assert!(down, "seed {seed}: up without down"); down = false; }
                    Did::KeyDown(k) => { assert!(!keys.contains(&k)); keys.push(k); }
                    Did::KeyUp(k) => { assert!(keys.contains(&k)); keys.retain(|x| *x != k); }
                    Did::Ask(a) if a == "sell" => assert!(north >= 2 || d.settings.no_hold, "seed {seed}: sold with Y let go"),
                    Did::Ask(a) if a.starts_with("upgrade") => assert!(selected.is_some(), "seed {seed}: {a} for nothing"),
                    _ => {}
                }
            }
        }
        // All let go: a moment later nothing is held and nothing goes on.
        if !on { d.send(Event::Connected { pad: 0 }); }
        for b in ALL { d.free(b); }
        for a in AXES { d.axis(a, 0.0); }
        d.frames(60);
        for what in d.did() { match what { Did::Up | Did::Dropped => down = false, Did::Down => down = true, Did::KeyDown(k) => keys.push(k), Did::KeyUp(k) => keys.retain(|x| *x != k), _ => {} } }
        assert!(!down && keys.is_empty(), "seed {seed}: {keys:?}");
        let at = d.pointer;
        d.frames(60);
        assert_eq!((d.did(), d.pointer), (vec![], at), "seed {seed}");
        assert_eq!(d.board.left_lying, 0, "seed {seed}: a tower left lying where it doesn't fit");
    }
}

/// The shop of the real game: two in a row, five rows of which three and a bit show.
fn shop() -> Desk {
    let mut d = row();
    (d.board.columns, d.board.view_h) = (2, 260.0);
    d.frame();
    d
}
/// Which tile the hand is on.
fn tile(d: &Desk) -> Option<usize> { super::play::Field::tile_at(&d.board, d.pointer) }

#[test]
fn the_dpad_picks_from_the_shop() {
    let mut d = shop();
    let at = d.pointer;
    assert_eq!((d.tap(Button::Down), tile(&d)), (vec![], Some(0)), "first to the tile that's marked");
    assert_eq!([Button::Down, Button::Right, Button::Down, Button::Up, Button::Left].map(|b| { d.tap(b); tile(&d) }), [2, 3, 5, 3, 2].map(Some), "down is a row");
    assert_eq!(d.board.marked, 2, "and the shop shows its name");
    assert_eq!((d.tap(Button::Left), tile(&d)), (vec![], Some(2)), "nothing that way: it stays");
    d.tap(Button::Down);
    assert_eq!((d.tap(Button::South), d.pointer), (vec![take("Tower3")], at), "in hand, and back on the map");
    // Placed, and the D-pad is that tower's. B lets go of it, and the shop is where it was.
    d.pointer = vec2(300.0, 200.0);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    assert_eq!((d.tap(Button::Down), d.tap(Button::South)), (vec![], vec![ask("upgrade3")]));
    d.tap(Button::East);
    d.tap(Button::Down);
    assert_eq!(tile(&d), Some(4));
    assert_eq!(d.tap(Button::South), [take("Tower3")]);
}

#[test]
fn the_shop_scrolls_along_with_the_dpad() {
    let mut d = shop();
    let mut seen = Vec::new();
    for _ in 0..7 { d.tap(Button::Down); seen.push(tile(&d)); }
    assert_eq!(seen, [0, 2, 4, 6, 8, 10, 10].map(Some), "to the last one, half a row");
    assert!(d.board.scrolled > 0.0);
    d.tap(Button::Up);
    assert_eq!(tile(&d), Some(8));
    // From the other column the last row's only tile is down, too. Held, it runs to the end and stays.
    let mut d = shop();
    d.board.marked = 1;
    d.hold(Button::Down).frames(90);
    assert_eq!(tile(&d), Some(10));
    d.free(Button::Down).frame().hold(Button::Up).frames(90).free(Button::Up).frame();
    assert!(tile(&d) == Some(0) && d.board.scrolled < 6.0 && d.did().is_empty());
    // A in the frame the shop is still scrolling: the tile that was meant.
    let mut d = shop();
    d.board.cash = 5000.0;
    for _ in 0..5 { d.hold(Button::Down).frame().free(Button::Down).frame(); }
    d.hold(Button::Down).hold(Button::South).frame();
    assert_eq!(d.did(), [take("Tower9")]);
}

#[test]
fn a_grey_tile_can_be_looked_at_but_not_taken() {
    let mut d = shop();
    d.board.cash = 250.0;
    d.tap(Button::Down);
    d.tap(Button::Down);
    assert_eq!(tile(&d), Some(2));
    assert_eq!((d.tap(Button::South), tile(&d)), (vec![Did::Refuse(Refused::Cash)], Some(2)), "the game says why, and the hand stays");
    d.board.cash = 300.0;
    assert_eq!(d.tap(Button::South), [take("Tower1")], "until there's enough");
}

#[test]
fn out_of_the_shop_again() {
    // B, the stick and the bumpers.
    let mut d = shop();
    let at = d.pointer;
    d.tap(Button::Down);
    assert_eq!((d.tap(Button::East), d.pointer), (vec![], at));
    d.tap(Button::Down);
    d.axis(Axis::LeftX, -0.2).frames(10);
    assert_eq!(tile(&d), Some(0), "a thumb that rests on the stick");
    d.axis(Axis::LeftX, -1.0).frames(2).axis(Axis::LeftX, 0.0).frame();
    assert!(d.pointer.distance(at) < 100.0 && d.pointer.x < at.x);
    let at = d.pointer;
    d.tap(Button::Down);
    d.tap(Button::Down);
    assert_eq!((d.tap(Button::R1), d.pointer), (vec![take("Tower2")], at), "RB: the one after the tile");
    // RT and back.
    let mut d = shop();
    d.board.bar = vec![(true, false); 3];
    let at = d.pointer;
    d.tap(Button::Down);
    rt(&mut d);
    assert_eq!(d.pointer, icon(0));
    assert_eq!((d.tap(Button::Right), d.pointer), (vec![], icon(1)));
    assert_eq!((d.tap(Button::East), d.pointer), (vec![], at));
    // The right stick scrolls, and the D-pad goes on from there.
    d.tap(Button::Down);
    d.right(0.0, -1.0).frames(20).right(0.0, 0.0).frame();
    assert!(d.wheel < -1.0 && d.board.view.selected.is_none());
    d.tap(Button::Down);
    assert_eq!(tile(&d), Some(2));
    // A mouse moves the hand away: A is a click where it is.
    d.pointer = vec2(200.0, 200.0);
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    assert_eq!(d.pointer, vec2(200.0, 200.0));
}

#[test]
fn a_dpad_that_is_still_held_does_not_take_up_a_new_job() {
    // Picked with down still held: the tower doesn't slide down the map.
    let mut d = shop();
    let at = d.pointer;
    d.tap(Button::Down);
    d.hold(Button::Down).frames(5).hold(Button::South).frames(2).free(Button::South).frames(60);
    assert_eq!((d.did(), d.pointer), (vec![take("Tower1")], at));
    d.free(Button::Down).frame().hold(Button::Down).frame();
    assert_eq!(d.pointer, at + vec2(0.0, 4.0), "pressed again it nudges");
    // Put back with it held: the hand doesn't run off to the shop.
    let there = d.pointer;
    d.hold(Button::East).frames(2).free(Button::East).frames(60);
    assert_eq!((d.board.view.placing.clone(), d.pointer), (None, there));
    // An upgrade pressed while a jump is on its way to its tower isn't for the shop.
    let mut d = shop();
    d.right(1.0, 0.0).frame().hold(Button::Up).frames(2);
    assert_eq!(tile(&d), None);
    // Shorter than a frame it still counts.
    let mut d = shop();
    d.hold(Button::Down).free(Button::Down).frame();
    assert_eq!(tile(&d), Some(0));
}

#[test]
fn random_presses_in_the_shop_take_only_what_is_marked() {
    use Button::*;
    const ALL: [Button; 9] = [Up, Right, Down, Left, Up, Down, South, East, L1];
    let (mut taken, mut refused) = (0, 0);
    for seed in 1..=60u32 {
        let mut n = seed * 911;
        let mut roll = |k: usize| { n = n.wrapping_mul(1103515245).wrapping_add(12345); (n >> 16) as usize % k };
        let mut d = shop();
        d.board.bar = vec![(true, false); 4];
        // (Half of them with the bumpers, the bar and the sticks as well.)
        let all = seed % 2 == 0;
        for _ in 0..3000 {
            match roll(8) {
                0..=2 => { d.hold(ALL[roll(if all { 9 } else { 8 })]); }
                3..=5 => { d.free(ALL[roll(9)]); }
                6 if all => { d.axis([Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::RightY, Axis::R2][roll(5)], if roll(3) == 0 { roll(201) as f32 / 100.0 - 1.0 } else { 0.0 }); }
                7 if roll(30) == 0 => d.board.cash = roll(1500) as f64,
                _ => {}
            }
            d.dt = [1.0 / 144.0, 1.0 / 60.0, 1.0 / 30.0, 0.3][if roll(40) == 0 { 3 } else { roll(3) }];
            let before = d.board.view.clone();
            d.frame();
            assert!(Rect::new(0.0, 0.0, 1920.0, 1080.0).contains(d.pointer), "seed {seed}: {}", d.pointer);
            for what in d.did() {
                match what {
                    Did::Take(id) => {
                        taken += 1;
                        assert!(before.selected.is_none() || all, "seed {seed}: the D-pad was the tower's");
                        let shop = super::play::Field::shop(&d.board);
                        let item = shop.iter().position(|i| i.id == id).unwrap();
                        assert!(shop[item].can_buy, "seed {seed}");
                        if !all { assert_eq!(item, d.board.marked, "seed {seed}"); }
                    }
                    Did::Refuse(_) => refused += 1,
                    Did::Ask(a) if a.starts_with("upgrade") || a == "targeting" => assert!(before.selected.is_some(), "seed {seed}: {a}"),
                    _ => {}
                }
            }
            assert!(all || d.board.hud_clicks.is_empty(), "seed {seed}: a click on the HUD");
            // (Towers don't fill the map up.)
            if d.board.towers.len() > 12 { d.board.towers.truncate(4); d.board.view.selected = None; }
        }
        for b in ALL { d.free(b); }
        for a in [Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::RightY, Axis::R2] { d.axis(a, 0.0); }
        d.frames(60).did();
        let at = d.pointer;
        d.frames(60);
        assert_eq!((d.did(), d.pointer), (vec![], at), "seed {seed}: at rest");
    }
    assert!(taken > 1000 && refused > 50, "{taken} {refused}");
}

/// How far the hand is from a tower's middle.
fn off(d: &Desk, tower: usize) -> f32 { d.pointer.distance(d.board.towers[tower].1) }

#[test]
fn a_tower_in_hand_hops_from_tower_to_tower() {
    // (Two of these stand clear of each other from 60 up.)
    let fresh = || { let mut d = row(); d.pointer = vec2(150.0, 600.0); d.board.view.placing = Some("Tower0".into()); d.frame(); d };
    let mut d = fresh();
    for (x, y, tower) in [(1.0, 0.0, 0), (1.0, 0.0, 1), (1.0, 0.0, 2), (-1.0, 0.0, 1), (0.0, 1.0, 3)] {
        assert_eq!(flick(&mut d, x, y), None);
        assert!((60.0..65.0).contains(&off(&d, tower)), "to {tower}: {}", off(&d, tower));
        assert!(super::play::Field::fits(&d.board, d.pointer));
    }
    assert_eq!((d.did(), d.board.towers.len()), (vec![], 4), "and nothing is placed by it");
    // Tiny steps, and on: still from the tower it's beside. Then A.
    let mut d = fresh();
    flick(&mut d, 1.0, 0.0);
    d.tap(Button::Up);
    d.tap(Button::Left);
    flick(&mut d, 1.0, 0.0);
    assert!(off(&d, 1) < 65.0);
    let at = d.pointer;
    assert_eq!((d.tap(Button::South), d.board.towers[4].1, d.board.left_lying), (vec![Did::Down, Did::Up], at, 0));
    // Moved well away with the left stick, it goes by where the hand is.
    let mut d = fresh();
    flick(&mut d, 1.0, 0.0);
    d.pointer = vec2(1300.0, 600.0);
    flick(&mut d, -1.0, 0.0);
    assert!(off(&d, 2) < 65.0);
}

#[test]
fn a_hop_with_a_tower_always_goes_on() {
    // The hand is where the nearest room beside the next tower is: it goes further that way.
    let mut d = row();
    d.pointer = d.board.towers[0].1 - vec2(61.0, 0.0);
    d.board.view.placing = Some("Tower0".into());
    let from = d.frame().pointer;
    flick(&mut d, 1.0, 0.0);
    assert!(d.pointer.x > from.x + 15.0 && super::play::Field::fits(&d.board, d.pointer), "{}", d.pointer);
}

#[test]
fn a_hop_with_a_tower_finds_room_or_stays() {
    let at = vec2(150.0, 600.0);
    let start = || { let mut d = row(); d.pointer = at; d.board.view.placing = Some("Tower0".into()); d.frame(); d };
    // No room beside the next one: the one after it.
    let mut d = start();
    d.board.blocked = vec![Rect::new(200.0, 400.0, 400.0, 400.0)];
    flick(&mut d, 1.0, 0.0);
    assert!(off(&d, 1) < 130.0 && super::play::Field::fits(&d.board, d.pointer), "{}", d.pointer);
    // No room anywhere, no tower that way, no tower at all: it stays.
    d = start();
    d.board.blocked = vec![Rect::new(200.0, 0.0, 1400.0, 1080.0)];
    flick(&mut d, 1.0, 0.0);
    assert_eq!(d.pointer, at);
    d = start();
    flick(&mut d, -1.0, 0.0);
    assert_eq!(d.pointer, at);
    d.board.towers.clear();
    flick(&mut d, 1.0, 0.0);
    assert_eq!((d.pointer, d.did()), (at, vec![]));
}

#[test]
fn a_push_from_before_does_not_hop_with_the_tower_or_after_it() {
    let mut d = row();
    d.pointer = vec2(150.0, 600.0);
    d.right(1.0, 0.0).frames(3);
    d.board.view.placing = Some("Tower0".into());
    d.did();
    let at = d.pointer;
    assert_eq!((d.frames(60).pointer, d.did()), (at, vec![]), "held since before the tower was taken");
    d.right(0.0, 0.0).frames(3).right(1.0, 0.0).frames(3);
    assert_ne!(d.pointer, at);
    // Placed with it still held: the new tower stays selected.
    let new = d.board.towers.len() as u64 + 100;
    assert_eq!(d.tap(Button::South), [Did::Down, Did::Up]);
    d.frames(60);
    assert_eq!((d.did(), d.board.view.selected), (vec![], Some(new)));
}

#[test]
fn without_holding_one_press_sells() {
    let mut d = row();
    d.settings.no_hold = true;
    d.board.view.selected = Some(1);
    let at = d.pointer;
    assert_eq!((d.tap(Button::North), d.board.towers.len(), d.pointer), (vec![ask("sell")], 3, at));
    assert_eq!(d.tap(Button::North), [], "and nothing without a tower");
}

/// With one hand on one side of the pad: the stick there moves the hand, and pressing, going back, starting the round and
/// abilities are all on that side. (The rest is on the screen.)
#[test]
fn one_hand_is_enough() {
    use Button::*;
    for (layout, side, axis, [press, back, play, ability, target]) in [(1, vec![L1, L2, L3, Select, Up, Right, Down, Left], Axis::LeftX, [L1, L2, Select, L3, Left]), (2, vec![South, East, West, North, R1, R2, R3, Start], Axis::RightX, [South, East, West, R2, R3])] {
        let mut d = row();
        d.settings.lay_out(layout);
        for b in [press, back, play, ability, target] { assert!(side.contains(&b)); }
        let tap = |d: &mut Desk, b: Button| match b {
            L2 | R2 => { let a = if b == L2 { Axis::L2 } else { Axis::R2 }; d.axis(a, 1.0).frames(3).axis(a, 0.0).frames(3); d.did() }
            _ => d.tap(b),
        };
        let at = d.pointer;
        d.axis(axis, 1.0).frames(10).axis(axis, 0.0).frame();
        assert!(d.pointer.x > at.x + 50.0, "{layout}");
        assert_eq!(tap(&mut d, press)[..2], [Did::Down, Did::Up]);
        assert_eq!(tap(&mut d, play), [ask("play")]);
        d.board.view.selected = Some(1);
        assert_eq!((tap(&mut d, target), tap(&mut d, press)), (vec![], vec![ask("targeting")]));
        assert!(tap(&mut d, back).contains(&Did::KeyDown(macroquad::input::KeyCode::Escape)), "{layout}");
        d.board.view.selected = None;
        d.board.bar = vec![(true, false)];
        let before = d.pointer;
        tap(&mut d, ability);
        assert!(d.pointer != before, "{layout}: the hand goes to the ability");
        // Back to the sheet: the sticks too.
        d.settings.lay_out(0);
        assert_eq!(d.settings, super::settings::Settings::default());
    }
}

/// A mod's `stick_keys` (steer.rs): the left stick holds its keys and the hand stays where it is,
/// until a dialog has the screen.
#[test]
fn the_left_stick_holds_a_mods_keys() {
    let (up, left, down, right) = (KeyCode::W, KeyCode::A, KeyCode::S, KeyCode::D);
    let mut d = row();
    d.board.stick = Some([up, left, down, right]);
    d.frame();
    let at = d.pointer;
    d.did();
    d.axis(Axis::LeftX, 1.0).frames(5);
    assert_eq!(d.did(), [Did::KeyDown(right)], "once, and it's held");
    d.axis(Axis::LeftY, 1.0).frames(2);
    assert_eq!(d.did(), [Did::KeyDown(up)], "both ways at once");
    d.axis(Axis::LeftX, 0.0).frame();
    assert_eq!(d.did(), [Did::KeyUp(right)]);
    d.axis(Axis::LeftY, 0.0).frame().axis(Axis::LeftX, 0.2).frames(3);
    assert_eq!(d.did(), [Did::KeyUp(up)], "a thumb that only rests on it does nothing");
    d.axis(Axis::LeftY, -1.0).frame();
    assert_eq!((d.did(), d.pointer), (vec![Did::KeyDown(down)], at), "the hand never moved");
    // A dialog: the keys come up, and the stick is the hand's.
    d.board.view.modal = true;
    d.frame();
    assert!(d.did().contains(&Did::KeyUp(down)));
    d.frames(20);
    assert!(d.pointer.distance(at) > 20.0 && !d.did().contains(&Did::KeyDown(down)));
    // The pad goes away: nothing stays held.
    d.board.view.modal = false;
    d.axis(Axis::LeftX, -1.0).frame();
    assert!(d.did().contains(&Did::KeyDown(left)));
    d.send(Event::Disconnected { pad: 0 }).frame();
    assert!(d.did().contains(&Did::KeyUp(left)));
}
