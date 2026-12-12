//! The `first-person` example mod (`tools/mod_examples/first-person`, and its Rhai-presentation
//! twin `first-person-rhai`) in a real game: a sim module and a presentation module. Placing and
//! mining blocks with cost and refund, road spikes popping bloons while the block cracks and then
//! breaks, one body per co-op player, the presentation module's predicted eye and its HUD, and the
//! checksum unchanged by running it. The example must be built (these fail, not skip, when it is
//! not): `cargo build --release --target wasm32-unknown-unknown` in its folder, then
//! `python -I tools/modsdk.py build tools/mod_examples/<name>/mod.py --out tools/mod_examples/<name>/out/mod.json`.
use super::*;
use crate::coop_game::Replica;
use crate::mod_present::{Input as Frame0, Layer};
use rrbtd6_coop::{Action, Frame, Input, InputEvent, ModMessage, Spot};

fn original() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/game.json")).expect("game.json")
}
/// The example's game: its manifest compiled into the game data and its modules (built into `out/`) loaded.
fn load(name: &str) -> Game {
    let dir = format!("{}/../tools/mod_examples/{name}", env!("CARGO_MANIFEST_DIR"));
    let build = format!("build tools/mod_examples/{name} first (cargo build --release --target wasm32-unknown-unknown there, then modsdk.py build: see its mod.py)");
    let manifest = crate::modding::Manifest::parse(&std::fs::read(format!("{dir}/out/mod.json")).expect(&build)).unwrap();
    let mut d: crate::data::GameData = serde_json::from_str(&crate::modding::content::compile(&original(), &[&manifest]).unwrap()).unwrap();
    d.mode = String::new();
    assert_eq!(d.mod_scripts.len(), 1);
    let s = &mut d.mod_scripts[0];
    assert_eq!((s.id.as_str(), s.api, s.tick_interval), (format!("{name}:eye").as_str(), 2, 1));
    s.bytes = std::sync::Arc::new(std::fs::read(format!("{dir}/out/assets/scripts/eye.wasm")).expect(&build));
    assert!(!s.present.is_none(), "{name} has a presentation module");
    s.present.bytes = std::sync::Arc::new(std::fs::read(format!("{dir}/out/{}", s.present.module)).expect(&build));
    let mut g = Game::new(d);
    g.cash = 1000.0;
    g.freeplay_seed = 1;
    g
}
fn id(name: &str) -> String { format!("{name}:eye") }
/// The asset a prop shows (`mod:<mod id>/<model>`: the twin has its own copy of the models).
fn asset(name: &str, model: &str) -> String { format!("mod:{name}/{model}") }

// ---- the wire formats (tools/mod_examples/first-person/shared/src/lib.rs) ----------------------

const W: u8 = 1;
const D: u8 = 8;
const SPRINT: u8 = 32;
/// A `move` message: its seq, mode, hotbar pick (0 none, 1-8) and segments (ticks, held keys, yaw, pitch).
fn mv(name: &str, seq: u32, mode: u8, pick: u8, segments: &[(u8, u8, f32, f32)]) -> ModMessage {
    let mut b = vec![1u8];
    b.extend(seq.to_le_bytes());
    b.extend([mode, pick]);
    for &(ticks, held, yaw, pitch) in segments { b.extend([ticks, held]); b.extend(yaw.to_le_bytes()); b.extend(pitch.to_le_bytes()); }
    ModMessage { to: id(name), bytes: b }
}
/// Player `p`'s record in the published world: x, y, z, vy, yaw, pitch, last seq, cash, ground, mode, slot, active.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rec { x: f64, y: f64, z: f64, seq: u32, cash: f32, mode: u8, slot: u8, active: bool }
fn rec(g: &Game, name: &str, p: usize) -> Rec {
    let b = &g.mod_runtime.published[&id(name)].bytes;
    let (at, f) = (p * 56, |i: usize| f64::from_le_bytes(b[p * 56 + i..p * 56 + i + 8].try_into().unwrap()));
    Rec { x: f(0), y: f(8), z: f(16), seq: u32::from_le_bytes(b[at + 40..at + 44].try_into().unwrap()), cash: f32::from_le_bytes(b[at + 44..at + 48].try_into().unwrap()),
        mode: b[at + 49], slot: b[at + 50], active: b[at + 51] != 0 }
}
fn published(g: &Game, name: &str) -> std::sync::Arc<[u8]> { g.mod_runtime.published[&id(name)].bytes.clone() }
/// The grid's column mask at (c, r) in the published world.
fn column(g: &Game, name: &str, c: usize, r: usize) -> u8 { published(g, name)[4 * 56 + 8 + (r * 44 + c) * 5] }

// ---- driving the sim -----------------------------------------------------------------------------

