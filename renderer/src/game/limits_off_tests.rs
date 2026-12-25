//! What `mods/examples/limits-off` leans on: brews that add up and stay, and Beast Handler power past
//! its maximum. Made-up data; without the mod's fields both are the game's own.
use super::*;
use serde_json::{json, Value};

fn game() -> Game {
    let d: Value = serde_json::from_str(include_str!("../../fixtures/determinism/game.json")).unwrap();
    let mut d: crate::data::GameData = serde_json::from_value(d).unwrap();
    d.mode = String::new();
    let mut g = Game::new(d);
    g.cash = 1e6;
    g.freeplay_seed = 3;
    g
}
fn brew(stack: u32) -> crate::data::Brew {
    serde_json::from_value(json!({"kind":"berserk","id":"BerserkerBrew","replaces":[],"shots":25,"max_count":25,"lifespan":5.0,
        "damage":1.0,"pierce":2.0,"rate":0.1,"range":0.05,"tag_mods":[],"ignore":[],"stack":stack})).unwrap()
}

#[test]
fn stacking_brews_add_up_and_stay() {
    for (stack, thrown, on, damage) in [(0, 3, 1, 1.0), (100, 3, 3, 3.0), (2, 5, 2, 2.0)] {
        let mut g = game();
        let dart = g.tower_defs.iter().position(|(n, _)| n == "Dart").unwrap();
        assert!(g.place_at(dart, [-34.0, -10.0], false));
        let (id, before) = (g.towers[0].id, g.compute_buffs()[0].damage_add);
        for _ in 0..thrown { g.land_brew(id, &brew(stack)); }
        g.step();
        g.step();
        assert_eq!(g.towers[0].brews.len(), on, "stack {stack}");
        assert_eq!(g.compute_buffs()[0].damage_add - before, damage, "stack {stack}");
        g.start_round(); // (a timed brew runs down only while rounds run)
        for _ in 0..600 { g.step(); }
        assert_eq!(g.towers[0].brews.len(), if stack == 0 { 0 } else { on }, "stack {stack}, ten seconds on");
    }
}

#[test]
fn beasts_grow_past_full_power_only_with_a_limit() {
    let g = game();
    let tier = serde_json::from_str::<Value>(include_str!("../../fixtures/determinism/game.json")).unwrap()["tower_tiers"]["Dart"]["tiers"]["000"].clone();
    let power = |limit: i32| -> crate::data::PetPower {
        serde_json::from_value(json!({"tier":3,"base":3,"max":13,"enable":true,"cd":0.1,"pierce":20,"damage":10,"destroy":0.5,"knockback":0.0,
            "stun_div":1.0,"grapple":0,"speed":0.0,"steps":[],"limit":limit})).unwrap()
    };
    assert_eq!((power(0).cap(), power(5).cap(), power(100).cap()), (13, 13, 100));
    let base: crate::data::SubTowerSpec = serde_json::from_value(json!({"id":"Microraptor","tier":tier,"lifespan":0.0})).unwrap();
    let hit = |p: i32| {
        let s = g.pet_power_spec(&base, &power(1000), p);
        let w = &s.tier.attacks[0].weapons[0];
        (w.projectile.pierce, w.rate)
    };
    let (some, full, past, far) = (hit(8), hit(13), hit(33), hit(900));
    assert!(some.0 < full.0 && full.0 < past.0 && past.0 < far.0, "{some:?} {full:?} {past:?} {far:?}");
    assert!(full.1 < some.1 && past.1 < full.1 && far.1 > 0.0, "{some:?} {full:?} {past:?} {far:?}");
}
