//! `BTD6.exe --bench <scenario> [--out <file>]`: the performance comparison suite's RustTD6 side.
//!
//! Plays a SimRecorder performance scenario (tools/mod/scenarios/perf_*.json, `"perf": true`) in
//! the real renderer and writes `<name>.perf` in the format SimRecorder's perf mode writes for the
//! real game (v2; docs/dev/research/recording-rules.md "Perf file format"): `# meta`, `f` lines
//! per rendered frame, `s` lines about once a second (CPU % of the whole machine, working set,
//! private bytes), then `# summary` and `# end`. `tools/perf_compare.py` compares two such files.
//!
//! As in the real game's perf mode: no frame cap and no vsync, `fast` = the game's fast forward
//! (speed 3), the scenario's difficulty, lives topped up, measuring from `perf_after` simulation
//! frames on, `perf_spawn` x `perf_spawn_count` sent at once `perf_spawn_frame` measured frames in,
//! ending 60 frames after they are all popped, at `perf_frames` frames, or when the round shown
//! reaches `perf_until_round`. `freeplay` scenarios start in freeplay. Deviation from the
//! recorder: the towers' upgrades (and the Paragon) are bought while the game is set up instead of
//! at their frames, and the Paragon's degree comes from `paragon_investment` at once.
use serde::Deserialize;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Deserialize, Default, Clone)]
pub struct Upgrade {
    #[allow(dead_code)] // (applied at setup, not at its frame)
    #[serde(default)]
    pub frame: u64,
    #[serde(default)]
    pub path: usize,
}

#[derive(Deserialize, Default, Clone)]
pub struct Tower {
    /// "<Tower>-<tiers>" ("DartMonkey-500"), or just the tower.
    pub id: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub upgrades: Vec<Upgrade>,
}

#[derive(Deserialize, Clone)]
pub struct Spec {
    pub name: String,
    #[serde(default = "tutorial")]
    pub map: String,
    #[serde(default = "medium")]
    pub difficulty: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub fast: bool,
    #[serde(default)]
    pub freeplay: bool,
    #[serde(default)]
    pub ability_auto: bool,
    #[serde(default)]
    pub seed: Option<i32>,
    #[serde(default)]
    pub perf_until_round: usize,
    #[serde(default)]
    pub round: usize,
    #[serde(default)]
    pub lives: Option<f64>,
    #[serde(default)]
    pub cash: Option<f64>,
    #[serde(default)]
    pub towers: Vec<Tower>,
    #[serde(default = "minus_one")]
    pub paragon_investment: f64,
    #[serde(default = "d150")]
    pub perf_after: u64,
    #[serde(default = "d3000")]
    pub perf_frames: u32,
    #[serde(default)]
    pub perf_spawn: String,
    #[serde(default)]
    pub perf_spawn_count: usize,
    #[serde(default = "d60")]
    pub perf_spawn_frame: u32,
}
fn tutorial() -> String { "Tutorial".into() }
fn medium() -> String { "Medium".into() }
fn minus_one() -> f64 { -1.0 }
fn d150() -> u64 { 150 }
fn d3000() -> u32 { 3000 }
fn d60() -> u32 { 60 }

pub struct Args {
    pub spec: Spec,
    pub out: PathBuf,
}

static ARGS: OnceLock<Option<Args>> = OnceLock::new();

/// The `--bench` command line, parsed once (None for a normal launch; a bad one exits with a message).
pub fn args() -> Option<&'static Args> {
    ARGS.get_or_init(|| {
        let a: Vec<String> = std::env::args().collect();
        let i = a.iter().position(|x| x == "--bench")?;
        let arg = |flag: &str| a.iter().position(|x| x == flag).and_then(|i| a.get(i + 1)).cloned();
        let Some(which) = a.get(i + 1).filter(|s| !s.starts_with("--")) else {
            eprintln!("usage: BTD6.exe --bench <scenario.json | scenario name> [--out <file.perf>]");
            std::process::exit(2);
        };
        let spec = match load(which) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("--bench {which}: {e}");
                std::process::exit(2);
            }
        };
        let out = arg("--out").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("{}.perf", spec.name)));
        Some(Args { spec, out })
    })
    .as_ref()
}