fn spot() -> Spot { Spot { at: [0.0, 0.0], screen: [400.0, 300.0], over_map: false } }
const LEFT: u8 = 0;
const RIGHT: u8 = 1;
fn click(button: u8) -> InputEvent { InputEvent::Button { button, action: 0, mods: 0, spot: spot() } }
fn input(g: &mut Game, player: u8, events: &[InputEvent], look: Option<[f32; 2]>, messages: &[ModMessage]) { g.mod_input(player, events, 0, look, messages); }
fn steps(g: &mut Game, n: usize) { for _ in 0..n { g.step(); } }
fn prop(g: &Game, name: &str, id: &str) -> Option<String> { g.mod_runtime.props.get(&(super::mod_first_person_tests::id(name), id.to_owned())).map(|p| p.asset.clone()) }
fn props_named(g: &Game, name: &str, start: char) -> usize { g.mod_runtime.props.keys().filter(|(o, i)| *o == id(name) && i.starts_with(start)).count() }
fn spike_piles(g: &Game, at: [f32; 2]) -> Vec<f32> {
    g.projectiles.iter().filter(|p| p.spec.pid == "RoadSpikes" && (p.pos[0] - at[0]).abs() < 1.0 && (p.pos[1] - at[1]).abs() < 1.0).map(|p| p.pierce).collect()
}
/// What the sim told the presentation module (`to_present`): (kind, player, code) of each.
fn told(g: &Game) -> Vec<[u8; 3]> { g.mod_runtime.to_present.iter().map(|(_, b)| [b[0], b[1], b[2]]).collect() }
/// Player 0 starts at (-24, -90) looking north-ish with pitch -12: a look of -40 down lands the block in cell (19, 7).
const DOWN: [f32; 2] = [0.0, -40.0];

/// A started single player game whose player 0 has sent a first move (so they play) and whose hotbar is on `pick`.
fn playing(name: &str, pick: u8) -> Game {
    let mut g = load(name);
    steps(&mut g, 2);
    input(&mut g, 0, &[], None, &[mv(name, 1, 0, pick, &[(1, 0, 0.0, DOWN[1])])]);
    steps(&mut g, 2);
    assert_eq!(rec(&g, name, 0).seq, 1);
    g
}

