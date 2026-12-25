//! Squads: a mod's tower that is a whole group of the game's own towers (the `squad` content edit,
//! `mod_squads.rs`; the army-war example mod uses it for its six squads).
//!
//! The placed tower is the squad's anchor: what the player selects, targets, upgrades and sells. It
//! doesn't attack. Its members are ordinary sub-towers made from the game's own tower tiers, so every
//! one aims, fires, uses its abilities and is drawn exactly as the real tower is. They go when the
//! anchor is sold (`SubTowerSpec::with_parent`) and their pops are the anchor's (`credit_parent`).
//!
//! Members follow the anchor's tier state: `sync_squads` remakes them when it changes. Nothing here
//! runs in a game whose data has no squad (`Book::on`).
use super::{Game, TargetMode};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// A squad's roster: who stands in it at each tier state, and what each next upgrade costs there.
#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, Default)]
pub struct Squad {
    /// Leaders first: they stand in the middle, the last entries on the outside.
    pub roster: Vec<Entry>,
    /// The ground it takes; members stand within this less 4.
    pub radius: f32,
    /// By tier state, the next upgrade's price per path before the difficulty's multiplier (none: no
    /// such upgrade).
    pub costs: HashMap<String, [Option<f64>; 3]>,
}

/// `count` towers of one kind at `tiers`, each by the squad's tier on one of its paths.
#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub tower: String,
    pub count: [u16; 6],
    #[serde(default)]
    pub count_by: usize,
    /// Tier states ("302").
    pub tiers: [String; 6],
    #[serde(default = "stronger")]
    pub tiers_by: usize,
    /// Its range, its attacks' and its buffs' times this (a base camp's village covers the squads
    /// around it).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub reach: f32,
}
fn stronger() -> usize { 1 }
fn one() -> f32 { 1.0 }
fn is_one(v: &f32) -> bool { *v == 1.0 }

impl Entry {
    /// How many stand, and at which tiers, in tier state `t`.
    pub fn at(&self, t: [u8; 3]) -> (usize, &str) {
        (self.count[t[self.count_by].min(5) as usize] as usize, &self.tiers[t[self.tiers_by].min(5) as usize])
    }
}

/// One member of a squad's line-up.
struct Member<'a> {
    tower: &'a str,
    tiers: &'a str,
    reach: f32,
    /// Where it stands from the anchor.
    at: [f32; 2],
}

impl Squad {
    /// The line-up in tier state `t`: staggered rows in a circle, the same left and right, filled from the
    /// middle out in roster order. More members stand closer together on the same ground.
    fn line_up(&self, t: [u8; 3]) -> Vec<Member<'_>> {
        let who: Vec<(&Entry, &str)> = self.roster.iter().flat_map(|e| {
            let (n, tiers) = e.at(t);
            std::iter::repeat_n((e, tiers), n)
        }).collect();
        let mut spots = ranks(who.len(), self.radius - 4.0);
        // (Nearest the middle first; at one distance from the top left, so the order is the same everywhere.)
        let far = |p: &[f32; 2]| ((p[0] * p[0] + p[1] * p[1]) * 16.0) as i32;
        spots.sort_by(|a, b| far(a).cmp(&far(b)).then(a[1].total_cmp(&b[1])).then(a[0].total_cmp(&b[0])));
        who.into_iter().zip(spots).map(|((e, tiers), at)| Member { tower: &e.tower, tiers, reach: e.reach, at }).collect()
    }
}

