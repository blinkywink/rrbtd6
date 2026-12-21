//! In-process fuzzing of the game's own readers of outside data: saved games (read, converted
//! and loaded into a match), Custom match presets, mod manifests with their content edits applied
//! to game data, the community index (its meta, chunks and a challenge code's answer) and challenge
//! codes. The game is a program with no library, so cargo-fuzz (fuzz/, for the co-op crate) can't
//! link these: here each reader gets inputs mutated from valid seeds, byte-wise and JSON-aware
//! (a value swapped for an odd one: huge, negative, NaN-like, deeply nested, a long string).
//!
//! Every input must return without a panic and within a time limit; a failing input is written
//! to `target/fuzz-inputs/` and named in the failure, to be kept as a regression test below.
//! RRBTD6_FUZZ_ITERS: inputs per reader (default 400, CI); RRBTD6_FUZZ_SEED: the run's seed.
use crate::game::Game;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// One input may take this long (a debug build; the real readers take microseconds).
const SLOW: Duration = Duration::from_secs(3);

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Values that break readers: limits, wrong types, nesting, size.
fn odd_value(r: &mut Rng) -> Value {
    match r.below(16) {
        0 => Value::Null,
        1 => json!(-1),
        2 => json!(u64::MAX),
        3 => json!(i64::MIN),
        4 => json!(1e308),
        5 => json!(-1e308),
        6 => json!(0.5),
        7 => json!(""),
        8 => json!("x".repeat(20_000)),
        9 => json!([]),
        10 => json!({}),
        11 => json!(true),
        12 => {
            let mut v = json!(1);
            for _ in 0..100 {
                v = json!([v]);
            }
            v
        }
        13 => json!("../../etc/passwd"),
        14 => json!(4_294_967_296u64),
        _ => json!(255),
    }
}

/// A JSON-aware mutation: one value somewhere in the tree replaced, removed or duplicated.
fn mutate_value(v: &mut Value, r: &mut Rng, depth: u32) {
    let descend = depth < 12 && r.below(3) != 0;
    match v {
        Value::Object(m) if !m.is_empty() => {
            let keys: Vec<String> = m.keys().cloned().collect();
            let k = &keys[r.below(keys.len())];
            if descend {
                mutate_value(m.get_mut(k).unwrap(), r, depth + 1);
            } else if r.below(4) == 0 {
                m.remove(k);
            } else {
                m.insert(k.clone(), odd_value(r));
            }
        }
        Value::Array(a) if !a.is_empty() => {
            let i = r.below(a.len());
            if descend {
                mutate_value(&mut a[i], r, depth + 1);
            } else {
                match r.below(4) {
                    0 => {
                        a.remove(i);
                    }
                    1 => {
                        let x = a[i].clone();
                        for _ in 0..r.below(50) + 1 {
                            a.push(x.clone());
                        }
                    }
                    _ => a[i] = odd_value(r),
                }
            }
        }
        _ => *v = odd_value(r),
    }
}

/// A byte-wise mutation.
fn mutate_bytes(b: &mut Vec<u8>, r: &mut Rng) {
    const TOKENS: [&[u8]; 12] = [b"{", b"}", b"[", b"]", b"\"", b",", b":", b"-1", b"1e999", b"null", b"\\u0000", b"\xff"];
    for _ in 0..r.below(4) + 1 {
        if b.is_empty() {
            b.extend_from_slice(TOKENS[r.below(TOKENS.len())]);
            continue;
        }
        let i = r.below(b.len());
        match r.below(6) {
            0 => b[i] ^= 1 << r.below(8),
            1 => b[i] = r.next() as u8,
            2 => {
                let t = TOKENS[r.below(TOKENS.len())];
                b.splice(i..i, t.iter().copied());
            }
            3 => {
                let end = (i + r.below(32)).min(b.len());
                b.drain(i..end);
            }
            4 => b.truncate(i),
            _ => {
                let end = (i + r.below(64)).min(b.len());
                let piece = b[i..end].to_vec();
                b.splice(i..i, piece);
            }
        }
    }
}

fn iters() -> usize {
    std::env::var("RRBTD6_FUZZ_ITERS").ok().and_then(|s| s.parse().ok()).unwrap_or(400)
}

