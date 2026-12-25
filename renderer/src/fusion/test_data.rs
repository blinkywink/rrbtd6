//! Made-up towers for the fusion tests: every kind of attack the merge has to fit (thrown, a
//! ring, a blast round the tower, put on its target, a shell, a plane, traps, a brewer, a farm,
//! a village, builders), five tiers on each path. The ids are the game's so a mod's recipes can
//! be tried on them; every number and upgrade here is invented.
use crate::data::GameData;
use serde_json::{json, Value};

const FIXTURE: &str = include_str!("../../fixtures/determinism/game.json");

fn shot(damage: f32, pierce: f32, speed: f32, life: f32) -> Value {
    json!({"pierce":pierce,"radius":3,"damage":damage,"immune":0,"speed":speed,"lifespan":life})
}
fn blast(damage: f32, pierce: f32, radius: f32) -> Value {
    json!({"pierce":pierce,"radius":radius,"damage":damage,"immune":0,"speed":0,"lifespan":0.05})
}
fn weapon(rate: f32, emission: Value, projectile: Value) -> Value {
    json!({"rate":rate,"emission":emission,"projectile":projectile,"crit":null})
}
fn attack(name: &str, range: f32, weapons: Vec<Value>) -> Value {
    json!({"model_name":name,"range":range,"camo":false,"weapons":weapons})
}
fn single() -> Value {
    json!({"kind":"Single"})
}
fn ring(n: u32) -> Value {
    json!({"kind":"Arc","count":n,"angle":360.0})
}
fn tier(range: f32, attacks: Vec<Value>) -> Value {
    json!({"range":range,"attacks":attacks})
}
fn slow(id: &str, mult: f32, life: f32) -> Value {
    json!({"kind":"slow","id":id,"mult":mult,"lifespan":life,"layers":1})
}
fn freeze(life: f32) -> Value {
    json!({"kind":"freeze","id":"Ice","mult":0.0,"lifespan":life,"layers":1})
}
fn dot(id: &str, damage: f32, every: f32, life: f32) -> Value {
    json!({"kind":"dot","id":id,"damage":damage,"interval":every,"lifespan":life,"layers":1})
}
fn sub(name: &str, t: Value) -> Value {
    json!({"name":name,"tier":t,"expires":true,"lifespan":10.0,"radius":4.0,"id":name})
}

/// The shot upgrades act on: the main weapon's, or for a shell what comes out of it.
fn main(t: &mut Value) -> &mut Value {
    &mut t["attacks"][0]["weapons"][0]
}
fn hit(t: &mut Value) -> &mut Value {
    let p = &mut main(t)["projectile"];
    if p["no_hit"] == true { &mut p["on_exhaust"][0]["projectile"] } else { p }
}
fn times(v: &mut Value, by: f32) {
    *v = json!(v.as_f64().unwrap_or(1.0) * by as f64);
}
fn plus(v: &mut Value, by: f32) {
    // (Counts stay whole numbers.)
    let x = v.as_f64().unwrap_or(0.0) + by as f64;
    *v = if x.fract() == 0.0 && x >= 0.0 { json!(x as u64) } else { json!(x) };
}
fn push(v: &mut Value, x: Value) {
    match v.as_array_mut() {
        Some(a) => a.push(x),
        None => *v = json!([x]),
    }
}