/// `n` places in rows within `within` of the middle, as far apart as they go (at most 17): each row
/// centred, its neighbours one more or fewer, and the ends of the rows left out in pairs where there is
/// room for more.
fn ranks(n: usize, within: f32) -> Vec<[f32; 2]> {
    let mut step = 17.0f32;
    while n > 0 && step > 0.5 {
        let height = |row: usize, rows: usize| (row as f32 - (rows - 1) as f32 * 0.5) * step * 0.866_025_4;
        let mut best: Option<(usize, Vec<usize>)> = None;
        for rows in 1..=24usize {
            if height(rows - 1, rows) > within { break; }
            for odd in 0..2usize {
                // The most that fit in each row, odd and even in turn.
                let fit: Vec<usize> = (0..rows).map(|r| {
                    let y = height(r, rows);
                    let most = ((within * within - y * y).sqrt() * 2.0 / step) as usize + 1;
                    if most % 2 == (r + odd) % 2 { most } else { most - 1 }
                }).collect();
                let room: usize = fit.iter().sum();
                if room >= n && (room - n) % 2 == 0 && best.as_ref().is_none_or(|b| room < b.0) { best = Some((room, fit)); }
            }
        }
        if let Some((mut room, mut fit)) = best {
            let rows = fit.len();
            let end = |r: usize, k: usize| { let (x, y) = ((k - 1) as f32 * 0.5 * step, height(r, rows)); x * x + y * y };
            while room > n {
                // (The furthest pair of ends goes; the first of equals.)
                let Some(r) = (0..rows).filter(|&r| fit[r] > 1).reduce(|a, b| if end(b, fit[b]) > end(a, fit[a]) { b } else { a }) else { break };
                fit[r] -= 2;
                room -= 2;
            }
            if room == n {
                return fit.iter().enumerate().flat_map(|(r, &k)| (0..k).map(move |c| [(c as f32 - (k - 1) as f32 * 0.5) * step, height(r, rows)])).collect();
            }
        }
        step *= 0.98;
    }
    vec![[0.0; 2]; n]
}

/// Members reload a touch faster or slower in turn (1 on average), so a crowd doesn't fire as one: it
/// looks alive, and the work is spread over the frames.
const PACE: [f32; 5] = [1.0, 1.03, 0.97, 1.015, 0.985];

/// What a squad's members were last made for.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    tiers: [u8; 3],
    target: TargetMode,
    point: Option<[u32; 2]>,
}

/// What the match keeps of its squads.
#[derive(Clone, Debug, Default)]
pub struct Book {
    /// The game data has squads (nothing below runs otherwise).
    pub(super) on: bool,
    /// What each squad's members were last made for, by anchor id.
    made: BTreeMap<u64, Made>,
    /// The members' sub-tower models by tower def and tiers.
    specs: Specs,
}
#[derive(Clone, Default)]
struct Specs(HashMap<(usize, String, u32, usize), Arc<crate::data::SubTowerSpec>>);
impl std::fmt::Debug for Specs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} member models", self.0.len())
    }
}
impl Book {
    pub fn of(tiers: &super::Shared<Vec<Option<crate::data::TowerTiers>>>) -> Book {
        Book { on: tiers.iter().flatten().any(|t| t.squad.is_some()), ..Default::default() }
    }
}

/// What a squad can be told to aim at (`Game::squad_modes`).
const MODES: [TargetMode; 4] = [TargetMode::First, TargetMode::Last, TargetMode::Close, TargetMode::Strong];

/// Frames between two looks for where a squad's mortars aim.
const SPOT: usize = 40;

/// The target modes the members of a squad on First / Close / Last / Strong take in turn, so a crowd
/// isn't all shot at its first bloon: half keep the squad's own mode.
fn spread(mode: TargetMode, k: usize) -> TargetMode {
    use TargetMode::*;
    let rest: [TargetMode; 3] = match mode {
        First => [Close, Strong, Last],
        Last => [Close, Strong, First],
        Close => [First, Strong, Last],
        Strong => [First, Close, Last],
        other => return other,
    };
    match k % 6 {
        1 => rest[0],
        3 => rest[1],
        5 => rest[2],
        _ => mode,
    }
}

impl Game {
    /// The squad tower `t` is (none: an ordinary tower).
    pub fn squad_of(&self, t: usize) -> Option<&Squad> {
        let tw = self.towers.get(t).filter(|tw| tw.sub.is_none())?;
        self.tower_tiers[tw.def].as_ref()?.squad.as_ref()
    }

