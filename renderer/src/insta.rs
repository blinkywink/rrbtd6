//! Insta Monkeys: earned and collected as in BTD6's map games, never placed or used here
//! (DEVIATIONS.md). InGame.CheckAndGiftInsta (VERIFIED-DISASM @0x180a6fce0, from InGame.RoundEnd):
//! when a round ending round 100, 200, ... is completed (not sandbox, not lost, lives above 0), a
//! random Insta Monkey (RandomInstaMonkeyLoot) is added to the profile (LootSet.Apply, round100)
//! and the RewardsUI screen queued. Once per round per game (roundInstaRewardAwarded).

use std::sync::Mutex;

/// A gift: base tower id, tiers, whether new to the collection.
#[derive(Clone, Debug, PartialEq)]
pub struct Gift {
    pub tower: String,
    pub tiers: [u8; 3],
    pub new: bool,
}

/// Gifts waiting for their RewardsUI screen (level_up.rs shows them).
static PENDING: Mutex<Vec<Gift>> = Mutex::new(Vec::new());

pub fn take_pending() -> Vec<Gift> {
    std::mem::take(&mut *PENDING.lock().unwrap())
}

/// A small RNG for the gift (the game's is UnityEngine.Random, not the simulation's).
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }
    /// Random.value: [0, 1).
    pub fn value(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    /// Random.Range(lo, hi): lo..hi exclusive.
    pub fn range(&mut self, lo: usize, hi: usize) -> usize {
        if hi <= lo {
            return lo;
        }
        lo + ((self.value() * (hi - lo) as f32) as usize).min(hi - lo - 1)
    }
}

/// The gift's top tier (CheckAndGiftInsta @0x180a6ff7e / GetInsta100Tier @0x180a7c020): by the
/// map's difficulty for round 100 (Beginner 0-1, Intermediate 1-2, Advanced 2 30 % / 3 50 % /
/// 4 20 %, Expert 3 70 % / 4 30 %); round 200 and later 3 65 % / 4 35 %.
pub fn top_tier(map_difficulty: Option<usize>, round: usize, rng: &mut Rng) -> u8 {
    if round >= 200 {
        return if rng.value() < 0.65 { 3 } else { 4 };
    }
    match map_difficulty.unwrap_or(0) {
        0 => rng.range(0, 2) as u8,
        1 => 1 + rng.range(0, 2) as u8,
        2 => {
            if rng.value() >= 0.8 {
                4
            } else if rng.value() < 0.375 {
                2
            } else {
                3
            }
        }
        _ => {
            if rng.value() < 0.7 {
                3
            } else {
                4
            }
        }
    }
}

/// Helpers.GetRandomTowerTiers (VERIFIED-DISASM @0x180609160): [main, second, 0] shuffled; main 0:
/// second 0; main 1: second 0 or 1; else second weighted 0 (1), 1 (2), 2 (1 at main 2, else 2).
pub fn random_tiers(main: u8, rng: &mut Rng) -> [u8; 3] {
    let second = match main {
        0 => 0,
        1 => rng.range(0, 2) as u8,
        _ => {
            let w2 = if main == 2 { 1.0 } else { 2.0 };
            let r = rng.value() * (3.0 + w2);
            if r < 1.0 {
                0
            } else if r < 3.0 {
                1
            } else {
                2
            }
        }
    };
    let mut t = [main, second, 0];
    for i in 0..2 {
        let j = rng.range(i, 3);
        t.swap(i, j);
    }
    t
}

/// The rounds of this game already gifted (per game: the game's freeplay seed).
static AWARDED: Mutex<(i32, Vec<usize>)> = Mutex::new((0, Vec::new()));

/// The rounds of `rounds` (1-based, completed) that get a gift: every 100th ((completedRound + 1)
/// % 100 == 0 with the game's 0-based count), each once per game.
pub fn gift_rounds(game_key: i32, rounds: std::ops::RangeInclusive<usize>) -> Vec<usize> {
    let mut a = AWARDED.lock().unwrap();
    if a.0 != game_key {
        *a = (game_key, Vec::new());
    }
    let mut out = Vec::new();
    for round in rounds {
        if round == 0 || round % 100 != 0 || a.1.contains(&round) {
            continue;
        }
        a.1.push(round);
        out.push(round);
    }
    out
}

/// InGame.CheckAndGiftInsta for each round completed this step (1-based round numbers): the
/// gift is added to the local profile and queued for its screen. `towers`: the shop's base
/// towers (no heroes: the mode's locks already applied).
pub fn check_and_gift(root: &std::path::Path, game_key: i32, rounds: std::ops::RangeInclusive<usize>, map_difficulty: Option<usize>, towers: &[String]) {
    if towers.is_empty() {
        return;
    }
    for round in gift_rounds(game_key, rounds) {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64) ^ round as u64;
        let mut rng = Rng::new(seed);
        let tier = top_tier(map_difficulty, round, &mut rng);
        let tower = towers[rng.range(0, towers.len())].clone();
        let tiers = random_tiers(tier, &mut rng);
        let mut new = false;
        if crate::local_profile::update(root, |p| new = crate::local_profile::add_insta(p, &tower, tiers, 1)).is_ok() {
            PENDING.lock().unwrap().push(Gift { tower, tiers, new });
            crate::level_up::request_check();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hundredth_round_gifts_once() {
        let key = 424242;
        assert_eq!(gift_rounds(key, 99..=100), vec![100]);
        assert!(gift_rounds(key, 150..=150).is_empty(), "no gift at 150");
        assert!(gift_rounds(key, 100..=100).is_empty(), "once per game");
        assert_eq!(gift_rounds(key, 101..=200), vec![200]);
        assert_eq!(gift_rounds(key, 201..=300), vec![300]);
        // A new game (another key) gifts again.
        assert_eq!(gift_rounds(key + 1, 100..=100), vec![100]);
    }

    #[test]
    fn gift_tiers_follow_the_games_ranges() {
        let mut rng = Rng::new(12345);
        for _ in 0..2000 {
            let b = top_tier(Some(0), 100, &mut rng);
            assert!(b <= 1);
            let e = top_tier(Some(3), 100, &mut rng);
            assert!((3..=4).contains(&e));
            let late = top_tier(Some(0), 200, &mut rng);
            assert!((3..=4).contains(&late));
            for main in 0..=4u8 {
                let t = random_tiers(main, &mut rng);
                let mut s = t;
                s.sort();
                assert_eq!(s[2], main, "{t:?}");
                assert_eq!(s[0], 0, "one path always 0: {t:?}");
                assert!(s[1] <= main.min(2), "{t:?}");
                assert!(t.iter().all(|&x| x < 5), "never tier 5");
            }
        }
    }
}
