//! World size: a mod can make the map `scale` times larger than the game's 300 x 232 arena (the
//! `world` content edit, `mod_squads.rs`), while towers, bloons, ranges and speeds keep their real
//! sizes. A match on it plays like the normal game seen from further out.
//!
//! The map's own numbers (tracks, areas, heights, terrain) are scaled once, before the match is made
//! (`WorldSize::apply`); the few places in the simulation that know the arena's bounds ask `x()` and
//! `z()`; the renderer draws the map model and frames the camera by `scale()`. At scale 1 every one
//! of them is the number it always was.
use crate::data::{MapData, MapPath};

/// `Constants.worldXMin/Max`, `worldZMin/Max` (the wide-screen flag that adds 28 to X is
/// compiled to `false`).
const WORLD_X: f32 = 150.0;
const WORLD_Z: f32 = 116.0;

// One match at a time in the game (its simulation may be on another thread than the renderer);
// tests run many matches side by side, each on its own thread.
#[cfg(not(test))]
static SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);
#[cfg(test)]
thread_local! { static SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0f32) }; }

/// How many times larger than the game's arena the world is (1: the game's).
#[inline]
pub fn scale() -> f32 {
    #[cfg(not(test))]
    return f32::from_bits(SCALE.load(std::sync::atomic::Ordering::Relaxed));
    #[cfg(test)]
    return SCALE.with(|s| s.get());
}
pub(super) fn set_scale(k: f32) {
    #[cfg(not(test))]
    SCALE.store(k.to_bits(), std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    SCALE.with(|s| s.set(k));
}
/// Half the world's width and depth.
#[inline]
pub fn x() -> f32 { WORLD_X * scale() }
#[inline]
pub fn z() -> f32 { WORLD_Z * scale() }
/// The collision grid's cells across and down (40 x 33 on the game's arena).
pub(super) fn cells() -> (i32, i32) {
    (((x() * 2.0 + 104.0) / 10.0) as i32, ((z() * 2.0 + 104.0) / 10.0) as i32)
}

/// The `world` content edit.
#[derive(serde::Deserialize, serde::Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WorldSize {
    /// 1 to 5.
    pub scale: f32,
    /// Each track becomes this many side by side (1 to 9, odd), so a crowd fills the road.
    #[serde(default = "one")]
    pub lanes: u8,
    /// World units between neighbouring lanes.
    #[serde(default)]
    pub gap: f32,
}
fn one() -> u8 { 1 }

impl WorldSize {
    pub fn validate(&self) -> Result<(), String> {
        if !(1.0..=5.0).contains(&self.scale) || !(1..=9).contains(&self.lanes) || self.lanes % 2 == 0 || !(0.0..=40.0).contains(&self.gap) {
            return Err("World size needs scale 1 to 5, lanes 1, 3, 5, 7 or 9 and gap 0 to 40".into());
        }
        Ok(())
    }

    /// Scales `map` and splits its tracks into lanes. The map's own events and removable objects
    /// (`logic`) and special track splitters are left out: their numbers aren't scaled.
    pub fn apply(&self, map: &mut MapData) {
        let k = self.scale;
        let p2 = |p: &mut [f32; 2]| { p[0] *= k; p[1] *= k; };
        map.path.iter_mut().for_each(p2);
        for a in &mut map.areas {
            a.points.iter_mut().for_each(p2);
            a.holes.iter_mut().flatten().for_each(p2);
            a.blockers.iter_mut().flatten().for_each(|v| *v *= k);
            a.height *= k;
            a.render_offset *= k;
        }
        if let Some(t) = &mut map.terrain {
            p2(&mut t.min);
            p2(&mut t.max);
        }
        map.logic = None;
        map.reverse_paths.clear();
        for p in &mut map.paths { scale_path(p, k); }
        if self.lanes > 1 {
            map.spawner = None;
            map.reverse_spawner = None;
            if map.paths.iter().filter(|p| p.active && p.points.len() > 1).count() == 0 {
                map.paths = vec![plain(map.path.clone())];
            }
            let one = std::mem::take(&mut map.paths);
            // (Lane order: neighbours in the list are far apart, so bloons sent in turn spread out.)
            let half = i32::from(self.lanes / 2);
            let mut order: Vec<i32> = (-half..=half).collect();
            order.sort_by_key(|&l| ((l + half) * 2 % i32::from(self.lanes), l));
            for (n, l) in order.into_iter().enumerate() {
                map.paths.extend(one.iter().map(|p| lane(p, l as f32 * self.gap, n as i64)));
            }
            // (The camera, towers and hints read `path` as the middle of the road.)
        }
    }
}