    /// Tower `t` stands for itself: placed by the player or a squad's member, not a sub-tower of
    /// another (nor a squad's anchor, which only holds its members).
    pub(super) fn real_tower(&self, t: usize) -> bool {
        match &self.towers[t].sub {
            Some(s) => s.spec.squad,
            None => !self.squads.on || self.squad_of(t).is_none(),
        }
    }

    /// What tower `def` in hand shows at `at`: itself, or a squad's first line-up (tower def, tier
    /// state, where).
    pub fn in_hand(&self, def: usize, at: [f32; 2]) -> Vec<(usize, String, [f32; 2])> {
        let Some(squad) = self.tower_tiers[def].as_ref().and_then(|t| t.squad.as_ref()) else { return vec![(def, "000".into(), at)] };
        squad.line_up([0; 3]).into_iter().filter_map(|m| {
            Some((self.tower_defs.iter().position(|d| d.0 == m.tower)?, m.tiers.to_owned(), [at[0] + m.at[0], at[1] + m.at[1]]))
        }).collect()
    }

    /// Whether a squad of ships at `p` has water under all of it (any other tower: yes).
    pub(super) fn squad_afloat(&self, def: usize, p: [f32; 2]) -> bool {
        let Some(squad) = self.tower_tiers[def].as_ref().filter(|_| self.squads.on).and_then(|t| t.squad.as_ref()) else { return true };
        let r = squad.radius - 4.0;
        [[1.0, 0.0], [0.7, 0.7], [0.0, 1.0], [-0.7, 0.7], [-1.0, 0.0], [-0.7, -0.7], [0.0, -1.0], [0.7, -0.7]].iter()
            .all(|d| self.water_at([p[0] + d[0] * r, p[1] + d[1] * r]))
    }

    /// What squad `t`'s next upgrade on `path` costs before the difficulty's multiplier (none: `t` is no
    /// squad).
    pub(super) fn squad_cost(&self, t: usize, path: usize) -> Option<f64> {
        self.squad_of(t)?.costs.get(&self.towers[t].tier_key())?[path]
    }

    /// The target modes squad `t` offers: Point too with mortars in it, which then all fire where the
    /// player points.
    pub(super) fn squad_modes(&self, t: usize) -> Vec<TargetMode> {
        let mut modes = MODES.to_vec();
        if self.squad_members(self.towers[t].id).any(|m| self.has_point_attack(m)) { modes.push(TargetMode::Point); }
        modes
    }