/// One made-up upgrade, in words: "rate .8", "pierce 2", "burst 3 12".
fn upgrade(t: &mut Value, text: &str) {
    for part in text.split(';').map(str::trim) {
        let w: Vec<&str> = part.split_whitespace().collect();
        let n = |i: usize| w.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(1.0);
        match w[0] {
            "rate" => times(&mut main(t)["rate"], n(1)),
            "damage" => plus(&mut hit(t)["damage"], n(1)),
            "pierce" => plus(&mut hit(t)["pierce"], n(1)),
            "speed" => times(&mut hit(t)["speed"], n(1)),
            "size" => times(&mut hit(t)["radius"], n(1)),
            "range" => {
                times(&mut t["range"], n(1));
                times(&mut t["attacks"][0]["range"], n(1));
            }
            "shots" => plus(&mut main(t)["emission"]["count"], n(1)),
            "fan" => main(t)["emission"] = json!({"kind":"Arc","count":n(1) as u32,"angle":n(2)}),
            "camo" => t["attacks"][0]["camo"] = json!(true),
            "lead" => hit(t)["immune"] = json!(0),
            "seek" => hit(t)["seek"] = json!({"distance":999,"turn_rate":360,"max_angle":360,"new_targets":true}),
            "bounce" => hit(t)["retarget"] = json!({"distance":80,"max_bounces":n(1) as u32,"delay":0.0,"expire_if_none":true}),
            "knock" => hit(t)["knockback"] = json!({"lightMultiplier":1.0,"heavyMultiplier":0.5,"moabMultiplier":0.1,"lifespan":n(1)}),
            "crit" => main(t)["crit"] = json!({"damage":n(1),"lower":3,"upper":5}),
            "moabs" => push(&mut hit(t)["tag_mods"], json!({"tag":"Moabs","mult":1.0,"add":n(1)})),
            "burn" => push(&mut hit(t)["effects"], dot("Burn", n(1), 0.5, n(2))),
            "slow" => push(&mut hit(t)["effects"], slow("Glue", n(1), n(2))),
            "freeze" => hit(t)["effects"][0]["lifespan"] = json!(n(1)),
            "moabfreeze" => hit(t)["effects"][0]["moabs"] = json!(true),
            "burst" => push(&mut hit(t)["on_contact"], json!({"projectile":blast(n(1), 20.0, n(2)),"emission":single()})),
            "shards" => push(&mut hit(t)["on_contact"], json!({"projectile":shot(1.0, 2.0, 300.0, 0.3),"emission":ring(n(1) as u32)})),
            "second" => {
                let mut p = shot(n(2), 3.0, 350.0, 0.6);
                p["display"] = json!("second");
                push(&mut t["attacks"], attack(w[3], 60.0, vec![weapon(n(1), single(), p)]));
            }
            "alt" => main(t)["alternate"] = json!({"interval":n(1) as u32,"projectile":blast(n(2), 30.0, 15.0),"emission":single()}),
            "zone" => push(&mut t["zones"], json!({"radius":n(2),"bind":false,"offset":0.0,"scale":n(1),"id":"Cold","camo":true})),
            "ability" => push(&mut t["abilities"], json!({"name":w[1],"model":w[1],"cooldown":n(2),"attack_pos":0,"activate":[{"lifespan":2.0,"one_shot":false,"turn_off_existing":false,"attacks":[attack(&format!("Ability{}", w[1]), 80.0, vec![weapon(0.1, ring(8), shot(2.0, 5.0, 300.0, 0.4))])]}]})),
            "morph" => push(&mut t["abilities"], json!({"name":"Morph","model":"Morph","cooldown":60.0,"attack_pos":0,"leak_mult":0.0,"custom_tag":"x"})),
            "support" => push(&mut t["supports"], json!({"kind":w[1],"mult":n(2),"add":n(3),"id":format!("S{}", w[1]),"global":false,"radius":40.0,"self":false,"stacks":1,"sets":[]})),
            "cash" => plus(&mut t["round_cash"], n(1)),
            "farm" => plus(&mut t["attacks"][0]["weapons"][0]["per_round"], n(1)),
            "discount" => push(&mut t["discount_zones"], json!({"mult":n(1),"stack_limit":1,"group":"D","affect_self":false,"tier_cap":3,"tier_min":0,"bases":[],"global":false,"buff_name":"","buff_max":0,"upgrade_id":"d"})),
            "sentry" => push(&mut t["attacks"], attack("Build", 40.0, vec![weapon(n(1), single(), json!({"pierce":1,"radius":3,"damage":0,"immune":0,"speed":0,"lifespan":0.1,"no_hit":true,"create_tower":[sub("Sentry", tier(40.0, vec![attack("Sentry", 40.0, vec![weapon(0.4, single(), shot(n(2), 2.0, 400.0, 0.4))])]))]}))])),
            "brew" => push(&mut t["attacks"], json!({"model_name":format!("Brew{}", w[1]),"range":40.0,"camo":false,"weapons":[weapon(8.0, single(), json!({"pierce":1,"radius":3,"damage":0,"immune":0,"speed":300,"lifespan":1.0}))],
                "brew":{"kind":"berserk","id":w[1],"shots":25,"max_count":25,"lifespan":5.0,"damage":n(2),"pierce":n(3),"rate":n(4),"range":0.1,"replaces":[],"tag_mods":[],"ignore":[]}})),
            "strange" => t["water_range"] = json!(1.2),
            x => panic!("no made-up upgrade {x}"),
        }
    }
}

