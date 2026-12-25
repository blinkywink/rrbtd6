//! Fusion in a running match, on made-up towers (crate::fusion::test_data): the merge itself, its
//! save and checksum, and a soak of random merges looking for crashes, broken numbers, towers
//! that stop hurting bloons and runaway shot counts.
use super::*;
use crate::fusion::{test_data, tests::check, Part};

fn def(g: &Game, name: &str) -> usize {
    g.tower_defs.iter().position(|(n, _)| n == name).unwrap_or_else(|| panic!("no {name}"))
}
/// A tower of these tiers near the track, and its id.
fn put(g: &mut Game, name: &str, tiers: [u8; 3], pos: [f32; 2]) -> u64 {
    let d = def(g, name);
    assert!(g.place_at(d, pos, false), "place {name}");
    let i = g.towers.iter().rposition(|t| t.sub.is_none()).unwrap();
    if g.hero_def(d).is_none() {
        for path in 0..3 {
            for _ in 0..tiers[path] {
                assert!(g.upgrade(i, path), "{name} {tiers:?}");
            }
        }
    }
    g.towers[i].id
}
fn send(g: &mut Game, name: &str, count: u32) {
    g.sandbox_spawn_on(name, false, false, false, count, 0.15, None);
}
fn drain(g: &mut Game) {
    g.pops.clear();
    g.sfx.clear();
    g.tracers.clear();
    g.bursts.clear();
    g.cash_pops.clear();
    g.place_fx.clear();
}
fn run(g: &mut Game, steps: usize) {
    for _ in 0..steps {
        g.step();
        drain(g);
    }
}
fn tower(g: &Game, id: u64) -> &Tower {
    g.towers.iter().find(|t| t.id == id).expect("the tower is there")
}
const A: [f32; 2] = [-34.0, -10.0];
const B: [f32; 2] = [15.0, 25.0];

#[test]
fn fusing_two_towers_leaves_one_that_does_both() {
    let mut g = test_data::game();
    let tack = put(&mut g, "TackShooter", [0, 0, 0], A);
    let ice = put(&mut g, "IceMonkey", [2, 0, 0], B);
    let (worth, before) = (tower(&g, tack).invested + tower(&g, ice).invested, g.cash);
    assert!(g.fusion_preview(tack, ice).is_some());
    assert!(g.fuse_towers(tack, ice, None));
    assert!(!g.fuse_towers(tack, ice, None), "not twice");
    assert!(g.fusion_pose(ice).is_some_and(|p| !p.1));
    run(&mut g, 95);
    assert_eq!(g.towers.len(), 2, "still merging");
    let shots = tower(&g, tack).shots;
    run(&mut g, 2);
    assert_eq!(g.towers.len(), 1, "one tower");
    assert_eq!(shots, 0, "no shots while merging");
    assert_eq!(g.cash, before, "nothing is sold");
    let tw = tower(&g, tack);
    assert_eq!(tw.invested, worth);
    assert_eq!(tw.fusion.as_ref().unwrap().parts, vec![Part { tower: "IceMonkey".into(), tiers: [2, 0, 0], degree: 0 }]);
    send(&mut g, "Ceramic", 20);
    let mut frozen = false;
    for _ in 0..900 {
        g.step();
        drain(&mut g);
        frozen |= g.bloons.iter().any(|b| b.has_effect("Ice"));
    }
    assert!(frozen, "the tacks freeze what they hit");
    assert!(tower(&g, tack).damage > 0);
}

#[test]
fn an_upgrade_after_fusing_keeps_both() {
    let mut g = test_data::game();
    let tack = put(&mut g, "TackShooter", [0, 0, 0], A);
    let ice = put(&mut g, "IceMonkey", [0, 0, 0], B);
    g.fuse_towers(tack, ice, None);
    run(&mut g, 100);
    let i = g.fusion_find(tack).unwrap();
    let count = |g: &Game| g.tier(g.fusion_find(tack).unwrap()).unwrap().attacks[0].weapons[0].emission.count;
    let was = count(&g);
    assert!(g.upgrade(i, 2));
    assert_eq!(count(&g), was + 2, "the Tack's own upgrade");
    assert!(g.tier(i).unwrap().attacks[0].weapons[0].projectile.effects.iter().any(|e| e.kind == "freeze"));
}

