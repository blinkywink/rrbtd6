// Generated from renderer/src/mod_helpers.rs by mod_schema's `generated_files_are_current` test
// (RRBTD6_BLESS=1 rewrites it). Don't edit.

use crate::abi::host_helper;
fn run<const N: usize>(id: u32, args: &[f64]) -> Option<[f64; N]> {
    let mut out = [0.0; N];
    let k = unsafe { host_helper(id, args.as_ptr(), args.len(), out.as_mut_ptr(), N) };
    (k == N as i32).then_some(out)
}

///The co-op slots in the match, as bits (bit n: slot n; 1 in single player).
pub fn players() -> Option<f64> { run::<1>(1, &[]).map(|o| o[0]) }

///Player `slot`'s cash (the acting player's as it is now); none for a slot not in the match.
pub fn cash_of(slot: u8) -> Option<f64> { run::<1>(2, &[slot as f64]).map(|o| o[0]) }

///How many tracks the map has.
pub fn track_count() -> Option<f64> { run::<1>(3, &[]).map(|o| o[0]) }

///A track's length and where bloons come on and leave.
pub fn track_info(path: u32) -> Option<TrackInfo> { run::<3>(4, &[path as f64]).map(|o| TrackInfo { length: o[0], spawn_dist: o[1], leak_dist: o[2] }) }
/// `track_info`'s answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackInfo {
    /// `length`.
    pub length: f64,
    /// `spawn_dist`.
    pub spawn_dist: f64,
    /// `leak_dist`.
    pub leak_dist: f64,
}

///The point `distance` along a track, and its heading.
pub fn point_at(path: u32, distance: f64) -> Option<PointAt> { run::<3>(5, &[path as f64, distance as f64]).map(|o| PointAt { x: o[0], y: o[1], heading: o[2] }) }
/// `point_at`'s answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointAt {
    /// `x`.
    pub x: f64,
    /// `y`.
    pub y: f64,
    /// `heading`.
    pub heading: f64,
}

///The track point nearest (`x`, `y`): its track, distance along it, position, heading and how far away it is.
pub fn closest_point(x: f64, y: f64) -> Option<ClosestPoint> { run::<6>(6, &[x as f64, y as f64]).map(|o| ClosestPoint { path: o[0], distance: o[1], x: o[2], y: o[3], heading: o[4], dist_to_track: o[5] }) }
/// `closest_point`'s answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClosestPoint {
    /// `path`.
    pub path: f64,
    /// `distance`.
    pub distance: f64,
    /// `x`.
    pub x: f64,
    /// `y`.
    pub y: f64,
    /// `heading`.
    pub heading: f64,
    /// `dist_to_track`.
    pub dist_to_track: f64,
}

///Tower `tower`'s ability `index` (0 up to `tower.abilities`): seconds of cooldown left, its full cooldown, 1 if it can be used now, and its uses this round.
pub fn ability(tower: f64, index: u32) -> Option<Ability> { run::<4>(7, &[tower as f64, index as f64]).map(|o| Ability { cooldown_left: o[0], cooldown: o[1], ready: o[2], uses: o[3] }) }
/// `ability`'s answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ability {
    /// `cooldown_left`.
    pub cooldown_left: f64,
    /// `cooldown`.
    pub cooldown: f64,
    /// `ready`.
    pub ready: f64,
    /// `uses`.
    pub uses: f64,
}

///The xp hero `tower` needs for `level` (2 up); none for a level it doesn't have.
pub fn hero_level_xp(tower: f64, level: u8) -> Option<f64> { run::<1>(8, &[tower as f64, level as f64]).map(|o| o[0]) }

///What tower `tower`'s next upgrade on `path` costs the acting player now (a hero: its next level); none if it has none or the crosspath rule doesn't allow it.
pub fn next_upgrade(tower: f64, path: u32) -> Option<f64> { run::<1>(9, &[tower as f64, path as f64]).map(|o| o[0]) }