    /// The members standing now: tower indices, in the order they were made.
    pub fn squad_members(&self, id: u64) -> impl Iterator<Item = usize> + '_ {
        self.towers.iter().enumerate().filter(move |(_, t)| t.sub.as_ref().is_some_and(|s| s.parent == id && s.spec.squad)).map(|(i, _)| i)
    }

    /// Makes, remakes or removes the members of every squad whose state changed since they were made.
    pub(crate) fn sync_squads(&mut self) {
        if !self.squads.on {
            return;
        }
        if self.steps as usize % SPOT == 0 {
            self.spot();
        }
        let mut now: Vec<(u64, Made)> = Vec::new();
        for (t, tw) in self.towers.iter().enumerate() {
            if self.squad_of(t).is_some() {
                now.push((tw.id, Made { tiers: tw.tiers, target: tw.target, point: tw.point.map(|p| p.map(f32::to_bits)) }));
            }
        }
        if self.squads.made.len() == now.len() && now.iter().all(|(id, m)| self.squads.made.get(id) == Some(m)) {
            return;
        }
        let was = std::mem::take(&mut self.squads.made);
        for (id, made) in &now {
            match was.get(id) {
                Some(old) if old == made => {}
                Some(old) if old.tiers == made.tiers => self.squad_orders(*id, made.target),
                _ => self.muster(*id),
            }
        }
        if was.keys().any(|id| now.iter().all(|(n, _)| n != id)) {
            // A squad left with its members; what the members had made (a carrier's planes) goes too.
            let ids: std::collections::HashSet<u64> = self.towers.iter().map(|t| t.id).collect();
            for i in (0..self.towers.len()).rev() {
                if self.towers[i].sub.as_ref().is_some_and(|s| (s.pet || s.spec.with_parent) && !ids.contains(&s.parent)) {
                    self.towers.remove(i);
                    self.removed.push((i, usize::MAX));
                }
            }
        }
        self.squads.made = now.into_iter().collect();
    }

    /// Makes squad `id`'s members for its state. One whose place in the squad had the same tower and
    /// tiers already stays as it is, with its cooldowns.
    fn muster(&mut self, id: u64) {
        let Some(t) = self.towers.iter().position(|x| x.id == id) else { return };
        let (at, target, tiers) = (self.towers[t].pos, self.towers[t].target, self.towers[t].tiers);
        let Some(members) = self.squad_of(t).map(|s| s.line_up(tiers).into_iter().map(|m| (m.tower.to_owned(), m.tiers.to_owned(), m.reach, m.at)).collect::<Vec<_>>()) else { return };
        let mut standing: Vec<(String, String, [u32; 2], u64)> = self.squad_members(id).map(|i| {
            let tw = &self.towers[i];
            (self.tower_defs[tw.def].0.clone(), tw.tier_key(), tw.pos.map(f32::to_bits), tw.id)
        }).collect();
        let mut fresh = Vec::new();
        for m in members {
            let p = [at[0] + m.3[0], at[1] + m.3[1]];
            match standing.iter().position(|s| s.0 == m.0 && s.1 == m.1 && s.2 == p.map(f32::to_bits)) {
                Some(k) => { standing.swap_remove(k); }
                None => fresh.push((m, p)),
            }
        }
        let gone: std::collections::HashSet<u64> = standing.into_iter().map(|s| s.3).collect();
        // (A member's own sub-towers, an Engineer's sentries, go with it.)
        for i in (0..self.towers.len()).rev() {
            let o = &self.towers[i];
            if gone.contains(&o.id) || o.sub.as_ref().is_some_and(|s| gone.contains(&s.parent)) {
                self.towers.remove(i);
                self.removed.push((i, usize::MAX));
            }
        }
        // (One placement sound and effect for the lot: the anchor's.)
        let (fx, sounds) = (self.place_fx.len(), self.sfx.len());
        for (k, ((tower, tiers, reach, _), p)) in fresh.into_iter().enumerate() {
            let Some(def) = self.tower_defs.iter().position(|d| d.0 == tower) else { continue };
            let Some(tier) = self.tower_tiers[def].as_ref().and_then(|x| x.tiers.get(&tiers)).cloned() else { continue };
            let Some(spec) = self.member_spec(def, &tiers, reach, k % PACE.len(), tier) else { continue };
            let made = self.next_id;
            self.spawn_sub(spec, p, id, false);
            let Some(i) = self.towers.iter().rposition(|x| x.id == made) else { continue };
            // (Its own kind: buffs, tower sets and the renderer read these as for a placed tower.)
            let b = tiers.as_bytes();
            self.towers[i].def = def;
            self.towers[i].tiers = [b[0] - b'0', b[1] - b'0', b[2] - b'0'];
            // What a placed tower's making does and a sub-tower's leaves out.
            self.crit_preroll(i);
            self.random_pos_init(i);
            self.spirit_init(i);
            self.sync_pets(i);
            if let Some(&m) = self.target_modes(i).first() {
                self.towers[i].target = m;
            }
            self.init_point(i);
        }
        self.place_fx.truncate(fx);
        self.sfx.truncate(sounds);
        self.squad_orders(id, target);
    }

    /// The members' target modes and point from the anchor's.
    fn squad_orders(&mut self, id: u64, mode: TargetMode) {
        let Some(point) = self.towers.iter().find(|x| x.id == id).map(|x| x.point) else { return };
        let all: Vec<usize> = self.squad_members(id).collect();
        for (k, i) in all.into_iter().enumerate() {
            let modes = self.target_modes(i);
            let want = spread(mode, k);
            if modes.contains(&want) {
                self.set_target(i, want);
            } else if modes.contains(&mode) {
                self.set_target(i, mode);
            } else if let Some(&m) = modes.first() && !modes.contains(&self.towers[i].target) {
                self.set_target(i, m);
            }
            if point.is_some() && mode == TargetMode::Point && self.has_point_attack(i) {
                self.towers[i].point = point;
            }
        }
    }

    /// Members that fire at a set point (mortars) get one on the crowd, each its own share of it, a
    /// little ahead of the bloon it was taken from. While the squad itself is on Point they all take
    /// the player's.
    fn spot(&mut self) {
        let aiming: Vec<usize> = (0..self.towers.len()).filter(|&i| {
            self.towers[i].sub.as_ref().is_some_and(|s| s.spec.squad && self.towers.iter().find(|a| a.id == s.parent).is_some_and(|a| a.point.is_none() || a.target != TargetMode::Point))
                && self.has_point_attack(i)
        }).collect();
        if aiming.is_empty() {
            return;
        }
        let mut crowd: Vec<(f32, usize, u64)> = self.bloons.iter().filter(|b| !b.off_track() && !self.bloon_nontarget(b)).map(|b| (b.dist, b.path as usize, b.id)).collect();
        if crowd.is_empty() {
            return;
        }
        crowd.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.cmp(&b.2)));
        // (Two thirds at the front half of the crowd.)
        for (k, i) in aiming.into_iter().enumerate() {
            let share = (k * 7 % 12) as f32 / 12.0;
            let (dist, path, _) = crowd[(share * share * crowd.len() as f32) as usize];
            let Some(track) = self.tracks.get(path) else { continue };
            self.towers[i].point = Some(track.pos(dist + 25.0));
        }
    }

    /// The sub-tower model of a member: one per kind, tiers and pace, shared by every squad.
    fn member_spec(&mut self, def: usize, tiers: &str, reach: f32, pace: usize, mut tier: Arc<crate::data::Tier>) -> Option<Arc<crate::data::SubTowerSpec>> {
        let key = (def, tiers.to_owned(), reach.to_bits(), pace);
        if let Some(s) = self.squads.specs.0.get(&key) {
            return Some(s.clone());
        }
        let (name, d) = &self.tower_defs[def];
        // (Every other field is what the game's data leaves out: `SubTowerSpec`'s defaults.)
        let mut spec: crate::data::SubTowerSpec = serde_json::from_value(serde_json::json!({
            "name": name, "id": name, "radius": d.radius, "place_radius": 0.0, "lifespan": 0.0,
            "tier": {"range": 0.0, "attacks": []}, "credit_parent": true, "with_parent": true, "squad": true, "selectable": false,
        })).ok()?;
        if reach != 1.0 || PACE[pace] != 1.0 {
            let own = Arc::make_mut(&mut tier);
            own.range *= reach;
            for a in &mut own.attacks {
                a.range *= reach;
                for w in &mut a.weapons { w.rate *= PACE[pace]; }
            }
        }
        spec.tier = tier;
        let spec = Arc::new(spec);
        self.squads.specs.0.insert(key, spec.clone());
        Some(spec)
    }
}

/// Every size of squad stands in rows that are the same left and right, inside its circle.
#[test]
fn ranks_are_even() {
    for n in 1..=200 {
        let v = ranks(n, 26.0);
        assert_eq!(v.len(), n);
        for p in &v {
            assert!(p[0] * p[0] + p[1] * p[1] < 26.1 * 26.1, "{n}: {p:?}");
            assert!(v.iter().any(|q| (q[0] + p[0]).abs() < 0.01 && (q[1] - p[1]).abs() < 0.01), "{n}: {p:?} has no twin");
            assert_eq!(v.iter().filter(|q| (q[0] - p[0]).abs() < 0.3 && (q[1] - p[1]).abs() < 0.3).count(), 1, "{n}: two on one spot");
        }
    }
}