/// Feeds `read` the seeds, then mutated inputs. Fails on a panic or a slow input, naming it and
/// writing it out.
fn fuzz(name: &str, seeds: &[Vec<u8>], read: &dyn Fn(&[u8])) {
    let seed = std::env::var("RRBTD6_FUZZ_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0x5eed_f022u64) ^ name.len() as u64;
    let mut r = Rng(seed.max(1));
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut failure = None;
    for i in 0..seeds.len() + iters() {
        let input: Vec<u8> = if i < seeds.len() {
            seeds[i].clone()
        } else {
            let base = &seeds[r.below(seeds.len())];
            match serde_json::from_slice::<Value>(base) {
                Ok(mut v) if r.below(3) != 0 => {
                    for _ in 0..r.below(3) + 1 {
                        mutate_value(&mut v, &mut r, 0);
                    }
                    serde_json::to_vec(&v).unwrap()
                }
                _ => {
                    let mut b = base.clone();
                    mutate_bytes(&mut b, &mut r);
                    b
                }
            }
        };
        let began = Instant::now();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(&input)));
        let slow = began.elapsed() > SLOW;
        if result.is_err() || slow {
            failure = Some((i, input, if slow { "slow" } else { "panic" }));
            break;
        }
    }
    std::panic::set_hook(quiet);
    if let Some((i, input, what)) = failure {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/fuzz-inputs");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join(format!("{name}-{i}.bin"));
        let _ = std::fs::write(&file, &input);
        panic!("{name}: input {i} ({what}): {}\nwritten to {}", String::from_utf8_lossy(&input[..input.len().min(600)]), file.display());
    }
}

/// A small game (nothing from BTD6): one tower kind, two bloons, a track.
fn stand_in() -> Game {
    let mut d: crate::data::GameData = serde_json::from_value(stand_in_json()).unwrap();
    d.mode = String::new();
    Game::new(d)
}
fn stand_in_json() -> Value {
    let p = json!({"pierce":1,"radius":3,"damage":1,"immune":0,"speed":400,"lifespan":1.0});
    let tier = json!({"range":34,"attacks":[{"range":34,"camo":false,"weapons":[{"rate":0.35,"emission":{"kind":"Single"},"projectile":p,"crit":null}]}]});
    let d = json!({"start":{"cash":5000,"lives":200},"bloon_mutator_data":{},
        "bloons":{"Red":{"speed":40,"maxHealth":1,"radius":6,"leakDamage":1,"children":[],"sprite":null},
                  "Blue":{"speed":50,"maxHealth":1,"radius":6,"leakDamage":2,"children":["Red"],"sprite":null}},
        "towers":{"Dart":{"cost":200,"range":34,"radius":6,"icon":""}},
        "tower_tiers":{"Dart":{"tiers":{"000":tier,"100":tier,"200":tier},"upgrades":[{"name":"A","cost":100,"path":0,"tier":0},{"name":"B","cost":100,"path":0,"tier":1}]}},
        "shop":[{"id":"Dart","cost":200,"set":1,"hero":false,"icon":null}],
        "rounds":[[{"bloon":"Red","count":5,"start":0,"duration":2}],[{"bloon":"Blue","count":5,"start":0,"duration":2}]],
        "map":{"areas":[],"path":[[-158,-20],[-60,-20],[-60,60],[40,60],[40,-50],[158,-50]]}});
    d
}

/// A real save of the stand-in game, between rounds, with towers on it.
fn save_seed() -> Vec<u8> {
    let mut g = stand_in();
    assert!(g.place(0, [-80.0, 0.0]) && g.place(0, [20.0, 40.0]));
    g.upgrade(0, 0);
    g.start_round();
    while g.round_active {
        g.step();
    }
    serde_json::to_vec(&crate::saved_games::snapshot(&g, "standin", "", None, "fp")).unwrap()
}

/// Saved games: read, converted from older formats, then loaded into a match that plays on.
fn read_save(bytes: &[u8]) {
    let Ok(save) = crate::saved_games::parse(bytes) else { return };
    let _ = crate::saved_games::same_game(&save, "fp");
    let mut g = stand_in();
    if crate::saved_games::restore(&mut g, &save).is_ok() {
        for _ in 0..30 {
            g.step();
        }
    }
}