fn place_and_mine(name: &str) {
    // Stone: $5. Right click puts it where the crosshair meets the ground, with road spikes of 5 pops inside it.
    let mut g = playing(name, 3);
    assert_eq!((rec(&g, name, 0).slot, rec(&g, name, 0).active), (2, true));
    let at = {
        let (x, z) = (-176.0 + 19.5 * 8.0, -136.0 + 7.5 * 8.0);
        [x as f32, z as f32]
    };
    input(&mut g, 0, &[click(RIGHT)], Some(DOWN), &[]);
    steps(&mut g, 3);
    assert_eq!(prop(&g, name, "b19_7_0"), Some(asset(name, "block_stone")), "{:?}", g.mod_runtime.props.keys().collect::<Vec<_>>());
    assert_eq!(props_named(&g, name, 'b'), 1);
    assert_eq!(g.cash, 995.0, "$5 from the placing player");
    assert_eq!(spike_piles(&g, at), [5.0], "the spikes have the block's value in pops");
    assert_ne!(column(&g, name, 19, 7), 0, "the world the presentation module reads has it");
    // Left click mines it: the pops left come back, the block and its spikes go.
    input(&mut g, 0, &[click(LEFT)], Some(DOWN), &[]);
    steps(&mut g, 3);
    assert_eq!((prop(&g, name, "b19_7_0"), g.cash), (None, 1000.0), "all $5 back");
    assert!(spike_piles(&g, at).is_empty(), "its spikes went with it");
    assert_eq!(column(&g, name, 19, 7), 0);
    // A block above the ground refunds all of its value (not spikes). Gold ($200) on the ground, then another on top of it.
    input(&mut g, 0, &[], None, &[mv(name, 2, 0, 8, &[(1, 0, 0.0, DOWN[1])])]);
    steps(&mut g, 2);
    input(&mut g, 0, &[click(RIGHT)], Some(DOWN), &[]);
    steps(&mut g, 3);
    assert_eq!((prop(&g, name, "b19_7_0"), g.cash), (Some(asset(name, "block_gold")), 800.0));
    // Looking at the top of it from above: the new block stacks on the gold.
    input(&mut g, 0, &[click(RIGHT)], Some([0.0, -25.0]), &[]);
    steps(&mut g, 3);
    assert_eq!(prop(&g, name, "b19_7_1"), Some(asset(name, "block_gold")), "stacked");
    assert_eq!(g.cash, 600.0);
    // Mining the top one gives back all $200; the ground one's spikes (200 pops, none used) all $200 too.
    input(&mut g, 0, &[click(LEFT)], Some([0.0, -25.0]), &[]);
    steps(&mut g, 3);
    assert_eq!((prop(&g, name, "b19_7_1"), g.cash), (None, 800.0));
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_places_and_mines_with_a_refund() { place_and_mine("first-person"); }
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_rhai_places_and_mines_with_a_refund() { place_and_mine("first-person-rhai"); }

fn refuses_what_it_cannot_do(name: &str) {
    let mut g = playing(name, 3);
    // No cash: nothing placed, and the presentation module is told why (code 1).
    g.cash = 4.0;
    input(&mut g, 0, &[click(RIGHT)], Some(DOWN), &[]);
    steps(&mut g, 2);
    assert_eq!((props_named(&g, name, 'b'), g.cash), (0, 4.0));
    assert!(told(&g).contains(&[2, 0, 1]), "{:?}", told(&g));
    // Looking at the sky: nothing in reach (code 4).
    g.cash = 1000.0;
    input(&mut g, 0, &[click(RIGHT)], Some([0.0, 60.0]), &[]);
    steps(&mut g, 2);
    assert!(told(&g).contains(&[2, 0, 4]) && props_named(&g, name, 'b') == 0);
    // Not their pointer (E freed it): a click is the game's, not a block.
    input(&mut g, 0, &[], None, &[mv(name, 2, 1, 0, &[(1, 0, 0.0, DOWN[1])])]);
    steps(&mut g, 2);
    assert_eq!(rec(&g, name, 0).mode, 1);
    input(&mut g, 0, &[click(RIGHT)], Some(DOWN), &[]);
    steps(&mut g, 2);
    assert_eq!((props_named(&g, name, 'b'), g.cash), (0, 1000.0));
    // A player who never sent a move is not playing: their click does nothing.
    let mut g = load(name);
    steps(&mut g, 2);
    input(&mut g, 0, &[click(RIGHT)], Some(DOWN), &[]);
    steps(&mut g, 2);
    assert_eq!((props_named(&g, name, 'b'), g.cash, rec(&g, name, 0).active), (0, 1000.0, false));
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_refuses_what_it_cannot_do() { refuses_what_it_cannot_do("first-person"); }

/// Malformed, old and repeated messages change nothing; a flood of walking is capped by the budget.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_refuses_bad_messages_and_caps_a_flood() {
    let name = "first-person";
    let mut g = playing(name, 0);
    let z0 = rec(&g, name, 0).z;
    let seg = |ticks: u8, held: u8| (ticks, held, 0.0f32, -12.0f32);
    let bad: Vec<ModMessage> = vec![
        mv(name, 2, 0, 0, &[seg(0, W)]), mv(name, 2, 0, 0, &[seg(61, W)]), mv(name, 2, 0, 0, &[seg(5, 64)]), mv(name, 2, 4, 0, &[seg(5, W)]), mv(name, 2, 0, 9, &[seg(5, W)]),
        mv(name, 2, 0, 0, &[(5, W, f32::NAN, 0.0)]), mv(name, 2, 0, 0, &[(5, W, 0.0, 120.0)]),
        ModMessage { to: id(name), bytes: vec![1, 2, 0, 0, 0, 0, 0, 5] }, ModMessage { to: id(name), bytes: vec![2, 2, 0, 0, 0, 0, 0] },
        mv(name, 1, 0, 0, &[seg(5, W)]),
    ];
    input(&mut g, 0, &[], None, &bad);
    steps(&mut g, 2);
    assert_eq!((rec(&g, name, 0).z, rec(&g, name, 0).seq), (z0, 1), "malformed, old and repeated: nothing");
    // Five ticks forward: 5 x 0.57.
    input(&mut g, 0, &[], None, &[mv(name, 2, 0, 0, &[seg(5, W)]), mv(name, 2, 0, 0, &[seg(5, W)])]);
    steps(&mut g, 2);
    let z1 = rec(&g, name, 0).z;
    assert!((z1 - (z0 + 5.0 * 0.57)).abs() < 1e-3 && rec(&g, name, 0).seq == 2, "{z1} {z0}");
    // 16 messages of 20 segments of a second each: 320 s of walking in one batch walks what the bank (60 ticks, 120 at most) holds.
    let flood: Vec<ModMessage> = (3..19).map(|s| mv(name, s, 0, 0, &[seg(60, W); 20])).collect();
    input(&mut g, 0, &[], None, &flood);
    steps(&mut g, 2);
    let walked = (rec(&g, name, 0).z - z1).min(1e9);
    assert!(walked > 0.0 && walked <= 125.0 * 0.57, "{walked}");
}

/// The block on the track: bloons pop on its spikes (not lead), it cracks as they are used, then breaks.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_ground_block_pops_bloons_cracks_then_breaks() {
    let name = "first-person";
    let mut g = playing(name, 3);
    // The track point nearest the player's start inside the grid (a cell of its own).
    let len = g.track.length();
    let (px, pz) = (-24.0f32, -90.0f32);
    let (d, p) = (0..(len as usize / 4)).map(|k| (k as f32 * 4.0, g.track.pos(k as f32 * 4.0)))
        .filter(|(_, p)| p[0].abs() < 160.0 && p[1].abs() < 120.0 && (p[0] - px).hypot(p[1] - pz) > 12.0)
        .min_by(|a, b| (a.1[0] - px).hypot(a.1[1] - pz).total_cmp(&(b.1[0] - px).hypot(b.1[1] - pz))).expect("a track point on the grid");
    let (c, r) = (((p[0] + 176.0) / 8.0).floor() as usize, ((p[1] + 136.0) / 8.0).floor() as usize);
    let cell = [-176.0 + (c as f32 + 0.5) * 8.0, -136.0 + (r as f32 + 0.5) * 8.0];
    // Walk to within 25 units of the cell (a straight line over the free ground; a block-free map start).
    let (dx, dz) = (cell[0] - px, cell[1] - pz);
    let dist = dx.hypot(dz);
    let yaw = dx.atan2(dz).to_degrees();
    steps(&mut g, 100);
    let ticks = ((dist - 20.0).max(0.0) / 0.57).ceil() as u32;
    let mut seq = 2;
    let mut left = ticks;
    while left > 0 {
        let n = left.min(60) as u8;
        input(&mut g, 0, &[], None, &[mv(name, seq, 0, 0, &[(n, W, yaw, -12.0)])]);
        steps(&mut g, 1);
        seq += 1;
        left -= n as u32;
    }
    steps(&mut g, 2);
    let me = rec(&g, name, 0);
    let (hx, hz) = ((cell[0] as f64 - me.x), (cell[1] as f64 - me.z));
    let hd = hx.hypot(hz);
    assert!(hd < 38.0 && hd > 6.0, "close enough to aim at the cell: {hd} ({me:?} -> {cell:?})");
    let aim = [hx.atan2(hz).to_degrees() as f32, -(13.0 / hd).atan().to_degrees() as f32];
    input(&mut g, 0, &[], None, &[mv(name, seq, 0, 0, &[(1, 0, aim[0], aim[1])])]);
    steps(&mut g, 2);
    input(&mut g, 0, &[click(RIGHT)], Some(aim), &[]);
    steps(&mut g, 3);
    let block = format!("b{c}_{r}_0");
    assert_eq!(prop(&g, name, &block), Some(asset(name, "block_stone")), "placed at ({c}, {r}) for {aim:?} from {me:?}");
    assert_eq!(spike_piles(&g, cell), [5.0]);
    // Reds run over it: 5 pops, then it breaks; it was cracked on the way (light, then heavy).
    let from = (d - 40.0).max(0.0);
    for k in 0..12 { g.spawn(g.by_name["Red"], from + k as f32 * 2.0); }
    let crack = format!("k{c}_{r}");
    let mut seen_cracks: Vec<String> = Vec::new();
    for _ in 0..600 {
        g.step();
        if let Some(a) = prop(&g, name, &crack) { if seen_cracks.last() != Some(&a) { seen_cracks.push(a); } }
        if prop(&g, name, &block).is_none() { break; }
    }
    assert_eq!(seen_cracks, [asset(name, "crack_1"), asset(name, "crack_2")], "light, then heavy");
    assert!(prop(&g, name, &block).is_none(), "the block broke when its spikes were used up");
    assert!(prop(&g, name, &crack).is_none(), "and its crack went with it");
    steps(&mut g, 5);
    assert!(spike_piles(&g, cell).is_empty() && column(&g, name, c, r) == 0);
    // Exactly its 5 pops were spent (each a Red: the sim's own spike), the rest of the Reds went on.
    let popped = g.bloons.iter().filter(|b| g.names[b.kind] == "Red").count();
    assert!(popped >= 12 - 5 - 1, "only the block's 5 pops were taken: {popped} Reds left of 12");
}

