//! Tapping map props (the player's side; the simulation only gets the name, Map.InteractableClicked):
//! OnClickHandler.OnSceneHit and InteractableClickSequence.InteractableClicked / Update, per client.
//!
//! OnSceneHit (VERIFIED-DECOMP @0x180524a30): nothing while locked, or within activationLockTime
//! (real seconds) of its last activation; the first click of a run notes the time; at
//! clicksBeforeActivate clicks: the lock time noted, clicks 0, activations + 1, OnActivate (the
//! wired InteractableClick tells the simulation), locked once activationsTillDestroy is reached.
//! clickInterval (OnClickHandler.Process): a run older than that starts over (INFERRED from the
//! field; every exported handler has -1).
//! InteractableClicked (VERIFIED-DECOMP @0x181827310): a completed sequence ignores taps; the
//! expected step's activation moves it on (timer = timeToBreakSequence) and the last one tells the
//! simulation (with syncToSimulation), completes it and starts over at 0; any other handler's
//! activation sets it back to 0. Update (@0x181827a90): a run's timer running out sets it to 0.
//!
//! STAND-IN: the props' colliders aren't exported, so a tap within TAP_RADIUS of a handler
//! object's ground point hits it (the nearest one).

use crate::game::map_logic::{ClickDef, ClickHandlerDef};

const TAP_RADIUS: f32 = 14.0;

#[derive(Default, Clone)]
struct Handler {
    clicks: i32,
    activations: i32,
    first_at: f64,
    lock_at: f64,
    locked: bool,
}

#[derive(Default)]
pub struct MapClicks {
    /// The game's frame at the last tap: fewer now is another game (all starts over).
    last_steps: u64,
    handlers: Vec<(i64, Handler)>,
    /// Per ClickDef: (currSeq, the time its timer runs out, sequenceCompleted).
    seqs: Vec<(usize, f64, bool)>,
    /// PlayAnimationOnClick activations' Animator.SetTrigger calls, (animator path, trigger), for
    /// the renderer to take (map_motion.rs). OnActivate (@0x180525090) runs them after the wired
    /// callback, each client on its own taps.
    pub anims: Vec<(String, String)>,
}

impl MapClicks {
    /// A tap at `p` (clone frame) at real time `now` (seconds): the indices in `defs` whose names
    /// go to the simulation.
    pub fn tap(&mut self, defs: &[ClickDef], p: [f32; 2], now: f64, steps: u64) -> Vec<usize> {
        if steps < self.last_steps || self.seqs.len() != defs.len() {
            *self = MapClicks::default();
            self.seqs = vec![(0, 0.0, false); defs.len()];
        }
        self.last_steps = steps;
        let all: Vec<&ClickHandlerDef> = defs.iter().flat_map(|d| d.handler.iter().chain(d.steps.iter())).collect();
        let d2 = |h: &ClickHandlerDef| (h.at[0] - p[0]).powi(2) + (h.at[1] - p[1]).powi(2);
        let Some(best) = all.iter().map(|h| d2(h)).filter(|&d| d <= TAP_RADIUS * TAP_RADIUS).min_by(|a, b| a.total_cmp(b)) else {
            return Vec::new();
        };
        // Every handler on the nearest object gets the hit (several can share one), and objects at
        // the same spot alike (Ravine's sword and its flying copy).
        let mut activated: Vec<i64> = Vec::new();
        let mut seen: Vec<i64> = Vec::new();
        for h in all.iter().filter(|h| d2(h) <= best + 1.0) {
            if seen.contains(&h.id) {
                continue;
            }
            seen.push(h.id);
            let st = match self.handlers.iter().position(|x| x.0 == h.id) {
                Some(i) => &mut self.handlers[i].1,
                None => {
                    self.handlers.push((h.id, Handler::default()));
                    &mut self.handlers.last_mut().unwrap().1
                }
            };
            if st.locked || (st.activations > 0 && now - st.lock_at < h.lock as f64) {
                continue;
            }
            if h.interval > 0.0 && st.clicks > 0 && now - st.first_at > h.interval as f64 {
                st.clicks = 0;
            }
            if st.clicks == 0 {
                st.first_at = now;
            }
            st.clicks += 1;
            if st.clicks >= h.clicks.max(1) {
                st.lock_at = now;
                st.clicks = 0;
                st.activations += 1;
                if h.till > 0 && st.activations >= h.till {
                    st.locked = true;
                }
                activated.push(h.id);
                if let Some(a) = &h.anim {
                    self.anims.extend(a.paths.iter().map(|p| (p.clone(), a.trigger.clone())));
                }
            }
        }
        let mut out = Vec::new();
        for id in activated {
            for (i, d) in defs.iter().enumerate() {
                if d.handler.as_ref().is_some_and(|h| h.id == id) {
                    out.push(i);
                }
                if d.steps.is_empty() {
                    continue;
                }
                let s = &mut self.seqs[i];
                if s.0 != 0 && now > s.1 {
                    s.0 = 0;
                }
                if s.2 {
                    continue;
                }
                if d.steps.get(s.0).is_some_and(|h| h.id == id) {
                    s.0 += 1;
                    s.1 = now + d.break_after as f64;
                    if s.0 == d.steps.len() {
                        *s = (0, 0.0, true);
                        out.push(i);
                    }
                } else if d.steps.iter().any(|h| h.id == id) {
                    s.0 = 0;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(id: i64, go: i64, x: f32, clicks: i32, lock: f32) -> ClickHandlerDef {
        ClickHandlerDef { id, go, at: [x, 0.0], clicks, till: -1, lock, interval: -1.0, anim: None }
    }

    #[test]
    fn many_clicks_lock_and_sequences() {
        let defs = vec![
            ClickDef { name: "Sword".into(), handler: Some(h(1, 10, 0.0, 3, 2.0)), ..Default::default() },
            ClickDef { name: "Seq".into(), steps: vec![h(2, 20, 100.0, 1, -1.0), h(3, 30, 200.0, 1, -1.0)], break_after: 5.0, ..Default::default() },
        ];
        let mut m = MapClicks::default();
        assert!(m.tap(&defs, [1.0, 0.0], 0.0, 0).is_empty());
        assert!(m.tap(&defs, [1.0, 0.0], 0.1, 0).is_empty());
        assert_eq!(m.tap(&defs, [1.0, 0.0], 0.2, 0), vec![0], "third click");
        assert!(m.tap(&defs, [1.0, 0.0], 1.0, 0).is_empty(), "locked 2 s");
        assert!(m.tap(&defs, [200.0, 0.0], 3.0, 0).is_empty(), "out of order: back to 0");
        assert!(m.tap(&defs, [100.0, 0.0], 3.1, 0).is_empty());
        assert_eq!(m.tap(&defs, [200.0, 0.0], 3.2, 0), vec![1]);
        assert!(m.tap(&defs, [100.0, 0.0], 4.0, 0).is_empty());
        assert!(m.tap(&defs, [200.0, 0.0], 4.1, 0).is_empty(), "completed once");
    }
}
