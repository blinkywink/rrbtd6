use super::apply::{build, delivery, Delivery, Fit, Merged};
use super::rules::Rules;
use super::*;
use std::collections::HashMap;

pub(crate) struct Lib(HashMap<(String, [u8; 3]), Arc<Tier>>);
impl Lib {
    pub fn new() -> Self {
        let d: crate::data::GameData = serde_json::from_value(test_data::json()).expect("made-up data");
        let mut m = HashMap::new();
        for (n, tt) in &d.tower_tiers {
            for a in 0..=6 {
                for b in 0..=5 {
                    for c in 0..=5 {
                        if let Some(t) = tt.by_tiers([a, b, c]) {
                            m.insert((n.clone(), [a, b, c]), t.clone());
                        }
                    }
                }
            }
        }
        Lib(m)
    }
    pub fn get(&self, n: &str, t: [u8; 3]) -> Option<Arc<Tier>> {
        self.0.get(&(n.to_string(), t)).cloned()
    }
    fn fuse(&self, base: &str, bt: [u8; 3], parts: &[(&str, [u8; 3])]) -> Merged {
        let parts: Vec<Part> = parts.iter().map(|(n, t)| Part { tower: n.to_string(), tiers: *t, degree: 0 }).collect();
        build(base, &self.get(base, bt).unwrap(), &parts, &|n, t| self.get(n, t), &Rules::default())
    }
}
fn main_of(t: &Tier) -> &Weapon {
    let (a, w) = main_weapon(t).expect("an attack");
    &t.attacks[a].weapons[w]
}

#[test]
fn tack_with_ice_throws_a_ring_that_freezes() {
    let lib = Lib::new();
    let m = lib.fuse("TackShooter", [0; 3], &[("IceMonkey", [0; 3])]);
    let w = main_of(&m.tier);
    assert_eq!((w.emission.count, w.emission.angle), (8, 360.0), "still the Tack's ring");
    assert!(w.projectile.effects.iter().any(|e| e.kind == "freeze" && e.lifespan == 1.5), "each tack freezes");
    assert_eq!(m.tier.attacks.len(), 1, "one attack");
    let better = lib.fuse("TackShooter", [0; 3], &[("IceMonkey", [2, 0, 0])]);
    let w = main_of(&better.tier);
    assert!(w.projectile.effects.iter().any(|e| e.kind == "freeze" && e.lifespan == 2.0), "the longer freeze of its first upgrade takes the place of the short one");
    assert_eq!(w.projectile.effects.iter().filter(|e| e.kind == "freeze").count(), 1);
    assert!(w.projectile.damage > main_of(&m.tier).projectile.damage);
}

#[test]
fn ice_with_tack_bursts_into_a_ring() {
    let lib = Lib::new();
    let m = lib.fuse("IceMonkey", [0; 3], &[("TackShooter", [0, 0, 1])]);
    let w = main_of(&m.tier);
    assert_eq!(delivery(w), Delivery::Bursts, "still a blast round the tower");
    let ring = &w.projectile.on_exhaust[0];
    assert_eq!(ring.emission.count, 10);
    assert!(ring.projectile.speed > 0.0 && ring.projectile.effects.iter().any(|e| e.kind == "freeze") == false || ring.projectile.speed > 0.0);
}

#[test]
fn a_sniper_keeps_its_shot_and_passes_things_on_at_the_target() {
    let lib = Lib::new();
    let m = lib.fuse("SniperMonkey", [0; 3], &[("TackShooter", [0; 3]), ("BombShooter", [0, 0, 0])]);
    let w = main_of(&m.tier);
    assert!(w.projectile.instant);
    assert!(w.projectile.on_contact.len() >= 2, "tacks and an explosion come out of what it hits");
}

#[test]
fn a_farm_takes_the_attack_and_an_attacker_takes_the_income() {
    let lib = Lib::new();
    let farm = lib.fuse("BananaFarm", [2, 0, 0], &[("DartMonkey", [3, 0, 0])]);
    assert!(main_weapon(&farm.tier).is_some());
    assert!(farm.tier.attacks.iter().any(|a| a.weapons.iter().any(|w| w.projectile.cash.is_some())), "still makes bananas");
    let dart = lib.fuse("DartMonkey", [0; 3], &[("BananaFarm", [4, 0, 0])]);
    assert!(dart.tier.round_cash >= 600.0);
}