fn plane(pattern: &str) -> Value {
    json!({"display":null,"speed":80.0,"accel":100.0,"slowdown":20.0,"turn":120.0,
        "patterns":[{"mode":pattern,"rx":60.0,"ry":60.0},{"mode":"Centered","rx":90.0,"ry":60.0,"use_tower":false}]})
}

type Tower = (&'static str, f64, Value, [[&'static str; 5]; 3]);

fn towers() -> Vec<Tower> {
    let mut ice = blast(1.0, 40.0, 20.0);
    ice["effects"] = json!([freeze(1.5)]);
    ice["exclude_tags"] = json!(["Moabs"]);
    let mut sniper = shot(2.0, 1.0, 0.0, 0.05);
    sniper["instant"] = json!(true);
    sniper["only_target"] = json!(true);
    let shell = json!({"pierce":1,"radius":1,"damage":0,"immune":0,"speed":0,"lifespan":0.6,"no_hit":true,"arrive":{"time":0.5,"expire":true,"filter_moving":false},
        "on_exhaust":[{"projectile":blast(1.0, 40.0, 18.0),"emission":single()}]});
    let bomb = {
        let mut p = shot(0.0, 1.0, 300.0, 1.0);
        p["on_contact"] = json!([{"projectile":blast(1.0, 14.0, 12.0),"emission":single()}]);
        p["immune"] = json!(4);
        p
    };
    let mut spikes = shot(1.0, 5.0, 0.0, 50.0);
    spikes["round_time"] = json!(true);
    spikes["arrive"] = json!({"time":0.2,"expire":false,"filter_moving":false});
    let spike_attack = {
        let mut a = attack("Spikes", 34.0, vec![weapon(2.0, single(), spikes)]);
        a["track_target"] = json!(1.0);
        a["targets"] = json!(["Track"]);
        a
    };
    let mut farm = attack("Bananas", 30.0, vec![weapon(4.0, single(), json!({"pierce":1,"radius":3,"damage":0,"immune":0,"speed":0,"lifespan":15.0,"cash":{"min":20.0,"max":20.0}}))]);
    farm["fire_without_target"] = json!(true);
    farm["random_position"] = json!([10.0, 25.0]);
    farm["weapons"][0]["per_round"] = json!(4);
    let mut ace = tier(20.0, vec![{
        let mut a = attack("Guns", 9999.0, vec![weapon(1.5, ring(8), shot(1.0, 5.0, 300.0, 0.6))]);
        a["weapons"][0]["from_air"] = json!(true);
        a["fire_without_target"] = json!(true);
        a
    }]);
    ace["air"] = plane("Circle");
    let mut boomer = shot(1.0, 4.0, 200.0, 1.0);
    boomer["path"] = json!({"points":[[0,0],[15,30],[0,60],[-15,30],[0,0]],"speed":150.0,"destroy_at_end":true});
    let glue = {
        let mut p = shot(0.0, 1.0, 300.0, 0.6);
        p["effects"] = json!([slow("Glue", 0.5, 8.0)]);
        p["effects"][0]["glue"] = json!(1);
        p
    };
    vec![
        ("DartMonkey", 200.0, tier(32.0, vec![attack("Darts", 32.0, vec![weapon(0.95, single(), shot(1.0, 2.0, 400.0, 0.25))])]), [
            ["pierce 1", "pierce 2", "damage 1; pierce 20; rate 1.2", "damage 2; moabs 3", "damage 20; pierce 100; shards 6"],
            ["rate .85", "rate .8", "fan 3 20", "ability Fans 50", "ability Fans2 45; rate .5"],
            ["range 1.2", "camo; pierce 1", "damage 2; range 1.2", "rate .5; damage 1", "crit 50; damage 6"],
        ]),
        ("TackShooter", 280.0, tier(23.0, vec![attack("Tacks", 23.0, vec![weapon(1.4, ring(8), shot(1.0, 1.0, 200.0, 0.12))])]), [
            ["rate .75", "rate .75", "damage 1; lead", "burn 1 2; rate .4", "burn 5 4; second 4 700 Meteor; damage 4"],
            ["range 1.15", "range 1.15; pierce 1", "speed 1.2; size 2; pierce 3", "ability Storm 20", "ability Storm2 20; pierce 8; size 1.5"],
            ["shots 2", "shots 2", "shots 4; rate .8", "rate .5", "rate .5; damage 1; pierce 2"],
        ]),
        ("IceMonkey", 400.0, tier(20.0, vec![attack("Freeze", 20.0, vec![weapon(2.4, single(), ice)])]), [
            ["freeze 2", "damage 1; lead", "shards 4", "slow .75 3; damage 1", "damage 30; moabs 50"],
            ["rate .75", "freeze 2.5; rate .8", "zone .6 40", "ability Snow 60; size 1.4", "ability Zero 40; damage 2"],
            ["size 1.3; range 1.3", "slow .5 4", "second 1 3 Icicles", "moabfreeze; damage 4", "damage 40; rate .5; moabs 30"],
        ]),
        ("BombShooter", 500.0, tier(40.0, vec![attack("Bombs", 40.0, vec![weapon(1.5, single(), bomb)])]), [
            ["size 1.4", "damage 1; pierce 10", "burst 2 25", "knock 1", "burst 60 40; knock 2"],
            ["rate .75", "speed 1.5; rate .7", "moabs 18", "moabs 30; ability Blow 30", "moabs 100; rate .4"],
            ["range 1.2", "shards 8", "shards 12", "burst 4 20", "burst 20 25; shards 16"],
        ]),
        ("GlueGunner", 220.0, tier(46.0, vec![attack("Glue", 46.0, vec![weapon(1.0, single(), glue)])]), [
            ["slow .5 12", "burn 1 10", "burn 2 10", "burn 10 10", "burn 100 10; burst 50 20"],
            ["pierce 1", "burst 0 10; pierce 5", "rate .3", "ability Strike 30", "ability Strike2 30; support damage 0 2"],
            ["slow .4 10", "slow .3 12", "slow .2 14; damage 1", "moabs 5; slow .15 14", "damage 10; slow .1 20; moabs 60"],
        ]),
        ("SniperMonkey", 350.0, tier(9999.0, vec![attack("Rifle", 9999.0, vec![weapon(1.6, single(), sniper)])]), [
            ["damage 2", "damage 3; lead", "damage 13", "slow .5 2; damage 10", "damage 250; slow .1 4"],
            ["camo", "shards 5", "bounce 3", "cash 100", "cash 400; rate .4; bounce 10"],
            ["rate .7", "rate .7", "rate .35", "rate .5; damage 2", "rate .4; damage 2; crit 20"],
        ]),
        ("MonkeyAce", 800.0, ace, [
            ["rate .75", "shots 4", "second .8 18 Missiles", "shots 4; rate .6", "damage 10; rate .4"],
            ["second 3 2 Pineapple", "camo", "burst 10 25", "ability Zero0 45; burst 30 30", "ability Tsar 40; burst 300 40; slow .3 5"],
            ["pierce 3", "strange", "seek; pierce 5", "rate .1; second .3 5 Bombs", "damage 3; pierce 10; shots 8"],
        ]),
        ("MortarMonkey", 600.0, tier(9999.0, vec![attack("Shells", 9999.0, vec![weapon(2.0, single(), shell)])]), [
            ["size 1.3", "damage 1; pierce 10", "damage 3; size 1.3", "damage 10; burst 5 40", "damage 200; size 1.5"],
            ["rate .7", "rate .7", "rate .4", "ability Pop 60; rate .5", "rate .4; damage 4"],
            ["size 1.1", "burn 1 4", "lead; damage 1", "burn 30 4; moabs 5", "burn 100 6; burst 20 40"],
        ]),
        ("BoomerangMonkey", 315.0, tier(43.0, vec![attack("Rangs", 43.0, vec![weapon(1.2, single(), boomer)])]), [
            ["pierce 4", "pierce 5", "bounce 10; pierce 20", "damage 2", "damage 10; second .5 10 Orbit"],
            ["rate .75", "rate .8", "rate .3", "ability Turbo 45", "damage 5; rate .5"],
            ["range 1.2", "damage 1", "second 3 5 Kylie", "knock 1; moabs 10", "moabs 100; damage 5"],
        ]),
        ("SpikeFactory", 1000.0, tier(34.0, vec![spike_attack]), [
            ["pierce 5", "damage 1; lead", "burst 8 14", "damage 10; moabs 20", "damage 50; pierce 50"],
            ["rate .8", "rate .8; damage 1", "moabs 5", "ability Carpet 40", "ability Carpet2 30; rate .4"],
            ["range 1.2", "strange", "rate .9; pierce 5", "crit 10", "damage 8; pierce 20"],
        ]),
        ("Alchemist", 550.0, tier(45.0, vec![attack("Potion", 45.0, vec![weapon(2.0, single(), {
            let mut p = shot(0.0, 1.0, 250.0, 1.0);
            p["on_contact"] = json!([{"projectile":{"pierce":15,"radius":12,"damage":1,"immune":0,"speed":0,"lifespan":0.05,"effects":[dot("Acid", 1.0, 1.0, 4.0)]},"emission":single()}]);
            p
        })])]), [
            ["size 1.3", "brew Acid 0 0 1", "brew Berserk 1 2 .9", "brew Strong 2 4 .7", "brew Perma 4 8 .5; damage 2"],
            ["burn 2 4", "moabs 4", "burst 5 20", "ability Form 60", "morph; damage 10"],
            ["rate .8", "strange", "cash 50", "cash 200; damage 2", "cash 1000; damage 20"],
        ]),
        ("EngineerMonkey", 400.0, tier(40.0, vec![attack("Nails", 40.0, vec![weapon(0.7, single(), shot(1.0, 3.0, 350.0, 0.3))])]), [
            ["sentry 8 1", "rate .8", "sentry 6 3", "damage 1; rate .7", "sentry 2 30"],
            ["range 1.2", "pierce 5", "slow .5 2", "ability Clock 45", "ability Clock2 40; rate .4"],
            ["pierce 3", "knock .5", "fan 3 30", "ability Trap 40; cash 60", "cash 400; damage 6"],
        ]),
        ("BananaFarm", 1250.0, tier(30.0, vec![farm]), [
            ["farm 2", "farm 2", "farm 8", "cash 600", "cash 3000"],
            ["strange", "cash 40", "cash 200", "cash 500", "cash 4000"],
            ["strange", "strange", "cash 160", "cash 700", "discount .9; cash 800"],
        ]),
        ("MonkeyVillage", 1200.0, tier(40.0, vec![]), [
            ["support range .1 0", "support rate .85 0", "support pierce 0 1", "support damage 0 1", "support damage 0 5; support rate .7 0"],
            ["support camo 0 0", "strange", "support immune 0 0", "ability Arms 45", "ability Arms2 40; support rate .5 0"],
            ["discount .9", "discount .85", "cash 100", "cash 500", "cash 2000; discount .7"],
        ]),
    ]
}