/// A scenario file: the path as given, else `tools/mod/scenarios/<name>.json` (from here or the
/// exe's folder).
fn load(which: &str) -> Result<Spec, String> {
    let mut tries = vec![PathBuf::from(which), PathBuf::from("tools/mod/scenarios").join(format!("{which}.json"))];
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) {
        tries.push(dir.join("tools/mod/scenarios").join(format!("{which}.json")));
    }
    let path = tries.iter().find(|p| p.is_file()).ok_or_else(|| format!("no scenario file (tried {})", tries.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ")))?;
    parse(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
}

pub fn parse(text: &str) -> Result<Spec, String> {
    let spec: Spec = serde_json::from_str(text).map_err(|e| format!("not a scenario: {e}"))?;
    if spec.towers.iter().any(|t| t.id.is_empty()) {
        return Err("a tower without an id".into());
    }
    Ok(spec)
}

/// Sets the environment the autotest path reads, before anything starts: no front end, the
/// scenario's map, speed 1, no frame limit, and its cash and start round.
pub fn init_env() {
    let Some(a) = args() else { return };
    let set = |k: &str, v: String| unsafe { std::env::set_var(k, v) };
    set("RRBTD6_AUTOTEST", format!("{}.unused.png", a.out.display()));
    set("RRBTD6_MAP", crate::frontend::map_key(&a.spec.map));
    set("RRBTD6_SPEED", if a.spec.fast { "3" } else { "1" }.into());
    set("RRBTD6_FRAMES", u32::MAX.to_string());
    if let Some(c) = a.spec.cash {
        set("RRBTD6_CASH", c.to_string());
    }
    if a.spec.round > 1 {
        set("RRBTD6_ROUND", a.spec.round.to_string());
    }
}

/// "DartMonkey-500" -> ("DartMonkey", [5, 0, 0]).
pub fn split_id(id: &str) -> (&str, [u8; 3]) {
    if let Some((name, t)) = id.rsplit_once('-') {
        let d: Vec<u8> = t.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
        if d.len() == 3 && t.len() == 3 {
            return (name, [d[0], d[1], d[2]]);
        }
    }
    (id, [0; 3])
}

/// Places the scenario's towers and buys their tiers (and Paragons) in `game`.
pub fn setup(game: &mut crate::game::Game, spec: &Spec) {
    if let Some(l) = spec.lives {
        game.lives = l;
    }
    if let Some(seed) = spec.seed {
        game.freeplay_seed = seed;
    }
    if spec.freeplay || spec.round > game.end_round {
        game.start_freeplay();
    }
    let mut placed = 0;
    // (The recorder's placement is InputManager.CreateTowerAt: free, no land or overlap test.)
    let cash = game.cash;
    let mut paragons = Vec::new();
    for t in &spec.towers {
        let (name, tiers) = split_id(&t.id);
        let Some(def) = game.tower_defs.iter().position(|(id, _)| id == name) else {
            eprintln!("bench: unknown tower {name}");
            continue;
        };
        // (The clone's y is the game's, negated: RRBTD6_PLACE_AT.)
        if !game.place_at(def, [t.x, -t.y], false) {
            eprintln!("bench: {} not placed at {}, {}", t.id, t.x, t.y);
            continue;
        }
        placed += 1;
        let idx = game.towers.iter().rposition(|w| w.sub.is_none()).unwrap_or(0);
        for path in 0..3 {
            for _ in 0..tiers[path] {
                if !game.upgrade(idx, path) {
                    eprintln!("bench: {} path {path} stops at {:?}", t.id, game.towers[idx].tiers);
                    break;
                }
            }
        }
        // The recorder's path 3 is the Paragon (bought below, once its sacrifices are placed).
        if t.upgrades.iter().any(|u| u.path == 3) {
            paragons.push((t.id.clone(), game.towers[idx].id));
        }
    }
    for (name, id) in paragons {
        let Some(idx) = game.towers.iter().position(|w| w.id == id) else { continue };
        let ok = game.upgrade(idx, 0);
        if ok && spec.paragon_investment >= 0.0 {
            // Re-find it (the sacrificed towers are gone).
            let Some(idx) = game.towers.iter().position(|w| w.id == id) else { continue };
            let def = game.towers[idx].def;
            let degree = game.paragon_degree.as_ref().map(|p| p.requirements.iter().take_while(|&&r| (r as f64) <= spec.paragon_investment).count() as u32).unwrap_or(1).clamp(1, 100);
            if let Some(base) = game.tower_tiers[def].as_ref().and_then(|x| x.paragon.as_ref()).map(|p| p.tier.clone()) {
                game.towers[idx].paragon = Some((degree, std::sync::Arc::new(game.paragon_tier(&base, degree))));
            }
        }
        eprintln!("bench: {name} paragon {ok}");
    }
    game.cash = cash;
    eprintln!("bench: {} of {} towers placed, {} Paragons, {} towers", placed, spec.towers.len(), game.towers.iter().filter(|w| w.paragon.is_some()).count(), game.towers.iter().filter(|w| w.sub.is_none()).count());
}

/// One benchmark run's state: ends the game loop when `frame` returns true.
pub struct Run {
    spec: Spec,
    out: PathBuf,
    file: Option<std::io::BufWriter<std::fs::File>>,
    last: Option<std::time::Instant>,
    frames: u32,
    spawned: bool,
    empty: u32,
    ms: Vec<f32>,
    cpu: Vec<f64>,
    ws: Vec<f64>,
    private: Vec<f64>,
    bloons_max: usize,
    t0: std::time::Instant,
    sample: Option<(std::time::Instant, f64)>,
    cores: f64,
}

impl Run {
    pub fn new(a: &Args) -> Self {
        Run {
            spec: a.spec.clone(),
            out: a.out.clone(),
            file: None,
            last: None,
            frames: 0,
            spawned: false,
            empty: 0,
            ms: Vec::new(),
            cpu: Vec::new(),
            ws: Vec::new(),
            private: Vec::new(),
            bloons_max: 0,
            t0: std::time::Instant::now(),
            sample: None,
            cores: std::thread::available_parallelism().map(|n| n.get() as f64).unwrap_or(1.0),
        }
    }

    fn start(&mut self, game: &crate::game::Game, now: std::time::Instant) -> bool {
        let file = match std::fs::File::create(&self.out) {
            Ok(f) => std::io::BufWriter::new(f),
            Err(e) => {
                eprintln!("bench: can't write {}: {e}", self.out.display());
                return false;
            }
        };
        let sp = &self.spec;
        let clean = |s: &str| s.trim().replace(' ', "_");
        let spawn = if sp.perf_spawn.is_empty() { "none".to_string() } else { format!("{}x{}", sp.perf_spawn, sp.perf_spawn_count) };
        let cpu = std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "unknown".into());
        let mut f = file;
        let _ = writeln!(f, "# SimRecorder perf v2 {}", sp.name);
        let _ = writeln!(
            f,
            "# meta game=RustTD6 version={} map={} difficulty={} mode={} round={} towers={} spawn={spawn} screen={}x{} cpus={} os={} cpu={} gpu=unknown ram_mb={}",
            env!("RRBTD6_VERSION"),
            sp.map,
            sp.difficulty,
            if sp.mode.is_empty() { "Standard" } else { &sp.mode },
            game.round + 1,
            sp.towers.len(),
            macroquad::window::screen_width() as u32,
            macroquad::window::screen_height() as u32,
            self.cores as u32,
            std::env::consts::OS,
            clean(&cpu),
            crate::perf_overlay::total_ram_mb().map_or(-1, |m| m as i64),
        );
        let _ = writeln!(f, "# f <frame> <ms> <bloons> <round>");
        let _ = writeln!(f, "# s <seconds> <frame> <cpu_pct> <working_set_mb> <private_mb> <bloons>");
        self.file = Some(f);
        self.t0 = now;
        self.sample = crate::perf_overlay::process_cpu_seconds().map(|c| (now, c));
        eprintln!("bench: measuring from simulation frame {}, round {}, {} towers, {} Paragons", game.sim_elapsed, game.round + 1,
            game.towers.iter().filter(|w| w.sub.is_none()).count(), game.towers.iter().filter(|w| w.paragon.is_some()).count());
        true
    }

    /// Called once per rendered frame, after it is drawn. True: the run is over.
    pub fn frame(&mut self, game: &mut crate::game::Game) -> bool {
        let now = std::time::Instant::now();
        let prev = self.last.replace(now);
        // The recorder keeps the lives up (a bloon leak is not the test).
        if let Some(l) = self.spec.lives.filter(|&l| l > 0.0) {
            if game.lives < l / 2.0 {
                game.lives = l;
            }
        }
        if self.spec.ability_auto {
            // (As the harness's `# ability_auto`: every ability whenever it is ready.)
            for name in game.ability_groups().into_iter().map(|a| a.name).collect::<Vec<_>>() {
                for _ in 0..game.towers.len() {
                    if !game.activate_ability(&name) {
                        break;
                    }
                }
            }
        }
        if self.file.is_none() {
            if game.sim_elapsed < self.spec.perf_after {
                return false;
            }
            return !self.start(game, now);
        }
        let Some(prev) = prev else { return false };
        self.frames += 1;
        if !self.spawned && !self.spec.perf_spawn.is_empty() && self.frames >= self.spec.perf_spawn_frame {
            self.spawned = true;
            let ok = game.debug_spawn(&self.spec.perf_spawn, self.spec.perf_spawn_count, 0.0);
            eprintln!("bench: sent {} {} at frame {} ({ok})", self.spec.perf_spawn_count, self.spec.perf_spawn, self.frames);
        }
        let ms = now.duration_since(prev).as_secs_f64() * 1000.0;
        let nb = game.bloons.len();
        self.bloons_max = self.bloons_max.max(nb);
        let round = game.round + 1;
        self.ms.push(ms as f32);
        if let Some(f) = self.file.as_mut() {
            let _ = writeln!(f, "f {} {ms:.3} {nb} {round}", self.frames);
        }
        if let Some((t1, c0)) = self.sample {
            let dw = now.duration_since(t1).as_secs_f64();
            if dw >= 1.0 {
                if let Some(c1) = crate::perf_overlay::process_cpu_seconds() {
                    let pct = ((c1 - c0) / dw / self.cores * 100.0).max(0.0);
                    let (ws, private) = (crate::perf_overlay::rss_mb().unwrap_or(0.0), crate::perf_overlay::private_mb().unwrap_or(0.0));
                    self.cpu.push(pct);
                    self.ws.push(ws);
                    self.private.push(private);
                    if let Some(f) = self.file.as_mut() {
                        let _ = writeln!(f, "s {:.3} {} {pct:.3} {ws:.3} {private:.3} {nb}", now.duration_since(self.t0).as_secs_f64(), self.frames);
                    }
                    self.sample = Some((now, c1));
                }
            }
        }
        self.empty = if self.spawned && nb == 0 { self.empty + 1 } else { 0 };
        let why = if self.empty > 60 {
            "ok: all popped".to_string()
        } else if self.frames >= self.spec.perf_frames {
            "ok: frames".to_string()
        } else if self.spec.perf_until_round > 0 && round >= self.spec.perf_until_round {
            format!("ok: round {round}")
        } else {
            return false;
        };
        self.close(&why);
        true
    }

    fn close(&mut self, why: &str) {
        let Some(mut f) = self.file.take() else { return };
        let n = self.ms.len();
        let total: f64 = self.ms.iter().map(|&m| m as f64).sum();
        let mut sorted = self.ms.clone();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let low = |frac: f64| {
            let k = ((n as f64 * frac).ceil() as usize).max(1);
            let t: f64 = sorted.iter().take(k).map(|&m| m as f64).sum();
            if t > 0.0 { 1000.0 * k as f64 / t } else { 0.0 }
        };
        let avg = |l: &[f64]| if l.is_empty() { 0.0 } else { l.iter().sum::<f64>() / l.len() as f64 };
        let max = |l: &[f64]| l.iter().copied().fold(0.0, f64::max);
        if n > 0 {
            let _ = writeln!(
                f,
                "# summary frames={n} seconds={:.3} fps_avg={:.3} fps_low1={:.3} fps_low01={:.3} ms_avg={:.3} ms_max={:.3} cpu_avg={:.3} cpu_max={:.3} ws_avg_mb={:.3} ws_max_mb={:.3} private_avg_mb={:.3} private_max_mb={:.3} bloons_max={}",
                total / 1000.0, 1000.0 * n as f64 / total, low(0.01), low(0.001), total / n as f64, sorted[0],
                avg(&self.cpu), max(&self.cpu), avg(&self.ws), max(&self.ws), avg(&self.private), max(&self.private), self.bloons_max
            );
        }
        let _ = writeln!(f, "# end {why}");
        let _ = f.flush();
        eprintln!("bench: {} done after {n} frames ({why}), wrote {}", self.spec.name, self.out.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_parses_and_ids_split() {
        let s = parse(r#"{"map":"Tutorial","name":"perf_x","round":1,"towers":[{"id":"DartMonkey-500","x":9.5,"y":-19.0,"upgrades":[{"frame":30,"path":3}]},{"id":"Sub","x":1,"y":2}],"paragon_investment":11100,"perf_after":150,"perf_spawn":"Bad","perf_spawn_count":40,"perf_frames":20000,"fast":true}"#).unwrap();
        assert_eq!((s.towers.len(), s.perf_spawn_count, s.perf_frames, s.perf_spawn_frame), (2, 40, 20000, 60));
        assert_eq!(split_id("DartMonkey-500"), ("DartMonkey", [5, 0, 0]));
        assert_eq!(split_id("MonkeySub"), ("MonkeySub", [0, 0, 0]));
        assert!(parse(r#"{"name":"x","towers":[{"id":"","x":0,"y":0}]}"#).is_err());
        // The shipped scenarios load.
        for n in ["perf_bad40", "perf_bad500", "perf_r200", "perf_normal_r1_40", "perf_fp_r150", "perf_fp_r300", "perf_t5_paragons", "perf_ceramic3000"] {
            let p = format!("{}/../tools/mod/scenarios/{n}.json", env!("CARGO_MANIFEST_DIR"));
            assert_eq!(parse(&std::fs::read_to_string(p).unwrap()).unwrap().name, n);
        }
    }
}