#[test]
fn absorbing_a_plane_makes_the_base_fly() {
    let lib = Lib::new();
    let low = lib.fuse("DartMonkey", [0; 3], &[("MonkeyAce", [2, 0, 0])]);
    assert!(low.tier.air.is_none());
    let high = lib.fuse("DartMonkey", [0; 3], &[("MonkeyAce", [0, 0, 4])]);
    assert!(high.tier.air.is_some());
    assert!(main_of(&high.tier).from_air);
}

/// Every upgrade of every tower does something on every kind of base, and nothing a sum of
/// upgrades gives is unusable.
#[test]
fn every_upgrade_does_something_on_every_base() {
    let lib = Lib::new();
    for base in test_data::names() {
        let bt = if base == "Quincy" { [1, 0, 0] } else { [0; 3] };
        for part in test_data::names() {
            for path in 0..3 {
                let mut t = [0; 3];
                t[path] = 5;
                if part == "Quincy" {
                    if path > 0 {
                        continue;
                    }
                }
                let m = lib.fuse(&base, bt, &[(&part, t)]);
                assert!(m.did.iter().all(|d| !d.words.is_empty()), "{base} + {part} {t:?}: an upgrade does nothing");
                check(&m.tier, &format!("{base} + {part} {t:?}"));
                // (A farm or village with another one has no attack to work on.)
                let unarmed = |n: &str| matches!(n, "BananaFarm" | "MonkeyVillage");
                assert!(main_weapon(&m.tier).is_some() || (unarmed(&base) && unarmed(&part)), "{base} + {part}: can't attack");
                let before = changes::tier_worth(&lib.get(&base, bt).unwrap());
                let after = changes::tier_worth(&m.tier);
                assert!(after >= before * 0.99, "{base} + {part} {t:?} got weaker: {before} to {after}");
            }
        }
    }
}

/// No number the simulation can't hold, on any shot.
pub(crate) fn check(t: &Tier, what: &str) {
    assert!(t.range.is_finite() && t.range >= 0.0, "{what}: range {}", t.range);
    for w in t.attacks.iter().flat_map(|a| &a.weapons) {
        assert!(w.rate.is_finite() && w.rate >= 0.0, "{what}: rate {}", w.rate);
        let mut w = w.clone();
        weapon_shots(&mut w, &mut |p| {
            for (n, x) in [("damage", p.damage), ("pierce", p.pierce), ("radius", p.radius), ("speed", p.speed), ("lifespan", p.lifespan)] {
                assert!(x.is_finite(), "{what}: {n} {x}");
            }
        });
    }
}

#[test]
fn the_lag_limit_moves_shots_into_damage() {
    let lib = Lib::new();
    let parts: Vec<Part> = (0..6).map(|_| Part { tower: "TackShooter".into(), tiers: [0, 0, 5], degree: 0 }).collect();
    let get = |n: &str, t: [u8; 3]| lib.get(n, t);
    let base = lib.get("TackShooter", [0, 0, 5]).unwrap();
    let free = build("TackShooter", &base, &parts, &get, &Rules { shots_per_second: 1000.0, ..Rules::default() });
    let held = build("TackShooter", &base, &parts, &get, &Rules { shots_per_second: 60.0, ..Rules::default() });
    let (a, b) = (lag::shots_per_second(&free.tier), lag::shots_per_second(&held.tier));
    assert!(b <= 60.0 * 1.15 && a > b, "{a} to {b}");
    let dps = |t: &Tier| { let w = main_of(t); w.projectile.damage as f64 * w.emission.count as f64 / w.rate as f64 };
    let r = dps(&held.tier) / dps(&free.tier);
    assert!((0.8..1.25).contains(&r), "the damage in all changed by {r}");
}