fn upgrades_of(name: &str) -> Vec<Value> {
    (0..3).flat_map(|p| (0..5).map(move |k| (p, k))).map(|(p, k)| json!({"name":format!("{name} {p}{k}"),"cost":200 * (k + 1) * (k + 1),"path":p,"tier":k})).collect()
}

/// The made-up game.json (the determinism fixture's map, bloons and rounds, with more bloons of
/// the tough kinds in the later ones).
pub fn json() -> Value {
    let mut d: Value = serde_json::from_str(FIXTURE).expect("fixture");
    d["towers"] = json!({});
    d["tower_tiers"] = json!({});
    d["shop"] = json!([]);
    d["power_towers"] = json!({});
    d["start"] = json!({"cash": 10_000_000, "lives": 100_000});
    for (name, cost, base, paths) in towers() {
        let mut tiers = json!({});
        for a in 0..=5usize {
            for b in 0..=5usize {
                for c in 0..=5usize {
                    let k = [a, b, c];
                    if k.iter().filter(|&&x| x > 0).count() > 2 || k.iter().filter(|&&x| x > 2).count() > 1 {
                        continue;
                    }
                    let mut t = base.clone();
                    for p in 0..3 {
                        for up in &paths[p][..k[p]] {
                            upgrade(&mut t, up);
                        }
                    }
                    tiers[format!("{a}{b}{c}")] = t;
                }
            }
        }
        d["towers"][name] = json!({"cost":cost,"range":base["range"],"radius":6.0,"icon":""});
        d["tower_tiers"][name] = json!({"tiers":tiers,"upgrades":upgrades_of(name)});
        push(&mut d["shop"], json!({"id":name,"cost":cost,"set":1,"hero":false,"icon":null}));
    }
    // A made-up hero: levels on path 0.
    let mut levels = json!({});
    for l in 1..=6u32 {
        let mut t = tier(40.0 + l as f32, vec![attack("Bow", 40.0 + l as f32, vec![weapon(1.0 / l as f32, single(), shot(l as f32, 2.0 + l as f32, 400.0, 0.4))])]);
        if l >= 3 {
            upgrade(&mut t, "ability Volley 30");
        }
        if l >= 5 {
            upgrade(&mut t, "seek");
        }
        levels[format!("{l}00")] = t;
    }
    d["towers"]["Quincy"] = json!({"cost":500,"range":41.0,"radius":6.0,"icon":""});
    d["tower_tiers"]["Quincy"] = json!({"tiers":levels,"upgrades":(2..=6).map(|l| json!({"name":format!("Quincy {l}"),"cost":100 * l,"path":0,"tier":l - 1})).collect::<Vec<_>>(),
        "hero":{"xp_scale":1.0,"cost_per_xp":1.0,"levels":(2..=6).map(|l| json!({"level":l,"name":format!("Quincy {l}"),"xp":200 * l})).collect::<Vec<_>>()}});
    push(&mut d["shop"], json!({"id":"Quincy","cost":500,"set":1,"hero":true,"icon":null}));
    d
}

pub fn names() -> Vec<String> {
    towers().iter().map(|t| t.0.to_string()).chain(["Quincy".to_string()]).collect()
}

/// A match on the made-up data with fusion on, its rules from `rules` (a `fusion` edit).
pub fn game_with(rules: &Value) -> crate::game::Game {
    let mut d = json();
    d["fusion"] = rules.clone();
    let mut d: GameData = serde_json::from_value(d).expect("made-up fusion data");
    d.mode = String::new();
    let mut g = crate::game::Game::new(d);
    g.freeplay_seed = 20261225;
    g
}
pub fn game() -> crate::game::Game {
    game_with(&json!({}))
}
