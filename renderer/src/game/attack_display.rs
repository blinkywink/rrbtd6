//! Display-only animation state for independently animated mod attack models.
//! Weapon.SetAnimation @0x180c51220 ignores nonpositive states and keeps the
//! highest pending state on each display until the next simulation frame.
#[derive(Default, Clone)]
pub struct DisplayAnimations {
    tiers: [u8; 3],
    slots: Vec<(u64, i32)>,
}

impl DisplayAnimations {
    pub fn set(&mut self, tiers: [u8; 3], index: usize, frame: u64, state: i32) {
        if state < 1 {
            return;
        }
        if self.tiers != tiers {
            self.slots.clear();
            self.tiers = tiers;
        }
        if self.slots.len() <= index {
            self.slots.resize(index + 1, (0, 0));
        }
        let slot = &mut self.slots[index];
        if slot.0 != frame || slot.1 <= state {
            *slot = (frame, state);
        }
    }

    pub fn playback(&self, tiers: [u8; 3], index: usize, now: u64) -> (i32, f32) {
        if tiers == self.tiers
            && let Some(&(frame, state)) = self.slots.get(index)
            && state > 0
        {
            return (state, now.saturating_sub(frame) as f32 / super::FPS);
        }
        (0, f32::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_clips_keep_their_own_priority_and_start_time() {
        let mut displays = DisplayAnimations::default();
        let tiers = [5; 3];
        displays.set(tiers, 2, 5, 3);
        displays.set(tiers, 2, 5, 1);
        displays.set(tiers, 1, 6, 2);
        displays.set(tiers, 2, 6, -1);
        assert_eq!(displays.playback(tiers, 2, 65), (3, 1.0));
        assert_eq!(displays.playback(tiers, 1, 6), (2, 0.0));
        assert_eq!(displays.playback(tiers, 0, 6), (0, f32::MAX));
        assert_eq!(displays.playback([5, 5, 4], 2, 6), (0, f32::MAX));
        displays.set(tiers, 2, 66, 1);
        assert_eq!(displays.playback(tiers, 2, 66), (1, 0.0));
    }
}