#[test]
fn saved_games_never_panic() {
    let seed = save_seed();
    // (An older format too: format 1, as saved_games::upgrade converts.)
    // (The seed itself loads: the mutations start from a save that gets all the way in.)
    let mut g = stand_in();
    crate::saved_games::restore(&mut g, &crate::saved_games::parse(&seed).unwrap()).unwrap();
    assert_eq!(g.towers.len(), 2);
    let mut old: Value = serde_json::from_slice(&seed).unwrap();
    old["format"] = json!(1);
    fuzz("saved_game", &[seed, serde_json::to_vec(&old).unwrap(), b"{}".to_vec()], &read_save);
}

/// Presets: the file's content, then everything the editor does with a preset.
fn read_presets(bytes: &[u8]) {
    let Ok(v) = serde_json::from_slice::<Value>(bytes) else { return };
    let (mut p, _) = crate::presets::Presets::from_value(v);
    let names: Vec<String> = p.list.iter().map(|x| x.name.clone()).collect();
    for n in &names {
        if let Some(x) = p.apply(n) {
            let _ = crate::presets::missing(&x, &[], &[]);
            let _ = x.rules.valid();
        }
        let _ = p.rename(n, "renamed");
    }
    let _ = serde_json::to_vec(&p);
}

#[test]
fn presets_never_panic() {
    let rules = serde_json::to_value(rrbtd6_coop::Challenge::default()).unwrap();
    let file = json!({"list":[{"name":"Hard dart","rules":rules,"map":"Tutorial","mods":["a"]},{"name":"Two","rules":rules}],"selected":"Two"});
    fuzz("presets", &[serde_json::to_vec(&file).unwrap(), serde_json::to_vec(&json!([{"name":"Old list","rules":rules}])).unwrap()], &read_presets);
}

/// Mod manifests: read, then their content edits compiled onto a small game data file.
fn read_manifest(bytes: &[u8]) {
    let Ok(m) = crate::modding::Manifest::parse(bytes) else { return };
    let game = stand_in_json().to_string();
    let _ = crate::modding::content::compile(&game, &[&m]);
}

#[test]
fn mod_manifests_and_content_never_panic() {
    let seeds = [
        json!({"api_version":1,"id":"cash","name":"Cash","version":"1","content":[{"op":"set","path":"/start/cash","value":1234}]}),
        json!({"api_version":1,"id":"more","name":"More","version":"1.2","content":[
            {"op":"set","path":"/towers/Dart/cost","value":10},{"op":"copy","from":"/start/cash","path":"/start/lives"}],
            "on_new_sandbox":{"starting_cash":100000}}),
        json!({"api_version":2,"id":"set","name":"Settings","version":"1","settings":[{"id":"cash","type":"number","default":5,"min":0,"max":10}],
            "content":[{"op":"set","path":"/start/lives","value":5}]}),
    ];
    let seeds: Vec<Vec<u8>> = seeds.iter().map(|v| serde_json::to_vec(v).unwrap()).collect();
    for s in &seeds[..2] {
        let m = crate::modding::Manifest::parse(s).unwrap();
        crate::modding::content::compile(&stand_in_json().to_string(), &[&m]).unwrap();
    }
    fuzz("mod_manifest", &seeds, &read_manifest);
}

/// The community index (mods, challenges, maps): its meta and chunks as the site serves them.
fn read_index(bytes: &[u8]) {
    use crate::community_index::{Kind, Pager, parse_chunk, parse_meta};
    for kind in [Kind::Mods, Kind::Challenges, Kind::Maps] {
        if let Ok(m) = parse_meta(kind, bytes) {
            let size = m.chunk_size;
            let mut pager = Pager::default();
            pager.meta = Some(Ok(m));
            for sort in ["newest", "plays", "x"] {
                let _ = (pager.count(sort), pager.rows(sort).len(), pager.next_chunk(sort, 500), pager.pending(sort, 500));
                let _ = crate::community_index::indexed_line(&pager, kind, sort);
            }
            let _ = size;
        }
        for (sort, n) in [("newest", 0), ("plays", 3)] {
            let _ = parse_chunk(kind, sort, n, 96, bytes);
        }
    }
}

