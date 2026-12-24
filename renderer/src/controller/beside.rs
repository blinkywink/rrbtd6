//! The right stick with a tower in hand (docs/dev/CONTROLLER.md): the hand hops from one placed tower to the next, each
//! time to the nearest open spot beside it. It never places anything: A does.
use super::core::{Core, MatchView, Out};
use super::play::{Field, towards};
use macroquad::math::Vec2;

/// How far from a tower's middle a spot is still beside it, and how finely it's looked for (map units, and spots on
/// a ring).
const FAR: f32 = 40.0;
const RING: f32 = 2.0;
const SPOTS: usize = 32;
/// The hand is still where it hopped to within this many map units: tiny steps don't change which tower comes next.
const STILL: f32 = 12.0;
/// Towers without an open spot are passed over, this many at most.
const PASSED: usize = 5;
/// A hop goes at least this far on (map units), or it would look like nothing happened.
const ON: f32 = 4.0;

/// The tower the hand was last put beside, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beside { tower: u64, at: Vec2 }

/// The nearest open spot to a tower; of those as near as each other, the one nearest to the hand that's `ahead` of it.
/// None too when there's only room where the hand has been.
pub fn spot(field: &dyn Field, tower: u64, hand: Vec2, ahead: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    let ring = |r: f32| (0..SPOTS).filter_map(|k| field.around(tower, Vec2::from_angle(k as f32 / SPOTS as f32 * std::f32::consts::TAU) * r))
        .filter(|p| field.fits(*p)).min_by(|a, b| (!ahead(*a), a.distance(hand)).partial_cmp(&(!ahead(*b), b.distance(hand))).unwrap());
    let (r, found) = (0..(FAR / RING) as usize).find_map(|i| { let r = i as f32 * RING; Some((r, ring(r)?)) })?;
    // (Closer still, if that much fits.)
    [0.75, 0.5, 0.25].into_iter().filter_map(|less| ring(r - less * RING)).last().or(Some(found)).filter(|p| ahead(*p))
}

impl Core {
    /// One hop this way (y down). With no tower that has room there, the hand stays.
    pub(super) fn hop_beside(&mut self, field: &dyn Field, game: &MatchView, way: Vec2, out: &mut impl Out) {
        let mut towers = field.towers();
        // (From the hand, as that's what is looked at; not to the one it's beside already.)
        if let Some(b) = self.match_play.beside.filter(|b| b.at.distance(self.here) < STILL * game.unit) { towers.retain(|t| t.id != b.tower); }
        for _ in 0..PASSED {
            let Some(id) = towards(&towers, self.here, way).map(|t| t.id) else { return };
            let here = self.here;
            if let Some(at) = spot(field, id, here, |p| (p - here).dot(way.normalize_or_zero()) > ON * game.unit) {
                self.match_play.beside = Some(Beside { tower: id, at });
                self.go(at, out);
                return;
            }
            towers.retain(|t| t.id != id);
        }
    }
}
