//! Determinism guard for co-op and saves, with no game data: the simulation runs from a small
//! hand-written fixture (`renderer/fixtures/determinism/game.json`, made by `make_fixture.py`
//! beside it) for a scripted match that builds and upgrades every tower kind in the fixture and
//! uses every Power the clone simulates. Each check runs the match more than once and compares
//! every frame's state; a failure names the first frame and the first field that differ.
//!
//! What is compared each frame: the co-op state digest (`Game::coop_digest`, what co-op clients
//! exchange) and a list of named fields (cash, lives, each tower's, bloon's and projectile's
//! state), which is what names the field when the digests part.
//!
//! RRBTD6_DET_FRAMES: frames per run (default 4000). RRBTD6_DET_SEED: the seed that picks the
//! save frame and the scripted actions (default fixed, so CI runs the same match each time).
use crate::game::Game;
use crate::saved_games;

const FIXTURE: &str = include_str!("../fixtures/determinism/game.json");

/// The Powers the clone simulates (`Game::power_supported`), each as its behaviours, plus the
/// fixture's tower Power.
const POWERS: [(&str, &str); 10] = [
    ("DamageAll", r#"[{"type":"DamageAllModel","amount":1}]"#),
    ("MonkeyBoost", r#"[{"type":"MonkeyBoostModel","rateScale":0.5,"duration":3}]"#),
    ("Thrive", r#"[{"type":"ThriveModel","cashScale":1.25}]"#),
    ("CashDrop", r#"[{"type":"CashDropModel"}]"#),
    ("RoadSpikes", r#"[{"type":"RoadSpikesModel"}]"#),
    ("GlueTrap", r#"[{"type":"GlueTrapModel"}]"#),
    ("MoabMine", r#"[{"type":"MoabMineModel"}]"#),
    ("CamoTrap", r#"[{"type":"CamoTrapModel"}]"#),
    ("DartTime", r#"[{"type":"DartTimeModel","duration":2,"bloonSpeed":0.5,"towerAttackSpeed":1.5}]"#),
    ("FixtureTotem", r#"[]"#),
];

pub(crate) fn fixture_game() -> Game {
    let mut d: crate::data::GameData = serde_json::from_str(FIXTURE).expect("fixture game.json");
    d.mode = String::new();
    let mut g = Game::new(d);
    g.freeplay_seed = 20261219;
    g
}

/// The xorshift the scripted actions are drawn from (not the simulation's own generator).
struct Draw(u64);
impl Draw {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n.max(1)
    }
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
}
fn frames() -> u64 {
    env_u64("RRBTD6_DET_FRAMES", 4000)
}
fn seed() -> u64 {
    env_u64("RRBTD6_DET_SEED", 0x5eed_2026_1219).max(1)
}

/// Spots off the track where the fixture's towers fit, found once on a scratch game.
fn spots(g: &Game) -> Vec<[f32; 2]> {
    let mut out: Vec<[f32; 2]> = Vec::new();
    let len = g.track.length();
    for k in 0..48 {
        let c = g.track.pos(len * (k as f32 + 0.5) / 48.0);
        for (dx, dy) in [(22.0f32, 0.0f32), (-22.0, 0.0), (0.0, 22.0), (0.0, -22.0), (30.0, 30.0), (-30.0, -30.0)] {
            let p = [c[0] + dx, c[1] + dy];
            if g.can_place(0, p) && out.iter().all(|q| (q[0] - p[0]).hypot(q[1] - p[1]) >= 16.0) {
                out.push(p);
            }
        }
    }
    out
}

/// One scripted input. A tower is named by the spot it stands on (no two towers share one), so
/// an input means the same tower in every run and after a save is loaded.
#[derive(Clone, Debug)]
enum Act {
    Place(usize, [f32; 2]),
    Upgrade([f32; 2], usize),
    Target([f32; 2], u8),
    Sell([f32; 2]),
    Power(usize, [f32; 2]),
    StartRound,
}

/// The match's inputs for every frame: first every tower kind is placed and taken up each path,
/// every Power is used, then random actions of every kind, rounds started as each one ends.
/// Decided from the frame number and `seed` alone, never from the game state, so every run of the
/// same match gets the same inputs (an action that doesn't apply, such as an upgrade on a sold
/// tower, is skipped the same way in every run).
fn script(g: &Game, seed: u64) -> Vec<Vec<Act>> {
    let spots = spots(g);
    assert!(spots.len() >= 24, "the fixture map has room for the towers ({} spots)", spots.len());
    let kinds = g.tower_defs.len();
    let mut d = Draw(seed);
    let mut out = vec![Vec::new(); frames() as usize + 1];
    for k in 0..kinds {
        let f = 2 + k * 6;
        out[f].push(Act::Place(k, spots[k]));
        let id = spots[k];
        for (i, path) in [0usize, 0, 1, 1, 2].into_iter().enumerate() {
            // (Crosspath limits refuse some: the same in every run.)
            out[f + 40 + i * 30].push(Act::Upgrade(id, path));
        }
        out[f + 300].push(Act::Target(id, (k % 4) as u8));
    }
    // A round is asked for every two seconds (a no-op while one is on).
    for f in (3..out.len()).step_by(120) {
        out[f].push(Act::StartRound);
    }
    for (i, _) in POWERS.iter().enumerate() {
        out[120 + i * 37].push(Act::Power(i, spots[(kinds + i) % spots.len()]));
    }
    for f in 500..out.len() {
        if d.next(9) != 0 {
            continue;
        }
        let tower = spots[d.next(kinds as u64 + 3) as usize];
        let act = match d.next(10) {
            0 => Act::Place(d.next(kinds as u64) as usize, spots[d.next(spots.len() as u64) as usize]),
            1..=3 => Act::Upgrade(tower, d.next(3) as usize),
            4 | 5 => Act::Target(tower, d.next(4) as u8),
            6 => Act::Sell(tower),
            7 => Act::Power(d.next(POWERS.len() as u64) as usize, spots[d.next(spots.len() as u64) as usize]),
            _ => Act::StartRound,
        };
        out[f].push(act);
    }
    out
}

fn apply(g: &mut Game, acts: &[Act]) {
    use crate::game::TargetMode;
    let index = |g: &Game, at: [f32; 2]| g.towers.iter().position(|t| t.pos == at && t.sub.is_none());
    for a in acts {
        match a {
            Act::Place(def, at) => {
                g.place(*def, *at);
            }
            Act::Upgrade(id, path) => {
                if let Some(t) = index(g, *id) {
                    g.upgrade(t, *path);
                }
            }
            Act::Target(id, m) => {
                if let Some(t) = index(g, *id) {
                    g.set_target(t, [TargetMode::First, TargetMode::Last, TargetMode::Close, TargetMode::Strong][*m as usize]);
                }
            }
            Act::Sell(id) => {
                if let Some(t) = index(g, *id) {
                    g.sell(t);
                }
            }
            Act::Power(i, at) => {
                let (id, behaviors) = POWERS[*i];
                let behaviors: serde_json::Value = serde_json::from_str(behaviors).unwrap();
                g.queue_power(id, &behaviors, *at);
            }
            Act::StartRound => {
                if !g.round_active {
                    g.start_round();
                }
            }
        }
    }
    g.step();
    // The renderer drains these at its own pace; they never feed back into the simulation.
    g.pops.clear();
    g.sfx.clear();
    g.tracers.clear();
    g.bursts.clear();
    g.cash_pops.clear();
}

/// The state compared each frame: the digest, then named fields in a fixed order.
struct State {
    digest: [u8; 32],
    fields: Vec<(String, String)>,
}

fn state(g: &Game) -> State {
    let mut f: Vec<(String, String)> = Vec::new();
    let mut put = |name: String, v: String| f.push((name, v));
    put("cash".into(), format!("{:?}", g.cash));
    put("lives".into(), format!("{:?}", g.lives));
    put("round".into(), format!("{} active {}", g.round, g.round_active));
    put("popped".into(), format!("{}", g.popped));
    put("game_over".into(), format!("{} won {}", g.game_over, g.won));
    put("towers.len".into(), g.towers.len().to_string());
    for (i, t) in g.towers.iter().enumerate() {
        let id = t.id;
        put(format!("towers[{i}] (id {id}).def"), t.def.to_string());
        put(format!("towers[{i}] (id {id}).pos"), format!("{:?}", t.pos));
        put(format!("towers[{i}] (id {id}).tiers"), format!("{:?}", t.tiers));
        put(format!("towers[{i}] (id {id}).target"), t.target.label().to_string());
        put(format!("towers[{i}] (id {id}).invested"), format!("{:?}", t.invested));
        put(format!("towers[{i}] (id {id}).pops"), format!("{:?}", t.pops));
        put(format!("towers[{i}] (id {id}).shots"), format!("{:?}", t.shots));
        put(format!("towers[{i}] (id {id}).weapons.last"), format!("{:?}", t.weapons.iter().map(|w| w.last).collect::<Vec<_>>()));
    }
    put("bloons.len".into(), g.bloons.len().to_string());
    for (i, b) in g.bloons.iter().enumerate() {
        let id = b.id;
        put(format!("bloons[{i}] (id {id}).kind"), b.kind.to_string());
        put(format!("bloons[{i}] (id {id}).dist"), format!("{:?}", b.dist));
        put(format!("bloons[{i}] (id {id}).pos"), format!("{:?}", b.pos));
        put(format!("bloons[{i}] (id {id}).hp"), format!("{:?}", b.hp));
        put(format!("bloons[{i}] (id {id}).effects"), b.effects.len().to_string());
    }
    put("projectiles.len".into(), g.projectiles.len().to_string());
    for (i, p) in g.projectiles.iter().enumerate() {
        let uid = p.uid;
        put(format!("projectiles[{i}] (uid {uid}).owner"), format!("{:?}", p.owner));
        put(format!("projectiles[{i}] (uid {uid}).pos"), format!("{:?}", p.pos));
        put(format!("projectiles[{i}] (uid {uid}).vel"), format!("{:?}", p.vel));
        put(format!("projectiles[{i}] (uid {uid}).pierce"), format!("{:?}", p.pierce));
        put(format!("projectiles[{i}] (uid {uid}).frames_left"), format!("{:?}", p.frames_left));
        put(format!("projectiles[{i}] (uid {uid}).target"), format!("{:?}", p.target));
    }
    State { digest: g.coop_digest(), fields: f }
}

/// None when equal, else what differs, named: the first named field, or the digest alone when
/// the difference is in state the named list leaves out.
fn first_difference(a: &State, b: &State) -> Option<String> {
    if a.digest == b.digest && a.fields == b.fields {
        return None;
    }
    for i in 0..a.fields.len().max(b.fields.len()) {
        match (a.fields.get(i), b.fields.get(i)) {
            (Some(x), Some(y)) if x == y => continue,
            (Some(x), Some(y)) if x.0 == y.0 => return Some(format!("{}: {} vs {}", x.0, x.1, y.1)),
            (x, y) => return Some(format!("field list: {:?} vs {:?}", x, y)),
        }
    }
    Some("coop_digest only (state outside the named fields: random number generator, effects, timers...)".into())
}

/// Runs the script from `from` (the frame after `g`'s) to the end, one state per frame.
fn run(g: &mut Game, script: &[Vec<Act>], from: usize) -> Vec<State> {
    let mut out = Vec::with_capacity(script.len());
    for acts in &script[from..] {
        apply(g, acts);
        out.push(state(g));
    }
    out
}

fn compare(label: &str, first_frame: usize, a: &[State], b: &[State]) {
    assert_eq!(a.len(), b.len(), "{label}: runs of different lengths");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        if let Some(what) = first_difference(x, y) {
            panic!("{label}: first difference at frame {}: {what}", first_frame + i);
        }
    }
}

/// What the match must have done for the checks to mean something.
fn assert_exercised(g: &Game, states: &[State]) {
    assert!(g.popped > 100, "bloons were popped ({})", g.popped);
    assert!(g.round >= 2, "several rounds were played (round {})", g.round);
    let most_projectiles = states.iter().map(|s| s.fields.iter().find(|f| f.0 == "projectiles.len").map_or(0, |f| f.1.parse::<usize>().unwrap())).max().unwrap_or(0);
    assert!(most_projectiles > 10, "towers fired ({most_projectiles} projectiles at most)");
}

#[test]
fn every_tower_kind_and_power_is_built_by_the_script() {
    let g = fixture_game();
    let mut built = vec![false; g.tower_defs.len()];
    let mut upgraded = vec![false; g.tower_defs.len()];
    let mut powers = vec![false; POWERS.len()];
    let script = script(&g, seed());
    let mut g = fixture_game();
    for acts in &script {
        for a in acts {
            if let Act::Power(i, _) = a {
                powers[*i] = true;
            }
        }
        apply(&mut g, acts);
        for t in g.towers.iter().filter(|t| t.sub.is_none()) {
            built[t.def] = true;
            upgraded[t.def] |= t.tiers.iter().any(|&x| x > 0);
        }
    }
    let names = |v: &[bool]| g.tower_defs.iter().zip(v).filter(|(_, b)| !**b).map(|((n, _), _)| n.clone()).collect::<Vec<_>>();
    assert!(built.iter().all(|&b| b), "never built: {:?}", names(&built));
    // The tower Power's tower has no upgrades.
    let upgradable: Vec<bool> = upgraded.iter().zip(&g.tower_defs).map(|(u, (n, _))| *u || n == "FixtureTotem").collect();
    assert!(upgradable.iter().all(|&b| b), "never upgraded: {:?}", names(&upgradable));
    assert!(powers.iter().all(|&b| b), "a Power never used");
}

/// Each fixture tower kind on its own pops bloons: the fixture really exercises the sim's
/// targeting, flight and collision paths, not only the Powers. (A fixture bloon under radius 5
/// would sit in no collision cell span and never be hit.)
#[test]
fn every_fixture_tower_pops_bloons_on_its_own() {
    let probe = fixture_game();
    let spot = spots(&probe)[0];
    for k in 0..probe.tower_defs.len() {
        if probe.tower_defs[k].0 == "FixtureTotem" {
            continue;
        }
        let mut g = fixture_game();
        assert!(g.place(k, spot));
        g.start_round();
        for _ in 0..1200 {
            g.step();
        }
        assert!(g.popped > 0, "{} popped nothing ({} shots)", g.tower_defs[k].0, g.towers[0].shots);
    }
}

/// The same match twice from the fixture: identical every frame.
#[test]
fn the_same_match_twice_is_identical_every_frame() {
    let script = script(&fixture_game(), seed());
    let mut a = fixture_game();
    let mut b = fixture_game();
    let sa = run(&mut a, &script, 0);
    let sb = run(&mut b, &script, 0);
    compare("two runs of the same match", 1, &sa, &sb);
    assert_exercised(&a, &sa);
}

/// The frame after which a save is taken: a round's end at or after a random frame (a map save is
/// written as a round ends, saved_games::after_step).
fn save_frame(script: &[Vec<Act>], seed: u64) -> (usize, Game) {
    let mut d = Draw(seed ^ 0xa5a5_a5a5);
    let earliest = 700 + d.next(script.len() as u64 / 2) as usize;
    let mut g = fixture_game();
    let mut was_active = false;
    for (f, acts) in script.iter().enumerate() {
        apply(&mut g, acts);
        if f >= earliest && was_active && !g.round_active && saved_games::saves_now(&g) {
            return (f, g);
        }
        was_active = g.round_active;
    }
    panic!("no round ended after frame {earliest}");
}

fn save_and_load(g: &Game) -> (saved_games::Save, Game) {
    let save = saved_games::snapshot(g, "fixture", "", None, "fixture");
    let bytes = serde_json::to_vec(&save).unwrap();
    let parsed = saved_games::parse(&bytes).expect("the save reads back");
    let mut loaded = fixture_game();
    saved_games::restore(&mut loaded, &parsed).expect("the save loads");
    (save, loaded)
}

/// A save taken as a round ends reads back to the same save: every saved field survives the file
/// and the load.
#[test]
fn a_save_loads_back_to_the_same_save() {
    let script = script(&fixture_game(), seed());
    let (_, g) = save_frame(&script, seed());
    let (save, loaded) = save_and_load(&g);
    let again = saved_games::snapshot(&loaded, "fixture", "", None, "fixture");
    let (a, b) = (serde_json::to_value(&save).unwrap(), serde_json::to_value(&again).unwrap());
    if a != b {
        let (a, b) = (a.as_object().unwrap(), b.as_object().unwrap());
        let field = a.keys().find(|k| a.get(*k) != b.get(*k)).unwrap();
        panic!("the loaded game saves differently: field {field}: {} vs {}", a[field], b[field]);
    }
}

/// Two players who load the same save (a co-op room started from a save, or one player loading
/// twice) play on identically, frame for frame.
#[test]
fn two_loads_of_the_same_save_stay_identical() {
    let script = script(&fixture_game(), seed());
    let (frame, g) = save_frame(&script, seed());
    let (_, mut a) = save_and_load(&g);
    let (_, mut b) = save_and_load(&g);
    let sa = run(&mut a, &script, frame + 1);
    let sb = run(&mut b, &script, frame + 1);
    compare(&format!("two loads of the save after frame {frame}"), frame + 2, &sa, &sb);
    assert!(sa.len() > 300, "enough frames after the save");
}

/// Not a pass/fail check: where a loaded game first parts from the same game played on without
/// the save. They are not expected to agree, because a map save, as BTD6's MapSaveLoader, leaves
/// out the weapons' cooldowns (`weapons.last`), the projectile counter and the pop / shot
/// statistics; with those set aside the first difference is a new projectile's uid. Run it by
/// hand (`cargo test -p btd6-game loaded_game_against -- --ignored --nocapture`) after a change to
/// saved_games.rs to see what a load still loses.
#[test]
#[ignore = "diagnostic: prints where a loaded game parts from an uninterrupted one"]
fn a_loaded_game_against_an_uninterrupted_one() {
    let script = script(&fixture_game(), seed());
    let (frame, g) = save_frame(&script, seed());
    let mut straight = g.clone();
    let (_, mut loaded) = save_and_load(&g);
    // (Not in a save: statistics, cooldowns; the digest covers them too.)
    let strip = |v: Vec<State>| {
        v.into_iter().map(|mut s| {
            s.digest = [0; 32];
            s.fields.retain(|f| !["popped", ".pops", ".shots", ".weapons.last"].iter().any(|k| f.0.ends_with(k)));
            s
        }).collect::<Vec<_>>()
    };
    let sa = strip(run(&mut straight, &script, frame + 1));
    let sb = strip(run(&mut loaded, &script, frame + 1));
    for (i, (x, y)) in sa.iter().zip(&sb).enumerate() {
        if let Some(what) = first_difference(x, y) {
            eprintln!("saved after frame {frame}; first difference at frame {}: {what}", frame + 2 + i);
            return;
        }
    }
    eprintln!("saved after frame {frame}; no difference in {} frames", sa.len());
}

/// The guard itself: a run that parts from the other is caught at that frame, with the field.
#[test]
fn a_difference_is_named_with_its_frame_and_field() {
    let script = script(&fixture_game(), seed());
    let short = &script[..900];
    let mut a = fixture_game();
    let mut b = fixture_game();
    let sa = run(&mut a, short, 0);
    // Run b to frame 600, nudge one bloon, then on.
    let mut sb = run(&mut b, &short[..600], 0);
    let i = b.bloons.len().checked_sub(1).expect("bloons on the track at frame 600");
    let id = b.bloons[i].id;
    b.bloons[i].dist += 0.001;
    sb.extend(run(&mut b, short, 600));
    let err = std::panic::catch_unwind(|| compare("nudged", 1, &sa, &sb)).expect_err("the nudge is caught");
    let msg = err.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(msg.contains("first difference at frame 601") && msg.contains(&format!("(id {id}).dist")), "{msg}");
}

/// Maths calls in the simulation that go to the system's maths library (sin, cos, atan2, hypot,
/// powf...): Windows', macOS's and glibc's differ in the last bit often enough to split a co-op
/// match between them, which is why the simulation has `DetMath` (dsin, datan2, dhypot, dpowf...).
/// This test fails on a new one outside test code, naming it. `KNOWN` lists the calls already
/// there, each with why it was left; change one to its `d...` form (and take it off the list) only
/// with recordings, since on macOS and Linux its result can change.
#[test]
fn simulation_maths_goes_through_detmath() {
    const KNOWN: [(&str, &str); 3] = [
        // A rotation for the release effect's heading (muzzle_fx): drawn only.
        ("game.rs", "let rot = (pos[0] - from[0]).atan2(pos[1] - from[1]).to_degrees();"),
        // The eject effect's rotation for a shot turned by a grid rotation: drawn only.
        ("game.rs", "Some(g) => { let gd = game_dir(g); gd[0].atan2(gd[1]).to_degrees() }"),
        // Blowback's range check (blowback_wind): simulation-facing, a distance right at the
        // range could be in on one system and out on another.
        ("game.rs", "((p[0] - at[0]).hypot(p[1] - at[1]) <= r).then_some(m)"),
    ];
    const CALLS: [&str; 18] = [".sin(", ".cos(", ".tan(", ".atan2(", ".atan(", ".asin(", ".acos(", ".powf(", ".exp(", ".exp2(", ".ln(", ".log10(", ".log2(", ".hypot(", ".cbrt(", ".sin_cos(", ".tanh(", ".sinh("];
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![src.join("game.rs")];
    let mut sub: Vec<_> = std::fs::read_dir(src.join("game")).unwrap().flatten().map(|e| e.path()).collect();
    sub.sort();
    files.extend(sub.into_iter().filter(|p| p.extension().is_some_and(|x| x == "rs")));
    let mut found = Vec::new();
    let mut known_seen = [false; KNOWN.len()];
    for path in &files {
        let name = path.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        // Whole test files, and the DetMath / CRT copies themselves.
        if name.ends_with("_tests.rs") || name.starts_with("game/det_") || name == "game/crt_powf.rs" {
            continue;
        }
        let text = std::fs::read_to_string(path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            // A `#[cfg(test)]` module or function: skipped to its closing brace.
            if line.trim_start().starts_with("#[cfg(test)]") {
                let mut j = i + 1;
                while j < lines.len() && lines[j].trim_start().starts_with("#[") {
                    j += 1;
                }
                let head = lines.get(j).map_or("", |l| l.trim_start());
                let item = ["mod ", "pub mod ", "pub(crate) mod ", "fn ", "pub fn ", "pub(crate) fn ", "impl "].iter().any(|k| head.starts_with(k));
                if item && head.contains('{') {
                    let mut depth = 0i64;
                    let mut k = j;
                    while k < lines.len() {
                        depth += lines[k].matches('{').count() as i64 - lines[k].matches('}').count() as i64;
                        if depth <= 0 {
                            break;
                        }
                        k += 1;
                    }
                    i = k + 1;
                    continue;
                }
            }
            let code = line.split("//").next().unwrap_or("");
            if CALLS.iter().any(|c| code.contains(c)) {
                let trimmed = line.trim();
                match KNOWN.iter().position(|(f, l)| *f == name && *l == trimmed) {
                    Some(k) => known_seen[k] = true,
                    None => found.push(format!("{name}:{}: {trimmed}", i + 1)),
                }
            }
            i += 1;
        }
    }
    assert!(found.is_empty(), "maths that differs between Windows, macOS and Linux (use DetMath's d... form):\n{}", found.join("\n"));
    let gone: Vec<_> = KNOWN.iter().zip(known_seen).filter(|(_, seen)| !seen).map(|(k, _)| k.1).collect();
    assert!(gone.is_empty(), "no longer in the simulation, take them off KNOWN:\n{}", gone.join("\n"));
}