#[test]
fn a_fused_tower_can_absorb_and_be_absorbed_again() {
    let mut g = test_data::game();
    let ids: Vec<u64> = ["DartMonkey", "IceMonkey", "BombShooter", "MonkeyAce"].iter().enumerate().map(|(i, n)| put(&mut g, n, [0, 0, 3], [-55.0 + 25.0 * i as f32, if i % 2 == 0 { -30.0 } else { 20.0 }])).collect();
    g.fuse_towers(ids[0], ids[1], None);
    g.fuse_towers(ids[2], ids[3], None);
    run(&mut g, 100);
    assert!(g.fuse_towers(ids[0], ids[2], None));
    run(&mut g, 100);
    let names: Vec<_> = tower(&g, ids[0]).fusion.as_ref().unwrap().parts.iter().map(|p| p.tower.as_str()).collect();
    assert_eq!(names, ["IceMonkey", "BombShooter", "MonkeyAce"]);
    assert!(g.tier(0).unwrap().air.is_some(), "it flies now");
    send(&mut g, "Ceramic", 30);
    run(&mut g, 1200);
    assert!(tower(&g, ids[0]).damage > 0, "and still hits");
}

#[test]
fn selling_one_during_the_merge_stops_it() {
    let mut g = test_data::game();
    let a = put(&mut g, "DartMonkey", [0; 3], A);
    let b = put(&mut g, "IceMonkey", [0; 3], B);
    g.fuse_towers(a, b, None);
    run(&mut g, 30);
    let i = g.fusion_find(b).unwrap();
    g.sell(i);
    run(&mut g, 100);
    assert!(tower(&g, a).fusion.is_none() && g.fusion.merging.is_empty());
}

#[test]
fn without_a_mod_nothing_can_be_fused() {
    let mut d: GameData = serde_json::from_value(test_data::json()).unwrap();
    d.mode = String::new();
    let mut g = Game::new(d);
    let a = put(&mut g, "DartMonkey", [0; 3], A);
    let b = put(&mut g, "IceMonkey", [0; 3], B);
    assert!(!g.fuse_towers(a, b, None));
    run(&mut g, 120);
    assert_eq!(g.towers.len(), 2);
}

#[test]
fn the_checksum_covers_merges_and_what_a_tower_absorbed() {
    let make = || {
        let mut g = test_data::game();
        let a = put(&mut g, "DartMonkey", [0; 3], A);
        let b = put(&mut g, "IceMonkey", [0; 3], B);
        (g, a, b)
    };
    let ((mut g, a, b), (mut h, ..)) = (make(), make());
    assert_eq!(g.coop_digest(), h.coop_digest());
    g.fuse_towers(a, b, None);
    h.fuse_towers(a, b, None);
    run(&mut g, 30);
    run(&mut h, 30);
    assert_eq!(g.coop_digest(), h.coop_digest());
    h.fusion.merging[0].left += 1;
    assert_ne!(g.coop_digest(), h.coop_digest(), "a merge a step behind");
    h.fusion.merging[0].left -= 1;
    run(&mut g, 100);
    run(&mut h, 100);
    assert_eq!(g.coop_digest(), h.coop_digest());
    h.towers[0].fusion.as_mut().unwrap().parts[0].tiers = [1, 0, 0];
    assert_ne!(g.coop_digest(), h.coop_digest(), "other upgrades absorbed");
}

