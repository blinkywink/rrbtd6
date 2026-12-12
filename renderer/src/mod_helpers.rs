//! Read helpers by number, for Wasm: one declaration per helper (`helpers!` below) gives it a
//! fixed id, typed arguments and named outputs, and generates `run` (numbers in, numbers out:
//! the `helper` import, `mod_wasm`) and `HELPERS`, the table the SDK's typed wrappers and the
//! docs come from (`mod_schema`). Ids are permanent once in `mod_schema.lock`.
//!
//! Rhai keeps its own helpers (`mod_runtime::helper`), which return maps.
use crate::game::Game;

#[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
pub struct HelperInfo { pub id: u16, pub name: &'static str, pub args: &'static [(&'static str, &'static str)], pub outputs: &'static [&'static str], pub doc: &'static str }
/// The most outputs a helper has.
pub const MAX_OUT: usize = 8;

/// An argument from the f64 a module passes: None if it isn't one.
trait Arg: Sized { fn arg(v: f64) -> Option<Self>; }
impl Arg for f64 { fn arg(v: f64) -> Option<Self> { v.is_finite().then_some(v) } }
impl Arg for f32 { fn arg(v: f64) -> Option<Self> { (v.is_finite() && v.abs() <= 1e9).then_some(v as f32) } }
impl Arg for u8 { fn arg(v: f64) -> Option<Self> { (v.fract() == 0.0 && (0.0..=255.0).contains(&v)).then_some(v as u8) } }
impl Arg for u64 { fn arg(v: f64) -> Option<Self> { (v.fract() == 0.0 && (0.0..=9007199254740992.0).contains(&v)).then_some(v as u64) } }
impl Arg for usize { fn arg(v: f64) -> Option<Self> { (v.fract() == 0.0 && (0.0..=1e9).contains(&v)).then_some(v as usize) } }

macro_rules! helpers {
    ($( $(#[doc = $doc:literal])* $id:literal $name:ident ( $( $a:ident : $t:ty ),* ) -> [ $( $o:ident ),* ] = |$g:ident| $body:expr ; )*) => {
        #[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
        pub const HELPERS: &[HelperInfo] = &[$(HelperInfo {
            id: $id, name: stringify!($name), args: &[$((stringify!($a), stringify!($t))),*], outputs: &[$(stringify!($o)),*], doc: concat!($($doc),*),
        }),*];
        /// Helper `id` with `args`: its outputs written to `out`, how many; None for an unknown
        /// helper, a bad argument, or nothing there (a track that doesn't exist).
        pub fn run(g: &Game, id: u16, args: &[f64], out: &mut [f64; MAX_OUT]) -> Option<usize> {
            match id {
                $($id => {
                    let mut it = args.iter().copied();
                    $( let $a: $t = Arg::arg(it.next()?)?; )*
                    if it.next().is_some() { return None; }
                    let $g = g;
                    let got: [f64; helpers!(@count $($o)*)] = $body?;
                    out[..got.len()].copy_from_slice(&got);
                    Some(got.len())
                })*
                _ => None,
            }
        }
    };
    (@count) => { 0usize };
    (@count $x:ident $($r:ident)*) => { 1usize + helpers!(@count $($r)*) };
}

helpers! {
    /// The co-op slots in the match, as bits (bit n: slot n; 1 in single player).
    1 players() -> [mask] = |g| Some([g.mod_players().iter().fold(0u32, |m, &s| m | 1 << s) as f64]);
    /// Player `slot`'s cash (the acting player's as it is now); none for a slot not in the match.
    2 cash_of(slot: u8) -> [cash] = |g| g.mod_cash_of(slot).map(|c| [c]);
    /// How many tracks the map has.
    3 track_count() -> [count] = |g| Some([g.tracks.len() as f64]);
    /// A track's length and where bloons come on and leave.
    4 track_info(path: usize) -> [length, spawn_dist, leak_dist] = |g| g.mod_track_info(path).map(|(l, s, e)| [l as f64, s as f64, e as f64]);
    /// The point `distance` along a track, and its heading.
    5 point_at(path: usize, distance: f32) -> [x, y, heading] = |g| g.mod_track_point_at(path, distance).map(|(p, h)| [p[0] as f64, p[1] as f64, h as f64]);
    /// The track point nearest (`x`, `y`): its track, distance along it, position, heading and how far away it is.
    6 closest_point(x: f32, y: f32) -> [path, distance, x, y, heading, dist_to_track] = |g| g.mod_closest_track_point([x, y])
        .map(|(p, d, pos, h, to)| [p as f64, d as f64, pos[0] as f64, pos[1] as f64, h as f64, to as f64]);
    /// Tower `tower`'s ability `index` (0 up to `tower.abilities`): seconds of cooldown left, its
    /// full cooldown, 1 if it can be used now, and its uses this round.
    7 ability(tower: u64, index: usize) -> [cooldown_left, cooldown, ready, uses] = |g| g.mod_ability(tower, index);
    /// The xp hero `tower` needs for `level` (2 up); none for a level it doesn't have.
    8 hero_level_xp(tower: u64, level: u8) -> [xp] = |g| g.mod_hero_level_xp(tower, level).map(|x| [x]);
    /// What tower `tower`'s next upgrade on `path` costs the acting player now (a hero: its next
    /// level); none if it has none or the crosspath rule doesn't allow it.
    9 next_upgrade(tower: u64, path: usize) -> [cost] = |g| g.mod_next_upgrade(tower, path).map(|c| [c]);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mod_helpers_ids_are_unique_and_fit() {
        let mut ids: Vec<u16> = HELPERS.iter().map(|h| h.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), HELPERS.len());
        assert!(HELPERS.iter().all(|h| h.outputs.len() <= MAX_OUT));
    }
    #[test]
    #[ignore = "requires locally extracted game data"]
    fn mod_helpers_answer_as_rhai_does() {
        let g = crate::game::tests_support::game();
        let mut out = [0.0; MAX_OUT];
        assert_eq!(run(&g, 1, &[], &mut out), Some(1));
        assert_eq!(out[0], 1.0, "single player: slot 0");
        assert_eq!(run(&g, 2, &[0.0], &mut out), Some(1));
        assert_eq!(out[0], g.cash);
        assert_eq!(run(&g, 2, &[1.0], &mut out), None, "no slot 1 in single player");
        assert_eq!(run(&g, 2, &[0.5], &mut out), None, "a fraction isn't a slot");
        assert_eq!(run(&g, 3, &[], &mut out), Some(1));
        assert_eq!(out[0], g.tracks.len() as f64);
        let (len, ..) = g.mod_track_info(0).unwrap();
        assert_eq!(run(&g, 4, &[0.0], &mut out), Some(3));
        assert_eq!(out[0], len as f64);
        assert_eq!(run(&g, 4, &[99.0], &mut out), None);
        let p = g.mod_track_point_at(0, 100.0).unwrap();
        assert_eq!(run(&g, 5, &[0.0, 100.0], &mut out), Some(3));
        assert_eq!([out[0], out[1]], [p.0[0] as f64, p.0[1] as f64]);
        assert_eq!(run(&g, 6, &[out[0], out[1]], &mut out), Some(6));
        assert!(out[5] < 1e-3, "on the track");
        assert_eq!(run(&g, 3, &[1.0], &mut out), None, "too many arguments");
        assert_eq!(run(&g, 99, &[], &mut out), None);
    }
}