#[test]
fn community_index_responses_never_panic() {
    let meta = br#"{"chunk_size":2,"index":"challenges","sorts":{"newest":{"chunks":2,"count":3},"plays":{"chunks":1,"count":2}},"total":10,"updated":"2026-12-08T15:45:12Z"}"#;
    let chunk = br#"{"index":"challenges","sort":"newest","n":0,"items":[{"id":"AAAAAAA","name":"Chal","map":"Tutorial","created":"2026-01-01T00:00:00Z","plays":5,"upvotes":2,"author":"x"}]}"#;
    let mods = br#"{"index":"mods","sort":"plays","n":3,"items":[{"id":"some-mod","name":"Some mod","map":"","created":"2026-01-01T00:00:00Z","plays":1,"upvotes":0}]}"#;
    assert!(crate::community_index::parse_meta(crate::community_index::Kind::Challenges, meta).is_ok());
    assert_eq!(crate::community_index::parse_chunk(crate::community_index::Kind::Challenges, "newest", 0, 96, chunk).unwrap().len(), 1);
    fuzz("community_index", &[meta.to_vec(), chunk.to_vec(), mods.to_vec()], &read_index);
}

/// A challenge code typed in, and Ninja Kiwi's answer for it, as the game reads both.
fn read_challenge(bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    let _ = rrbtd6_coop::codes::normalize(&text);
    if let Ok(body) = crate::community_index::parse_challenge(bytes) {
        let _ = crate::community_index::details_line_with(&body, &|a, _| a.to_owned());
        let _ = crate::community_index::mode_name(body["difficulty"].as_str().unwrap_or(""), body["mode"].as_str().unwrap_or(""));
    }
}

#[test]
fn challenge_codes_and_answers_never_panic() {
    let answer = br#"{"success":true,"error":null,"body":{"name":"Fun","map":"Tutorial","difficulty":"Medium","mode":"Standard","startRound":1,"endRound":40,"startRules":{"cash":650,"lives":150},"towers":[{"tower":"DartMonkey","max":2,"path1NumBlockedTiers":0}],"bloonModifiers":{"speedMultiplier":1.0,"healthMultipliers":{"bloons":1.0,"moabs":1.0}}}}"#;
    assert!(crate::community_index::parse_challenge(answer).is_ok());
    fuzz("challenge", &[answer.to_vec(), b"ZMKXQPA".to_vec(), br#"{"success":false,"error":"Invalid challenge ID"}"#.to_vec()], &read_challenge);
}

// ---- Inputs the fuzzers found (each a regression test) ----

/// Found by mod_manifests_and_content_never_panic: compiling a mod onto game data without a
/// `heroes` list (a hand-made or community data file) added `"heroes": null` while copying tower
/// costs into the shop lists, and the result no longer read as game data.
#[test]
fn compiling_a_mod_onto_game_data_without_a_heroes_list_keeps_it_readable() {
    let mut game = stand_in_json();
    game.as_object_mut().unwrap().remove("heroes");
    let m = crate::modding::Manifest::parse(br#"{"api_version":1,"id":"cash","name":"Cash","version":"1","content":[{"op":"set","path":"/start/cash","value":1234}]}"#).unwrap();
    let out = crate::modding::content::compile(&game.to_string(), &[&m]).expect("still game data");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["start"]["cash"], json!(1234));
    assert!(v.get("heroes").is_none_or(|h| !h.is_null()));
}
/// Found by this fuzzer (RRBTD6_FUZZ_SEED=1, 20000 inputs): a tower id at the top of u64
/// overflowed `id + 1` when the load picks the next id. Refused as damaged now.
#[test]
fn a_save_with_an_id_out_of_range_is_refused_not_a_crash() {
    let mut save: Value = serde_json::from_slice(&save_seed()).unwrap();
    for (field, value) in [("tower", json!(u64::MAX)), ("next_id", json!(u64::MAX))] {
        let mut bad = save.clone();
        if field == "tower" { bad["towers"][0]["id"] = value; } else { bad["next_id"] = value; }
        let parsed = crate::saved_games::parse(&serde_json::to_vec(&bad).unwrap()).unwrap();
        let mut g = stand_in();
        assert!(crate::saved_games::restore(&mut g, &parsed).is_err(), "{field}");
    }
    save["towers"][0]["id"] = json!(5);
    let mut g = stand_in();
    crate::saved_games::restore(&mut g, &crate::saved_games::parse(&serde_json::to_vec(&save).unwrap()).unwrap()).unwrap();
}