#[test]
fn a_saved_match_keeps_its_fused_towers() {
    let mut g = test_data::game();
    let a = put(&mut g, "SniperMonkey", [0, 2, 3], A);
    let b = put(&mut g, "MonkeyAce", [2, 0, 4], B);
    g.fuse_towers(a, b, None);
    run(&mut g, 100);
    let save = crate::saved_games::snapshot(&g, "m", "", None, "f");
    let text = serde_json::to_string(&save).unwrap();
    let mut h = test_data::game();
    crate::saved_games::restore(&mut h, &serde_json::from_str(&text).unwrap()).unwrap();
    let (x, y) = (tower(&g, a), tower(&h, a));
    assert_eq!(x.fusion.as_ref().unwrap().parts, y.fusion.as_ref().unwrap().parts);
    assert!(h.tier(0).unwrap().air.is_some());
    // (A match without any leaves the save as it was.)
    let plain = crate::saved_games::snapshot(&test_data::game(), "m", "", None, "f");
    assert!(!serde_json::to_string(&plain).unwrap().contains("fused"));
}

struct Draw(u64);
impl Draw {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}
fn tiers(d: &mut Draw) -> [u8; 3] {
    let (hi, lo) = (d.next(3) as usize, d.next(2) as usize + 1);
    let mut t = [0; 3];
    t[hi] = d.next(6) as u8;
    t[(hi + lo) % 3] = d.next(3) as u8;
    t
}

/// What one random fusion did, or what was wrong with it.
fn try_one(seed: u64, most: &mut usize) -> Result<String, String> {
    let mut d = Draw(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut names = test_data::names();
    // (Two of three with the Tower Fusion mod's fusions on top, and every tower it lists.)
    let mut g = if seed % 3 == 0 {
        test_data::game()
    } else {
        let (g, all) = super::fusion_mod_tests::every_tower();
        names = all;
        g
    };
    let merges = 1 + d.next(4) as usize;
    let mut label = String::new();
    let mut base = 0;
    for i in 0..=merges {
        let name = names[d.next(names.len() as u64) as usize].clone();
        if name == "Quincy" {
            names.retain(|n| n != "Quincy");
        }
        let mut t = if name == "Quincy" { [0; 3] } else { tiers(&mut d) };
        // (A second tier 5 of a path that stands already can't be bought.)
        if t.contains(&5) && g.towers.iter().any(|x| g.tower_defs[x.def].0 == name && (0..3).any(|k| t[k] == 5 && x.tiers[k] == 5)) {
            t = t.map(|k| k.min(4));
        }
        label += &format!("{}{name} {t:?}", if i > 0 { " + " } else { "" });
        let id = put(&mut g, &name, t, [[-34.0, -10.0], [-60.0, 20.0], [15.0, 25.0], [80.0, 20.0], [-60.0, -40.0]][i]);
        if i == 0 {
            base = id;
            continue;
        }
        if !g.fuse_towers(base, id, None) {
            return Err(format!("{seed}: {label}: refused"));
        }
        run(&mut g, 97);
    }
    if g.towers.iter().filter(|t| t.sub.is_none()).count() != 1 {
        return Err(format!("{seed}: {label}: not one tower"));
    }
    check(g.tier(0).unwrap(), &label);
    if std::env::var_os("RRBTD6_FUSION_SHOW").is_some() {
        let t = g.tier(0).unwrap();
        println!("{seed}: {label}: {:.0} shots/s, lag {:.3}", crate::fusion::lag::shots_per_second(t), g.towers[0].fusion.as_ref().unwrap().lag);
        for w in t.attacks.iter().flat_map(|a| &a.weapons) {
            println!("  rate {:.3} x{} damage {} pierce {} worth {} contact {} exhaust {} alts {}", w.rate, w.emission.count, w.projectile.damage, w.projectile.pierce, crate::fusion::worth(&w.projectile), w.projectile.on_contact.len(), w.projectile.on_exhaust.len(), w.alternates.len());
        }
    }
    for _ in 0..3 {
        send(&mut g, "Ceramic", 12);
        send(&mut g, "Pink", 12);
        for s in 0..260 {
            g.step();
            drain(&mut g);
            *most = (*most).max(g.projectiles.len());
            if g.projectiles.len() > 6000 {
                return Err(format!("{seed}: {label}: {} shots at once", g.projectiles.len()));
            }
            if s % 20 == 0 {
                if g.projectiles.iter().any(|p| !(p.pos[0].is_finite() && p.pos[1].is_finite() && p.pierce.is_finite())) {
                    return Err(format!("{seed}: {label}: a shot isn't anywhere"));
                }
                if g.bloons.iter().any(|b| !b.dist.is_finite()) {
                    return Err(format!("{seed}: {label}: a bloon isn't anywhere"));
                }
            }
        }
    }
    let i = g.fusion_find(base).ok_or("gone")?;
    // (A glue tower that only slows does no damage by design.)
    let armed = crate::fusion::main_weapon(g.tier(i).unwrap()).is_some_and(|(a, w)| crate::fusion::worth(&g.tier(i).unwrap().attacks[a].weapons[w].projectile) > 0.0);
    if armed && g.towers[i].damage == 0 {
        return Err(format!("{seed}: {label}: hurt nothing ({} shots)", g.towers[i].shots));
    }
    Ok(label)
}

/// `RRBTD6_FUSION_RUNS`: how many random fusions (default 60).
#[test]
fn random_fusions_hold_together() {
    let n: u64 = std::env::var("RRBTD6_FUSION_RUNS").ok().and_then(|x| x.parse().ok()).unwrap_or(60);
    let from: u64 = std::env::var("RRBTD6_FUSION_FROM").ok().and_then(|x| x.parse().ok()).unwrap_or(1);
    let threads = std::thread::available_parallelism().map_or(2, |x| x.get()).min(4) as u64;
    let bad: Vec<String> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..threads).map(|k| s.spawn(move || {
            let mut bad = Vec::new();
            let mut most = 0;
            for seed in (from..from + n).filter(|x| x % threads == k) {
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| try_one(seed, &mut most))) {
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => bad.push(e),
                    Err(_) => bad.push(format!("{seed}: panicked")),
                }
            }
            println!("most shots at once: {most}");
            bad
        })).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{} of {n} went wrong:\n{}", bad.len(), bad.join("\n"));
}

