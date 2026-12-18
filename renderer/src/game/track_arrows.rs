//! The arrows the game runs along the track before a round (Simulation.Bloons.TrackArrowManager and
//! Simulation.Track.TrackArrow). Display only: it reads the game and keeps its own state (no sim RNG,
//! no entity ids). Data: game/track_arrows.json (tools/assets/export_track_arrows.py).
//!
//! VERIFIED-DECOMP (58.2):
//! - On at OnMatchReadyOrRestart; off (its arrows destroyed) at OnRoundStart; on again at OnRoundEnd
//!   only while the rounds ended so far are fewer than the spawner's unique rounds (1 for a plain
//!   splitter, the path count of an alternating one). MapEvent.trackArrowsOnTrigger isn't handled.
//! - Activate: the spawn paths of the next round and those paths' leak paths; EmitArrow skips
//!   PathModel.hideTrackArrows.
//! - Process: pulses of `count` arrows `sub_rate` frames apart, `rate` frames after the last.
//! - AttachToPath: a spawn arrow from spawnDist - buffer for `distance`; an exit arrow from
//!   leakDist + buffer - distance. Both move `speed` a frame, turned along the path; the colour
//!   runs from the first pair (spawn) or the second (exit) over the distance.

use super::Game;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Clone, Default)]
pub struct MapArrows {
    #[serde(default)]
    pub distance: Option<f32>,
    #[serde(default)]
    pub count: Option<i32>,
    #[serde(default)]
    pub hidden: Vec<i64>,
}

#[derive(Deserialize, Clone)]
pub struct ArrowData {
    pub speed: f32,
    pub rate: i32,
    pub sub_rate: i32,
    pub count: i32,
    pub distance: f32,
    pub buffer: f32,
    pub first: [[f32; 4]; 2],
    pub second: [[f32; 4]; 2],
    pub size: [f32; 2],
    #[serde(default)]
    pub maps: HashMap<String, MapArrows>,
}

struct Arrow {
    track: usize,
    dist: f32,
    travelled: f32,
    /// The leak path an exit arrow is on its way down (None: a spawn arrow).
    exit: Option<usize>,
}

/// One arrow to draw: ground position, unit heading, colour.
pub struct Shown {
    pub pos: [f32; 2],
    pub dir: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Default)]
pub struct TrackArrows {
    /// The game's step count at the last update (None: nothing seen yet).
    seen: Option<u64>,
    active: bool,
    was_round: bool,
    rounds_ended: usize,
    pulse: i32,
    next: i32,
    sub: i32,
    spawn: Vec<usize>,
    leak: Vec<usize>,
    count: i32,
    distance: f32,
    arrows: Vec<Arrow>,
}

impl TrackArrows {
    /// Follows the game: call once a drawn frame.
    pub fn update(&mut self, game: &Game, data: &ArrowData, map: &str) {
        let now = game.sim_elapsed;
        // A new match (or a restart / load): OnMatchReadyOrRestart.
        if self.seen.is_none_or(|s| now < s) {
            *self = TrackArrows { seen: Some(now), was_round: game.round_active, ..Default::default() };
            if !game.round_active {
                self.activate(game, data, map);
            }
        }
        if game.round_active != self.was_round {
            self.was_round = game.round_active;
            if game.round_active {
                self.active = false;
                self.arrows.clear();
            } else {
                self.rounds_ended += 1;
                if self.rounds_ended < game.spawn_route.as_ref().map_or(1, |r| r.unique_rounds()) {
                    self.activate(game, data, map);
                }
            }
        }
        // (At most a second's worth: a long stall doesn't replay.)
        let steps = (now - self.seen.unwrap_or(now)).min(60);
        self.seen = Some(now);
        for _ in 0..steps {
            self.step(game, data);
        }
    }

    fn activate(&mut self, game: &Game, data: &ArrowData, map: &str) {
        let own = data.maps.get(map);
        self.active = true;
        self.arrows.clear();
        (self.pulse, self.next, self.sub) = (0, 0, 0);
        self.count = own.and_then(|m| m.count).unwrap_or(data.count);
        self.distance = own.and_then(|m| m.distance).unwrap_or(data.distance);
        let shown = |t: &usize| !own.is_some_and(|m| game.track_ids.get(*t).is_some_and(|id| m.hidden.contains(id)));
        let spawn: Vec<usize> = match &game.spawn_route {
            Some(r) => r.paths_for_round(game.round as i32),
            None => game.spawn_tracks.to_vec(),
        };
        let mut leak = Vec::new();
        let mut walked = vec![false; game.tracks.len()];
        let mut todo = spawn.clone();
        while let Some(t) = todo.pop() {
            if t >= walked.len() || std::mem::replace(&mut walked[t], true) {
                continue;
            }
            match game.track_exit.get(t).map(|e| e.0.as_slice()).unwrap_or(&[]) {
                [] => leak.push(t),
                on => todo.extend(on),
            }
        }
        leak.sort_unstable();
        self.spawn = spawn.into_iter().filter(|t| *t < game.tracks.len() && shown(t)).collect();
        self.leak = leak.into_iter().filter(shown).collect();
    }