// ---- co-op ----------------------------------------------------------------------------------------

type Acts = Vec<(u8, Vec<InputEvent>, Option<[f32; 2]>, Vec<ModMessage>)>;
/// Two co-op peers (slots 0 and 1) given the same frames; every frame must leave them in agreement.
struct Pair { ga: Game, gb: Game, ra: Replica, rb: Replica, n: u64, seqs: [u64; 2] }
impl Pair {
    fn new(name: &str) -> Pair {
        let make = || { let mut g = load(name); let mut r = Replica::new(vec![0, 1]).unwrap(); r.prepare(&mut g).unwrap(); (g, r) };
        let ((ga, ra), (gb, rb)) = (make(), make());
        Pair { ga, gb, ra, rb, n: 0, seqs: [0; 2] }
    }
    fn play(&mut self, acts: Acts) {
        self.n += 1;
        let f = Frame { number: self.n, actions: acts.into_iter().map(|(slot, events, look, messages)| {
            self.seqs[slot as usize] += 1;
            Input { slot, sequence: self.seqs[slot as usize], action: Action::ModInput { events, dropped: 0, look, messages } }
        }).collect() };
        assert_eq!(self.ra.apply(&mut self.ga, &f).unwrap(), self.rb.apply(&mut self.gb, &f).unwrap());
        assert_eq!(self.ra.digest(&self.ga), self.rb.digest(&self.gb), "peers disagree at frame {}", self.n);
    }
}
/// Two players walk apart and each places a block: separate bodies, separate cash, blocks of both
/// in one world, and two peers given the same frames agree on every digest.
fn coop_players_are_separate(name: &str) {
    let mut pair = Pair::new(name);
    for _ in 0..3 { pair.play(vec![]); }
    // Player 0 walks right (+x) a while, player 1 forward (+z) and sprinting; both pick a block.
    pair.play(vec![(0, vec![], None, vec![mv(name, 1, 0, 2, &[(30, D, 0.0, -12.0)])]), (1, vec![], None, vec![mv(name, 1, 0, 6, &[(30, W | SPRINT, 0.0, -12.0)])])]);
    for _ in 0..3 { pair.play(vec![]); }
    let (ga, gb) = (&pair.ga, &pair.gb);
    let (p0, p1) = (rec(ga, name, 0), rec(ga, name, 1));
    assert!(p0.active && p1.active && !rec(ga, name, 2).active);
    assert!((p0.x - (-24.0 + 30.0 * 0.57)).abs() < 1e-3 && (p0.z + 90.0).abs() < 1e-3, "{p0:?}");
    assert!((p1.x - (-8.0)).abs() < 1e-3 && (p1.z - (-90.0 + 30.0 * 0.75)).abs() < 1e-3, "{p1:?}");
    assert_eq!((p0.slot, p1.slot), (1, 5));
    for g in [ga, gb] {
        assert!(!g.mod_runtime.props.keys().any(|(o, i)| *o == id(name) && i.starts_with("player")), "the sim draws no bodies: each machine's presentation module does");
    }
    // Each places a block (slot 1 dirt $2 for player 0, slot 5 brick $50 for player 1) with their own look; each pays their own cash.
    let before = pair.ga.coop_wallets.as_ref().unwrap().balances;
    pair.play(vec![(0, vec![click(RIGHT)], Some([0.0, -40.0]), vec![]), (1, vec![click(RIGHT)], Some([0.0, -40.0]), vec![])]);
    for _ in 0..3 { pair.play(vec![]); }
    let ga = &pair.ga;
    let w = ga.coop_wallets.as_ref().unwrap().balances;
    assert_eq!((before[0] - w[0], before[1] - w[1]), (2.0, 50.0), "each paid for their own block");
    let blocks: Vec<_> = ga.mod_runtime.props.iter().filter(|((o, i), _)| *o == id(name) && i.starts_with('b')).map(|(_, p)| p.asset.as_str()).collect();
    assert_eq!(blocks.len(), 2, "{blocks:?}");
    assert!(blocks.contains(&asset(name, "block_dirt").as_str()) && blocks.contains(&asset(name, "block_brick").as_str()));
}
/// The bodies are each machine's own business (presentation props): the other players' where the sim has them, and
/// this player's own only in the game's own camera: in first person the eye walks ahead of the sim, so a body the sim
/// drew where it has confirmed the player would fill the view walking backward.
fn bodies_are_each_machines_own(name: &str) {
    let mut pair = Pair::new(name);
    for _ in 0..3 { pair.play(vec![]); }
    // Player 0 walks right, player 1 forward and with the game's own camera (mode 2).
    pair.play(vec![(0, vec![], None, vec![mv(name, 1, 0, 0, &[(30, D, 0.0, -12.0)])]), (1, vec![], None, vec![mv(name, 1, 2, 0, &[(30, W, 0.0, -12.0)])])]);
    for _ in 0..3 { pair.play(vec![]); }
    let g = &mut pair.ga;
    assert!(!g.mod_runtime.props.keys().any(|(o, i)| *o == id(name) && i.starts_with("player")), "the sim draws no bodies");
    let (r0, r1) = (rec(g, name, 0), rec(g, name, 1));
    let mut bodies = |slot: usize| {
        let mut layer = Layer::default();
        layer.sync(&g.mod_runtime);
        for f in 0..3 {
            layer.pull(&mut g.mod_runtime);
            layer.frame(&*g, &Frame0 { slot, dt: 1.0 / 60.0, now: 1.0 + f as f64 / 60.0, look: Some([0.0, -12.0]), keys: 0, sps: 60.0, screen: [1920.0, 1080.0] });
        }
        layer.props.iter().filter(|((o, i), _)| *o == id(name) && i.starts_with("player")).map(|((_, i), p)| (i.clone(), p.asset.clone(), p.pos)).collect::<Vec<_>>()
    };
    // Player 0's machine: no body of its own (it is the eye), player 1's where the sim has it.
    let seen = bodies(0);
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!((seen[0].0.as_str(), seen[0].1.as_str()), ("player1", asset(name, "player_1").as_str()));
    assert!((seen[0].2[0] as f64 - r1.x).abs() < 1e-3 && (seen[0].2[2] as f64 - r1.z).abs() < 1e-3, "{seen:?} {r1:?}");
    // Player 1 is in the game's own camera: their own body is shown too, with player 0's.
    let seen = bodies(1);
    assert_eq!(seen.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["player0", "player1"], "{seen:?}");
    assert!((seen[0].2[0] as f64 - r0.x).abs() < 1e-3, "{seen:?} {r0:?}");
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_bodies_are_each_machines_own() { bodies_are_each_machines_own("first-person"); }
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_rhai_bodies_are_each_machines_own() { bodies_are_each_machines_own("first-person-rhai"); }
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_coop_players_are_separate_and_peers_agree() { coop_players_are_separate("first-person"); }
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_rhai_coop_players_are_separate_and_peers_agree() { coop_players_are_separate("first-person-rhai"); }

// ---- the presentation module ------------------------------------------------------------------------

const K_W: u128 = 1 << 23;
const K_D: u128 = 1 << 4;
const K_E: u128 = 1 << 5;
const K_F: u128 = 1 << 6;
const K_SPACE: u128 = 1 << 60;
const K_CTRL: u128 = 1 << 122;
const K_3: u128 = 1 << 33;

/// A game `a` with this machine's presentation module running every frame, and a twin `b` that
/// never runs it but gets the same message batches; messages arrive a few frames late.
struct Rig { a: Game, b: Game, layer: Layer, flight: std::collections::VecDeque<(u32, Vec<ModMessage>)>, f: u32, name: String }
struct Shown { eye: Option<[f32; 3]>, texts: Vec<String>, lock: bool, camera_set: bool }
impl Rig {
    fn new(name: &str) -> Rig {
        let (a, b) = (load(name), load(name));
        let mut layer = Layer::default();
        layer.sync(&a.mod_runtime);
        assert!(layer.active(), "the presentation module loaded");
        Rig { a, b, layer, flight: Default::default(), f: 0, name: name.into() }
    }
    /// One rendered frame (1/60 s) with these keys and look, then one sim step on both games.
    fn frame(&mut self, keys: u128, look: [f32; 2], delay: u32) -> Shown {
        while self.flight.front().is_some_and(|(at, _)| *at <= self.f) {
            let (_, m) = self.flight.pop_front().unwrap();
            for g in [&mut self.a, &mut self.b] { g.mod_input(0, &[], 0, Some(look), &m); }
        }
        let input = Frame0 { slot: 0, dt: 1.0 / 60.0, now: 1.0 + self.f as f64 / 60.0, look: Some(look), keys, sps: 60.0, screen: [1920.0, 1080.0] };
        self.layer.pull(&mut self.a.mod_runtime);
        let drawn = self.layer.frame(&self.a, &input);
        let m = self.layer.take_messages();
        if !m.is_empty() { self.flight.push_back((self.f + delay, m)); }
        self.a.step();
        self.b.step();
        assert_eq!(self.a.coop_digest(), self.b.coop_digest(), "the presentation module changed the game (frame {})", self.f);
        self.f += 1;
        Shown { eye: drawn.eye, texts: drawn.texts.iter().map(|t| t.text.clone()).collect(), lock: self.layer.camera.locks[0].is_some(), camera_set: self.layer.camera.cameras[0].is_some() }
    }
    fn rec(&self) -> Rec { rec(&self.a, &self.name, 0) }
}

/// The eye walks at once and smoothly (never more than a tick's walk, jump or sprint a frame), the
/// sim ends exactly where it is, keys edges (E, F, a hotbar digit) become modes and picks, the HUD
/// shows the hotbar, the crosshair and what it is on, and none of it changes the game's checksum.
fn presentation_predicts_and_never_changes_the_game(name: &str) {
    let mut rig = Rig::new(name);
    let delays = [4, 7, 5, 9, 4];
    let look = |f: u32| [(f as f32 * 0.7) % 360.0, -12.0];
    let mut last: Option<[f32; 3]> = None;
    let mut first_move = None;
    let mut max_step = 0.0f32;
    let mut texts = Vec::new();
    let mut locked = false;
    for f in 0..235u32 {
        // W over 20-80 (ctrl 40-60), a jump at 90, D 130-150; frame 100 presses 3 (Stone); E at 160 and 175; F at 195 and 215.
        let mut keys = 0u128;
        if (20..80).contains(&f) { keys |= K_W; }
        if (40..60).contains(&f) { keys |= K_CTRL; }
        if (90..92).contains(&f) { keys |= K_SPACE; }
        if (130..150).contains(&f) { keys |= K_D; }
        if (100..102).contains(&f) { keys |= K_3; }
        if f == 160 || f == 175 { keys |= K_E; }
        if f == 195 || f == 215 { keys |= K_F; }
        let shown = rig.frame(keys, look(f), delays[f as usize % delays.len()]);
        locked |= shown.lock;
        if f == 30 { texts = shown.texts.clone(); }
        if let (Some(e), Some(l)) = (shown.eye, last) {
            let horizontal = (e[0] - l[0]).hypot(e[2] - l[2]);
            max_step = max_step.max(horizontal);
            assert!(horizontal <= 0.76 && (e[1] - l[1]).abs() <= 1.3, "frame {f}: the eye jumped {l:?} -> {e:?}");
            if keys & (K_W | K_D) == 0 && f > 90 && (f < 92 || f > 125) && f < 160 { assert!(horizontal < 1e-4, "frame {f}: moved with no key held ({horizontal})"); }
        }
        if f == 21 { if let (Some(e), Some(l)) = (shown.eye, last) { first_move = Some(e[2] - l[2]); } }
        if f == 100 { assert!(rig.rec().slot == 0); }
        if f == 120 { assert_eq!(rig.rec().slot, 2, "the 3 key picked Stone"); }
        if f == 170 { assert_eq!(rig.rec().mode, 1, "E freed the pointer"); }
        if f == 172 { assert!(!shown.lock, "the pointer is free"); }
        if f == 188 { assert_eq!(rig.rec().mode, 0, "E took it back"); }
        if f == 206 { assert_eq!(rig.rec().mode, 2, "F: the game's own camera"); assert!(shown.eye.is_none() && !shown.camera_set, "no eye in the game's own view"); }
        if f == 228 { assert_eq!(rig.rec().mode, 0, "F again: back to the eye"); assert!(shown.eye.is_some()); }
        last = shown.eye.or(last);
    }
    assert!(locked, "the module locked the pointer");
    assert!(first_move.is_some_and(|d| d > 0.3), "walking starts the frame after the press, before the sim has heard: {first_move:?}");
    assert!(max_step > 0.7, "ctrl sprinted ({max_step})");
    // The HUD (frame 30): the hotbar's eight blocks, the crosshair and a line for what it is on.
    for want in ["1 Grass $1", "2 Dirt $2", "3 Stone $5", "4 Planks $10", "5 Log $25", "6 Brick $50", "7 Glass $100", "8 Gold $200", "+"] {
        assert!(texts.iter().any(|t| t == want), "{want} in {texts:?}");
    }
    // Settled (more frames standing), the sim and the eye are at the same place.
    let mut e = None;
    for _ in 0..40 { e = rig.frame(0, look(0), 4).eye.or(e); }
    let (e, r) = (e.unwrap(), rig.rec());
    assert!(((e[0] as f64 - r.x).abs() < 1e-3 && (e[2] as f64 - r.z).abs() < 1e-3) && (e[1] as f64 - 13.0 - r.y).abs() < 1e-3, "eye {e:?} sim {r:?}");
    assert!((r.x + 24.0).hypot(r.z + 90.0) > 15.0, "it walked: {r:?}");
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_presentation_predicts_and_never_changes_the_game() { presentation_predicts_and_never_changes_the_game("first-person"); }
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_rhai_presentation_predicts_and_never_changes_the_game() { presentation_predicts_and_never_changes_the_game("first-person-rhai"); }

/// The crosshair's line says what it is on: the spikes left and the refund on a ground block.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_hud_names_the_block_in_the_crosshair() {
    let mut rig = Rig::new("first-person");
    for _ in 0..10 { rig.frame(0, [0.0, -40.0], 3); }
    let shown = rig.frame(0, [0.0, -40.0], 3);
    assert!(shown.texts.iter().any(|t| t == "Place Grass ($1)"), "{:?}", shown.texts);
    // (A block in the world: the sim places one for a click the presentation cannot see.)
    for g in [&mut rig.a, &mut rig.b] { g.mod_input(0, &[click(RIGHT)], 0, Some([0.0, -40.0]), &[]); }
    for _ in 0..12 { rig.frame(0, [0.0, -40.0], 3); }
    let shown = rig.frame(0, [0.0, -40.0], 3);
    assert!(shown.texts.iter().any(|t| t == "Grass: spikes 1 of 1 left. Mine: +$1"), "{:?}", shown.texts);
    assert_eq!(rig.a.cash, 999.0);
}

/// The presentation module's own effects and props (`spawn_effect`, `prop` on this machine only): a block placed
/// or mined plays its effect once, the Wasm module frames the block in sight with a prop of its own (the sim's
/// props and `place_fx` are untouched), and the checksum (asserted every frame) is the one of a game that never
/// ran the module.
fn presentation_effects_and_props(name: &str, outline: bool) {
    let mut rig = Rig::new(name);
    let look = [0.0, -40.0];
    let run = |rig: &mut Rig, n: u32| -> Vec<String> {
        let mut seen = Vec::new();
        for _ in 0..n {
            let input = Frame0 { slot: 0, dt: 1.0 / 60.0, now: 1.0 + rig.f as f64 / 60.0, look: Some(look), keys: 0, sps: 60.0, screen: [1920.0, 1080.0] };
            rig.layer.pull(&mut rig.a.mod_runtime);
            let drawn = rig.layer.frame(&rig.a, &input);
            let m = rig.layer.take_messages();
            if !m.is_empty() { rig.flight.push_back((rig.f + 3, m)); }
            while rig.flight.front().is_some_and(|(at, _)| *at <= rig.f) {
                let (_, m) = rig.flight.pop_front().unwrap();
                for g in [&mut rig.a, &mut rig.b] { g.mod_input(0, &[], 0, Some(look), &m); }
            }
            seen.extend(drawn.effects.iter().map(|(p, fx, _)| format!("{fx} {p:?}")));
            rig.a.step();
            rig.b.step();
            assert_eq!(rig.a.coop_digest(), rig.b.coop_digest(), "frame {}: the presentation effects or props changed the game", rig.f);
            rig.f += 1;
        }
        seen
    };
    let first = run(&mut rig, 12);
    assert!(first.is_empty(), "nothing yet: {first:?}");
    let sim_props = rig.a.mod_runtime.props.len();
    // Place a block (a click the presentation module cannot see): dust where it lands, once.
    for g in [&mut rig.a, &mut rig.b] { g.mod_input(0, &[click(RIGHT)], 0, Some(look), &[]); }
    let placed = run(&mut rig, 12);
    assert_eq!(placed, ["DustPlacement [-20.0, -76.0]"], "the cell's centre, once");
    let sel = (id(name), "sel".to_owned());
    if outline {
        let p = rig.layer.props.get(&sel).expect("the block in sight is framed");
        assert_eq!((p.asset.as_str(), p.pos[0], p.pos[2], p.visible, p.scale > 1.0), ("mod:first-person/select", -20.0, -76.0, true, true), "{p:?}");
    } else { assert!(rig.layer.props.is_empty()); }
    // The sim's own props are the blocks; the frame is not among them, nor in the game's effects.
    assert_eq!(rig.a.mod_runtime.props.len(), sim_props + 1);
    assert!(!rig.a.mod_runtime.props.keys().any(|(_, i)| i == "sel"));
    assert!(rig.a.place_fx.iter().all(|(_, fx, _)| fx != "DustPlacement" && fx != "CrateBreak"), "{:?}", rig.a.place_fx);
    // Mine it: the break effect once, and the frame goes (there is nothing in sight).
    for g in [&mut rig.a, &mut rig.b] { g.mod_input(0, &[click(LEFT)], 0, Some(look), &[]); }
    let mined = run(&mut rig, 12);
    assert_eq!(mined, ["CrateBreak [-20.0, -76.0]"]);
    assert!(rig.layer.props.is_empty(), "{:?}", rig.layer.props.keys().collect::<Vec<_>>());
    // Standing still, nothing more plays.
    assert!(run(&mut rig, 30).is_empty());
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_presentation_effects_and_props_are_this_machine_only() { presentation_effects_and_props("first-person", true); }
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_rhai_presentation_effects_are_this_machine_only() { presentation_effects_and_props("first-person-rhai", false); }

/// Peak fuel one frame of the presentation module uses, by what the player looks at (it must stay under `FRAME_FUEL`).
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn first_person_fuel_per_frame_stays_in_budget() {
    for (label, look, keys) in [("ground -40", [0.0f32, -40.0], 0u128), ("start pitch -12", [0.0, -12.0], 0), ("horizon", [0.0, 0.0], 0), ("sky", [0.0, 40.0], 0),
        ("walking, -12", [10.0, -12.0], K_W), ("walking sprint, horizon", [10.0, 0.0], K_W | K_CTRL)] {
        let mut rig = Rig::new("first-person");
        for _ in 0..60 { rig.frame(keys, look, 4); }
        eprintln!("fuel {label}: peak {} of {}", rig.layer.peak_fuel, crate::mod_present::FRAME_FUEL);
        // (Half the budget is the margin: a frame that goes over disables the module for the match.)
        assert!(rig.layer.peak_fuel < crate::mod_present::FRAME_FUEL * 3 / 4, "{label}");
    }
}