/// Two computers playing the same fusions agree on every frame's checksum.
#[test]
fn the_same_fusions_twice_are_identical() {
    let play = || {
        let mut g = test_data::game();
        let a = put(&mut g, "TackShooter", [0, 0, 4], A);
        let b = put(&mut g, "MonkeyAce", [0, 0, 5], B);
        let c = put(&mut g, "BombShooter", [0, 0, 4], [60.0, 20.0]);
        g.fuse_towers(a, b, None);
        send(&mut g, "Ceramic", 60);
        let mut out = Vec::new();
        for s in 0..700 {
            if s == 120 {
                g.fuse_towers(a, c, None);
            }
            g.step();
            drain(&mut g);
            if s % 10 == 0 {
                out.push(g.coop_digest());
            }
        }
        assert!(tower(&g, a).damage > 0);
        out
    };
    assert_eq!(play(), play());
}

/// Every building block of a hand-made fusion (`fusion::does`) does its thing in a match, on a
/// tower that throws, one that blasts and one that hits its target at once.
#[test]
fn every_building_block_shows_in_a_match() {
    let piece = |every: f32| serde_json::json!({"count": 3, "damage": 0.1, "every": every, "seconds": 4, "pierce": 9});
    let effect = |id: &'static str| -> Box<dyn Fn(&Game) -> bool> { Box::new(move |g| g.bloons.iter().any(|b| b.has_effect(id))) };
    let shot = |f: fn(&crate::data::Proj) -> bool| -> Box<dyn Fn(&Game) -> bool> { Box::new(move |g| g.projectiles.iter().any(|p| f(&p.spec))) };
    type Seen = Box<dyn Fn(&Game) -> bool>;
    let blocks: Vec<(&str, serde_json::Value, Seen)> = vec![
        ("burn", serde_json::json!([0.1, 3]), effect("FusionBurn2")),
        ("freeze", serde_json::json!(1), effect("FusionFreeze2")),
        ("stun", serde_json::json!(1), effect("FusionStun2")),
        ("slow", serde_json::json!([0.5, 2]), effect("FusionSlow2")),
        ("brittle", serde_json::json!([1, 2]), effect("FusionBrittle2")),
        ("knock", serde_json::json!(1), effect("Knockback")),
        ("blast", serde_json::json!({"damage": 0.1, "radius": 37}), shot(|p| p.radius == 37.0 && p.speed == 0.0)),
        ("wave", serde_json::json!({"damage": 0.1, "radius": 33, "every": 0.5}), shot(|p| p.radius == 33.0 && p.speed > 0.0)),
        ("field", serde_json::json!({"damage": 0.1, "radius": 31, "seconds": 2}), shot(|p| p.radius == 31.0 && p.clear_hits.is_some())),
        ("shards", piece(0.0), shot(|p| p.speed == 320.0)),
        ("leave", piece(0.0), shot(|p| p.speed == 0.0 && p.radius == 5.0 && p.lifespan >= 4.0)),
        ("hunters", piece(0.5), shot(|p| p.speed == 220.0 && p.seek.is_some())),
        ("bolt", piece(0.5), shot(|p| p.speed == 900.0 && p.retarget.is_some())),
    ];
    for base in ["DartMonkey", "BombShooter", "SniperMonkey"] {
        for (name, value, seen) in &blocks {
            let hand = serde_json::json!({ *name: value });
            // (That Farm upgrade does nothing the merge knows, so nothing covers them.)
            let mut g = test_data::game_with(&serde_json::json!({"upgrades": {"BananaFarm": [[], [], [hand]]}}));
            let a = put(&mut g, base, [0; 3], A);
            let b = put(&mut g, "BananaFarm", [0, 0, 1], B);
            assert!(g.fuse_towers(a, b, None));
            run(&mut g, 97);
            send(&mut g, "Ceramic", 20);
            let mut found = false;
            for _ in 0..900 {
                g.step();
                found |= seen(&g);
                drain(&mut g);
            }
            assert!(found, "{name} on {base}");
        }
    }
}