    fn step(&mut self, game: &Game, data: &ArrowData) {
        let distance = self.distance;
        self.arrows.retain_mut(|a| {
            a.travelled += data.speed;
            a.dist += data.speed;
            walk(game, a);
            a.travelled <= distance
        });
        if !self.active {
            return;
        }
        self.pulse -= 1;
        self.next -= 1;
        if self.pulse <= 0 {
            self.sub = 0;
            self.pulse = data.sub_rate * self.count + data.rate;
        }
        if self.next > 0 {
            return;
        }
        for &t in &self.spawn {
            let start = game.track_ends.get(t).and_then(|e| e.0).unwrap_or(0.0);
            self.arrows.push(Arrow { track: t, dist: (start - data.buffer).max(0.0), travelled: 0.0, exit: None });
        }
        for &t in &self.leak {
            let end = game.track_ends.get(t).and_then(|e| e.1).unwrap_or_else(|| game.tracks[t].length());
            let mut a = Arrow { track: t, dist: end + data.buffer - distance, travelled: 0.0, exit: Some(t) };
            walk(game, &mut a);
            self.arrows.push(a);
        }
        if self.sub >= self.count - 1 {
            self.next = self.pulse;
        } else {
            self.sub += 1;
            self.next = data.sub_rate;
        }
    }

    pub fn shown<'a>(&'a self, game: &'a Game, data: &'a ArrowData) -> impl Iterator<Item = Shown> + 'a {
        self.arrows.iter().filter_map(move |a| {
            let track = game.tracks.get(a.track)?;
            let d = a.dist.clamp(0.0, track.length());
            let (p, q) = (track.pos((d - 0.5).max(0.0)), track.pos((d + 0.5).min(track.length())));
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let m = (dx * dx + dy * dy).sqrt();
            if m <= 0.0 {
                return None;
            }
            let [from, to] = if a.exit.is_some() { data.second } else { data.first };
            let k = (a.travelled / self.distance).clamp(0.0, 1.0);
            Some(Shown { pos: track.pos(d), dir: [dx / m, dy / m], color: std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k) })
        })
    }
}

/// Path.DistanceToPath: a distance before the path's start or past its end is on the path that
/// feeds it or follows it.
fn walk(game: &Game, a: &mut Arrow) {
    for _ in 0..game.tracks.len() {
        let len = game.tracks[a.track].length();
        if a.dist < 0.0 {
            let Some(&prev) = game.track_entry.get(a.track).and_then(|e| e.0.first()) else { return };
            a.track = prev;
            a.dist += game.tracks[prev].length();
        } else if a.dist > len {
            let on = game.track_exit.get(a.track).map(|e| e.0.as_slice()).unwrap_or(&[]);
            // (An exit arrow takes the way to its own leak path where the splitter leads to it.)
            let Some(&next) = a.exit.and_then(|l| on.iter().find(|&&t| t == l)).or_else(|| on.first()) else { return };
            a.track = next;
            a.dist -= len;
        } else {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sandbox: the arrows come on with the match and a sandbox send (no round starts) doesn't
    /// turn them off (the real sandbox keeps them while bloons are sent).
    #[test]
    #[ignore = "requires locally extracted game data"]
    fn sandbox_arrows_stay_on_after_a_send() {
        let data: ArrowData = serde_json::from_str(
            &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/track_arrows.json")).unwrap(),
        )
        .unwrap();
        let mut g = {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/game.json");
            let mut d: crate::data::GameData = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            d.mode = "Medium Sandbox".into();
            Game::new(d)
        };
        assert!(g.sandbox);
        let mut ta = TrackArrows::default();
        let run = |g: &mut Game, ta: &mut TrackArrows, n: usize| {
            for _ in 0..n {
                g.step();
                ta.update(g, &data, "tutorial");
            }
        };
        run(&mut g, &mut ta, 40);
        assert!(ta.shown(&g, &data).count() > 0, "no arrows before a send");
        assert!(g.sandbox_spawn("Red", false, false, false, 5, 0.5));
        run(&mut g, &mut ta, 90);
        assert!(!g.bloons.is_empty() || g.sandbox_queue.len() < 5);
        assert!(ta.active, "arrows turned off by a sandbox send");
        assert!(ta.shown(&g, &data).count() > 0, "no arrows after a send");
    }
}