/// A plain route along `points`.
fn plain(points: Vec<[f32; 2]>) -> MapPath {
    serde_json::from_value(serde_json::json!({ "points": points })).expect("a route needs only its points")
}

/// The path's own point caches are dropped: `complete_map_path` makes them again from the points.
fn scale_path(p: &mut MapPath, k: f32) {
    p.points.iter_mut().for_each(|q| { q[0] *= k; q[1] *= k; });
    p.points_z.iter_mut().for_each(|z| *z *= k);
    (p.dists, p.quick, p.quick_rot, p.quick_z) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    (p.spawn, p.leak, p.until_leak) = (None, None, None);
    p.custom_width = p.custom_width.map(|w| w * k);
}

/// Copy `n` of path `p`, moved `off` to its side. Its splitters lead to the same copy's paths.
fn lane(p: &MapPath, off: f32, n: i64) -> MapPath {
    // (Path ids are Unity's: far apart enough that a copy's never meets another's.)
    let id = |i: i64| if i == 0 && n == 0 { 0 } else { i.wrapping_mul(16).wrapping_add(n) };
    let mut q = p.clone();
    q.id = id(p.id);
    q.entry = p.entry.iter().map(|&i| id(i)).collect();
    q.exit = p.exit.iter().map(|&i| id(i)).collect();
    if p.exit_splitter != 0 { q.exit_splitter = id(p.exit_splitter); }
    if p.entry_splitter != 0 { q.entry_splitter = id(p.entry_splitter); }
    if off != 0.0 { q.points = beside(&p.points, off); }
    q
}

/// The line `off` to the left of `pts`: each point moved along the mean of its two sides' normals
/// (at most twice `off` at a sharp corner), so lanes keep their distance round bends.
fn beside(pts: &[[f32; 2]], off: f32) -> Vec<[f32; 2]> {
    let normal = |a: [f32; 2], b: [f32; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt();
        (l > 1e-4).then(|| [-dy / l, dx / l])
    };
    let n = pts.len();
    (0..n).map(|i| {
        let before = (0..i).rev().find_map(|j| normal(pts[j], pts[i]));
        let after = (i + 1..n).find_map(|j| normal(pts[i], pts[j]));
        let (u, v) = match (before, after) {
            (Some(u), Some(v)) => (u, v),
            (Some(u), None) | (None, Some(u)) => (u, u),
            (None, None) => return pts[i],
        };
        let m = [u[0] + v[0], u[1] + v[1]];
        let l2 = m[0] * m[0] + m[1] * m[1];
        // (The mitre: 2 / |u + v|^2 of u + v; a turn back on itself keeps the way it came.)
        let k = if l2 < 0.5 { return [pts[i][0] + u[0] * off, pts[i][1] + u[1] * off] } else { 2.0 / l2 };
        [pts[i][0] + m[0] * k * off, pts[i][1] + m[1] * k * off]
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_games_arena_is_unchanged_at_scale_one() {
        assert_eq!((scale(), x(), z(), cells()), (1.0, 150.0, 116.0, (40, 33)));
        let text = r#"{"path":[[-158,-20],[0,-20],[0,60],[158,60]],"areas":[{"type":2,"points":[[-150,-116],[150,-116],[150,116]],"height":2}]}"#;
        let mut map: MapData = serde_json::from_str(text).unwrap();
        WorldSize { scale: 1.0, lanes: 1, gap: 0.0 }.apply(&mut map);
        assert_eq!(map.path, vec![[-158.0, -20.0], [0.0, -20.0], [0.0, 60.0], [158.0, 60.0]]);
        assert_eq!((map.areas[0].points[2], map.areas[0].height, map.paths.len()), ([150.0, 116.0], 2.0, 0));
    }
    #[test]
    fn lanes_keep_their_distance_round_a_corner() {
        let mut map: MapData = serde_json::from_str(r#"{"path":[[-158,-20],[0,-20],[0,60],[158,60]],"areas":[]}"#).unwrap();
        WorldSize { scale: 4.0, lanes: 5, gap: 9.0 }.apply(&mut map);
        assert_eq!(map.paths.len(), 5);
        let ids: std::collections::HashSet<i64> = map.paths.iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), 5, "each lane is its own route");
        // Corner (0, -80): the outermost lanes pass 18 either side of it on both legs.
        let mut corner: Vec<[f32; 2]> = map.paths.iter().map(|p| p.points[1]).collect();
        corner.sort_by(|a, b| a[0].total_cmp(&b[0]));
        assert_eq!(corner[0], [-18.0, -62.0]);
        assert_eq!(corner[4], [18.0, -98.0]);
        // Lanes sent one after the other aren't neighbours.
        assert!(map.paths.windows(2).all(|w| (w[0].points[0][1] - w[1].points[0][1]).abs() > 9.5));
    }
}