/// The list of upgrades only fills in what the general merge doesn't find; the game's numbers win.
#[test]
fn the_list_fills_in_and_never_doubles() {
    let build = |list: serde_json::Value, tiers: [u8; 3]| {
        let mut g = test_data::game_with(&serde_json::json!({"upgrades": {"IceMonkey": [list, [], []]}}));
        let a = put(&mut g, "TackShooter", [0; 3], A);
        let b = put(&mut g, "IceMonkey", tiers, B);
        g.fuse_towers(a, b, None);
        run(&mut g, 97);
        let w = g.tier(0).unwrap().attacks[0].weapons[0].clone();
        (w.projectile.pierce, w.projectile.radius, w.projectile.effects.len(), g.towers[0].fusion.as_ref().unwrap().name.clone())
    };
    let none = build(serde_json::json!([]), [1, 0, 0]);
    let some = build(serde_json::json!([{"pierce": 7, "size": 1.5, "freeze": 2}]), [1, 0, 0]);
    let changes = |t: [u8; 3]| {
        let g = test_data::game();
        let get = |n: &str, t: [u8; 3]| g.tower_tiers[def(&g, n)].as_ref()?.by_tiers(t).cloned();
        crate::fusion::changes::diff(&get("IceMonkey", [t[0] - 1, 0, 0]).unwrap(), &get("IceMonkey", t).unwrap())
    };
    let real = changes([1, 0, 0]);
    let has = |f: fn(&crate::fusion::changes::Change) -> bool| real.iter().any(f);
    use crate::fusion::changes::Change;
    assert_eq!(some.0 > none.0, !has(|c| matches!(c, Change::Pierce(_))), "{none:?} {some:?}");
    assert_eq!(some.1 > none.1, !has(|c| matches!(c, Change::Size(_))), "{none:?} {some:?}");
    assert_eq!(some.2 > none.2, !has(|c| matches!(c, Change::Effect(e) if e.kind == "freeze")), "{none:?} {some:?}");
    // The newest big upgrade gives the name; the made-up one is called "IceMonkey 02".
    let big = build(serde_json::json!([]), [3, 0, 0]);
    assert_eq!(big.3.as_deref(), Some("Ice Monkey 02 Tack Shooter"));
}