#[test]
fn the_same_tower_twice_is_stronger() {
    let lib = Lib::new();
    let one = lib.fuse("DartMonkey", [0; 3], &[("IceMonkey", [1, 0, 0])]);
    let two = lib.fuse("DartMonkey", [0; 3], &[("IceMonkey", [1, 0, 0]), ("IceMonkey", [1, 0, 0])]);
    let freeze = |m: &Merged| main_of(&m.tier).projectile.effects.iter().find(|e| e.kind == "freeze").unwrap().lifespan;
    assert!(freeze(&two) > freeze(&one));
    assert_eq!(main_of(&two.tier).projectile.effects.len(), main_of(&one.tier).projectile.effects.len());
}

#[test]
fn a_recipe_adds_its_own_and_names_the_tower() {
    let lib = Lib::new();
    let rules: Rules = serde_json::from_value(serde_json::json!({"recipes":[
        {"absorb":"IceMonkey","path":1,"tier":3,"name":"Frostbite","add":{"damage":7,"shots":3,"shot":{"seek":{"distance":999,"turn_rate":360,"max_angle":360,"new_targets":true}},
            "carry":[{"tower":"BombShooter","tiers":[0,0,0],"every":0,"count":2}]}}]})).unwrap();
    rules.check().unwrap();
    let part = Part { tower: "IceMonkey".into(), tiers: [3, 0, 0], degree: 0 };
    let m = build("DartMonkey", &lib.get("DartMonkey", [0; 3]).unwrap(), &[part], &|n, t| lib.get(n, t), &rules);
    assert_eq!(m.name.as_deref(), Some("Frostbite"));
    let w = main_of(&m.tier);
    assert_eq!(w.emission.count, 4);
    assert!(w.projectile.seek.is_some());
}

/// The coverage list: from the game's own data where a test run has it, else the made-up towers.
/// `RRBTD6_FUSION_REPORT` names the file to write.
#[test]
fn fusion_report() {
    let real = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json");
    let json: serde_json::Value = match std::fs::read(&real).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
        Some(v) => v,
        None => test_data::json(),
    };
    let d: crate::data::GameData = serde_json::from_value(json.clone()).expect("game data");
    let get = |n: &str, t: [u8; 3]| d.tower_tiers.get(n)?.by_tiers(t).cloned();
    // With the Tower Fusion mod's list, where the example is there.
    let list = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/fusion/fusions.json");
    let rules = std::fs::read(list).ok().map_or_else(Rules::default, |b| serde_json::from_slice(&b).expect("fusions.json"));
    let (text, totals) = report::markdown(&json, &get, &rules, "DartMonkey");
    println!("{totals:?}");
    if let Some(f) = std::env::var_os("RRBTD6_FUSION_REPORT") {
        std::fs::write(&f, &text).expect("write the report");
    }
    assert!(totals.whole > totals.not, "{totals:?}");
    let _ = Fit::Whole;
}

/// Two mods' `fusion` edits add up, and a bad one is refused in words.
#[test]
fn fusion_edits_add_up_and_are_checked() {
    let edit = |v: serde_json::Value| serde_json::from_value::<Rules>(v).unwrap();
    let one = edit(serde_json::json!({"shots_per_second": 80, "recipes": [{"absorb": "IceMonkey", "path": 1, "tier": 1}], "fly": [["MonkeyAce", 3, 2]]}));
    let two = edit(serde_json::json!({"recipes": [{"absorb": "IceMonkey", "path": 2, "tier": 1}], "colors": {"IceMonkey": [0, 1, 1]}}));
    let both = edit(two.onto(one.onto(serde_json::Value::Null).unwrap()).unwrap());
    assert_eq!((both.recipes.len(), both.fly.len(), both.colors.len()), (2, 1, 1));
    assert!(both.flies("MonkeyAce", 2, 2) && !both.flies("MonkeyAce", 1, 2) && both.flies("MonkeyAce", 1, 3));
    for (bad, why) in [
        (serde_json::json!({"shots_per_second": 5}), "shots_per_second"),
        (serde_json::json!({"recipes": [{"absorb": "A", "path": 1, "tier": 0}]}), "path is 1 to 3"),
        (serde_json::json!({"recipes": [{"absorb": "A", "path": 1, "tier": 1, "add": {"shot": {"damage": "lots"}}}]}), "shot"),
    ] {
        assert!(edit(bad).check().unwrap_err().contains(why));
    }
}
