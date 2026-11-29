//! CalloutManager, single player: the featured callout on the end screens' player stats
//! ("Fumigator - 376 Regrow Bloons Popped").
//!
//! CalloutManager's constructor builds its single-player CalloutTypes (weight, minimum value,
//! the difficulties they're awarded in), seeds a System.Random with GameModel.randomSeed
//! (UnityToSimulation.GetFreeplayRoundSeed) and lets each available type (IsAvailable: this
//! difficulty) assign itself (CalloutType.AssignCalloutToPlayer: its DataToGet value above 0 and
//! at least its minimum). The player's callouts are sorted by weight, highest first, and one is
//! picked at NextRandom: Random.Next(0, count). With a single player the pairs' low callouts and
//! TryAssignLowCallouts never apply (they compare players).

use crate::game::SessionStats;

/// CalloutTypes.Callout ids (CalloutUiData.calloutId).
pub const BUILD_MASTER: u32 = 0;
pub const POP_MASTER: u32 = 2;
pub const MONKEY_FINANCIER: u32 = 4;
pub const BOSS_SKILLZ: u32 = 6;
pub const WELL_ROUNDED: u32 = 9;
pub const HEAD_DETECTIVE: u32 = 11;
pub const METAL_MUNCHER: u32 = 12;
pub const FUMIGATOR: u32 = 13;
pub const FIRED_UP: u32 = 14;
pub const BFB_BRAWLER: u32 = 15;
pub const ZOMG_ZAPPER: u32 = 16;
pub const DDT_DESTROYER: u32 = 17;
pub const ACTIVATOR: u32 = 19;
pub const POWERED_UP: u32 = 20;
pub const INSTA_WINNER: u32 = 21;
pub const ENDLESS_POWER: u32 = 8;
pub const BOSS_CRUSHER: u32 = 10;
pub const MOST_GENEROUS: u32 = 18;
/// GetCalloutForPlayer's fallback: a player with no callout of their own.
pub const PARTICIPANT_AWARD: u32 = 22;

/// The single-player list as CalloutManager..ctor (@0x1809b2e70) builds it: (callout, weight,
/// minimum value, Easy too (else Medium and Hard only)).
const SINGLE_PLAYER: [(u32, f32, f64, bool); 15] = [
    (BUILD_MASTER, 0.85, 5.0, true),
    (POP_MASTER, 0.75, 10000.0, true),
    (MONKEY_FINANCIER, 0.65, 5000.0, false),
    (BOSS_SKILLZ, 0.55, 5.0, false),
    (WELL_ROUNDED, 0.44, 5.0, true),
    (POWERED_UP, 0.51, 5.0, true),
    (INSTA_WINNER, 0.52, 5.0, true),
    (DDT_DESTROYER, 0.38, 5.0, true),
    (ZOMG_ZAPPER, 0.37, 5.0, true),
    (BFB_BRAWLER, 0.36, 5.0, true),
    (METAL_MUNCHER, 0.35, 100.0, true),
    (FIRED_UP, 0.34, 100.0, true),
    (FUMIGATOR, 0.33, 100.0, true),
    (HEAD_DETECTIVE, 0.32, 100.0, true),
    (ACTIVATOR, 0.3, 5.0, true),
];

/// Each type's DataToGet over the session (AnalyticsGameSessionInfo fields).
fn value(callout: u32, st: &SessionStats) -> f64 {
    match callout {
        BUILD_MASTER => st.towers_placed as f64,
        POP_MASTER => st.pops as f64,
        MONKEY_FINANCIER => st.eco,
        BOSS_SKILLZ => st.moabs() as f64,
        WELL_ROUNDED => st.well_rounded() as f64,
        HEAD_DETECTIVE => st.camo_pops as f64,
        METAL_MUNCHER => st.lead as f64,
        FUMIGATOR => st.regrow_pops as f64,
        FIRED_UP => st.ceramic as f64,
        BFB_BRAWLER => st.bfb as f64,
        ZOMG_ZAPPER => st.zomg as f64,
        DDT_DESTROYER => st.ddt as f64,
        ACTIVATOR => st.abilities as f64,
        // Powers and Insta Monkeys don't exist in the clone.
        _ => 0.0,
    }
}

/// The player's callout and its value, if any qualified.
pub fn pick(st: &SessionStats, difficulty: &str, seed: i32) -> Option<(u32, f64)> {
    let mut list: Vec<(u32, f32, f64)> = SINGLE_PLAYER
        .iter()
        .filter(|&&(_, _, _, easy)| easy || difficulty != "Easy")
        .filter_map(|&(c, w, min, _)| {
            let v = value(c, st);
            (v > 0.0 && v >= min).then_some((c, w, v))
        })
        .collect();
    if list.is_empty() {
        return None;
    }
    // <>c.<.ctor>b__6_0: by weight, highest first (the weights all differ).
    list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let k = DotNetRandom::new(seed).next_range(0, list.len() as i32) as usize;
    list.get(k).map(|&(c, _, v)| (c, v))
}

/// A co-op player's AnalyticsGameSessionInfo, as the co-op callouts read it.
#[derive(Clone, Copy, Debug, Default)]
pub struct CoopSession {
    pub stats: SessionStats,
    pub powers: u32,
    pub instas: u32,
    /// coopCashSent - coopCashRecieved.
    pub generous: f64,
    /// The highest Paragon degree bought (0: none).
    pub paragon_degree: u32,
    /// damageDoneToBoss.
    pub boss_damage: f64,
}

/// The co-op list, as CalloutManager..ctor (@0x1809b2e70) builds listCalloutTypes, in order:
/// (callout, weight, minThresholdValue (-1: unset), exclusionRange (-1: none), Medium and Hard
/// only). The four pairs' low callouts are never assigned (TryAssignLowCallouts, as shipped,
/// only acts once a low callout is already set), so only their high halves matter here.
/// research/coop_callouts_spec.md.
const COOP: [(u32, f32, f64, f64, bool); 18] = [
    (BUILD_MASTER, 0.85, 10.0, 5.0, false),
    (POP_MASTER, 0.75, 0.0, 5000.0, false),
    (MONKEY_FINANCIER, 0.65, 10000.0, 5000.0, true),
    (BOSS_SKILLZ, 0.55, 10.0, 9.0, true),
    (BOSS_CRUSHER, 0.8, 50000.0, -1.0, false),
    (WELL_ROUNDED, 0.44, 5.0, -1.0, false),
    (ENDLESS_POWER, 0.40, 1.0, -1.0, false),
    (POWERED_UP, 0.51, 10.0, -1.0, false),
    (INSTA_WINNER, 0.52, 10.0, -1.0, false),
    (MOST_GENEROUS, 0.5, 5000.0, -1.0, false),
    (DDT_DESTROYER, 0.38, 10.0, -1.0, false),
    (ZOMG_ZAPPER, 0.37, 10.0, -1.0, false),
    (BFB_BRAWLER, 0.36, 20.0, -1.0, false),
    (METAL_MUNCHER, 0.35, 500.0, -1.0, false),
    (FIRED_UP, 0.34, 500.0, -1.0, false),
    (FUMIGATOR, 0.33, 1000.0, -1.0, false),
    (HEAD_DETECTIVE, 0.32, 1000.0, -1.0, false),
    (ACTIVATOR, 0.30, 20.0, 10.0, false),
];

fn coop_value(callout: u32, s: &CoopSession) -> f64 {
    match callout {
        POWERED_UP => s.powers as f64,
        INSTA_WINNER => s.instas as f64,
        MOST_GENEROUS => s.generous,
        ENDLESS_POWER => s.paragon_degree as f64,
        BOSS_CRUSHER => s.boss_damage,
        c => value(c, &s.stats),
    }
}

/// Each co-op player's callout and its value (players in coopGame.AllPlayers order, by player
/// number); one without a callout of their own gets ParticipantAward with 0.
pub fn coop_pick(players: &[(u8, CoopSession)], difficulty: &str, seed: i32) -> Vec<(u8, u32, f64)> {
    // CalloutType.AssignCalloutToPlayer for each available type, in list order: the player whose
    // value is above 0, above everyone else's (IsScoreUnique), at least the minimum, and (with an
    // exclusion range) that far ahead of the second gets it (CalloutManager.AddPlayerCalloutData:
    // players in the order of their first callout).
    let mut won: Vec<(u8, Vec<(u32, f32, f64)>)> = Vec::new();
    for &(callout, weight, min, exclusion, medium_hard) in &COOP {
        if medium_hard && difficulty == "Easy" {
            continue;
        }
        let mut sorted: Vec<(u8, f64)> = players.iter().map(|(id, s)| (*id, coop_value(callout, s))).collect();
        sorted.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let Some(&(top, v)) = sorted.first() else { continue };
        if v <= 0.0 || sorted.iter().any(|&(id, other)| id != top && other == v) {
            continue;
        }
        if min != -1.0 && v < min {
            continue;
        }
        if exclusion > 0.0 && sorted.len() != 1 && !(sorted.len() > 1 && sorted[0].1 - sorted[1].1 >= exclusion) {
            continue;
        }
        match won.iter_mut().find(|(id, _)| *id == top) {
            Some((_, list)) => list.push((callout, weight, v)),
            None => won.push((top, vec![(callout, weight, v)])),
        }
    }
    // Each winner's callouts by weight, highest first, and one at Random.Next(0, count), the
    // winners in that order.
    let mut random = DotNetRandom::new(seed);
    let mut assigned: Vec<(u8, u32, f64)> = Vec::new();
    for (id, mut list) in won {
        list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let k = random.next_range(0, list.len() as i32) as usize;
        if let Some(&(c, _, v)) = list.get(k) {
            assigned.push((id, c, v));
        }
    }
    players.iter().map(|(id, _)| assigned.iter().find(|a| a.0 == *id).copied().unwrap_or((*id, PARTICIPANT_AWARD, 0.0))).collect()
}

/// System.Random with a seed, as the game's mscorlib has it (Knuth's subtractive generator).
#[derive(Clone, Debug)]
pub struct DotNetRandom {
    seeds: [i32; 56],
    inext: usize,
    inextp: usize,
}

impl DotNetRandom {
    pub fn new(seed: i32) -> Self {
        const MSEED: i32 = 161803398;
        let mut a = [0i32; 56];
        let sub = if seed == i32::MIN { i32::MAX } else { seed.abs() };
        let mut mj = MSEED - sub;
        a[55] = mj;
        let mut mk = 1i32;
        for i in 1..55 {
            let ii = (21 * i) % 55;
            a[ii] = mk;
            mk = mj.wrapping_sub(mk);
            if mk < 0 {
                mk = mk.wrapping_add(i32::MAX);
            }
            mj = a[ii];
        }
        for _ in 1..5 {
            for i in 1..56 {
                a[i] = a[i].wrapping_sub(a[1 + (i + 30) % 55]);
                if a[i] < 0 {
                    a[i] = a[i].wrapping_add(i32::MAX);
                }
            }
        }
        Self { seeds: a, inext: 0, inextp: 21 }
    }

    /// Random.Next(): InternalSample.
    pub fn next(&mut self) -> i32 {
        self.internal_sample()
    }

    fn internal_sample(&mut self) -> i32 {
        let inext = if self.inext + 1 >= 56 { 1 } else { self.inext + 1 };
        let inextp = if self.inextp + 1 >= 56 { 1 } else { self.inextp + 1 };
        let mut r = self.seeds[inext].wrapping_sub(self.seeds[inextp]);
        if r == i32::MAX {
            r -= 1;
        }
        if r < 0 {
            r = r.wrapping_add(i32::MAX);
        }
        self.seeds[inext] = r;
        self.inext = inext;
        self.inextp = inextp;
        r
    }

    /// Random.Next(min, max) for ranges that fit an int (all CalloutManager asks for).
    pub fn next_range(&mut self, min: i32, max: i32) -> i32 {
        let range = max as i64 - min as i64;
        (self.internal_sample() as f64 * (1.0 / i32::MAX as f64) * range as f64) as i32 + min
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `new System.Random(seed).Next(0, n)` as .NET Framework gives it (PowerShell 5.1).
    #[test]
    fn dotnet_random_matches_reference_sequence() {
        let mut r = DotNetRandom::new(42);
        let v: Vec<i32> = (0..5).map(|_| r.next_range(0, 100)).collect();
        assert_eq!(v, [66, 14, 12, 52, 16]);
        let mut r = DotNetRandom::new(530436181);
        let v: Vec<i32> = (0..3).map(|_| r.next_range(0, 15)).collect();
        assert_eq!(v, [3, 11, 0]);
        let mut r = DotNetRandom::new(0);
        let v: Vec<i32> = (0..3).map(|_| r.next_range(0, 100)).collect();
        assert_eq!(v, [72, 81, 76]);
    }

    #[test]
    fn coop_callouts_go_to_the_unique_leaders_and_the_rest_get_participant() {
        let s = |placed: u32, pops: u64| CoopSession { stats: SessionStats { towers_placed: placed, pops, ..Default::default() }, ..Default::default() };
        // Build Master needs 10+ and a lead of 5; Pop Master any unique lead of 5000.
        let picks = coop_pick(&[(1, s(20, 1000)), (2, s(12, 9000))], "Medium", 7);
        assert_eq!(picks, vec![(1, BUILD_MASTER, 20.0), (2, POP_MASTER, 9000.0)]);
        // A tie at the top: nobody gets it.
        let picks = coop_pick(&[(1, s(20, 0)), (2, s(20, 0))], "Medium", 7);
        assert_eq!(picks, vec![(1, PARTICIPANT_AWARD, 0.0), (2, PARTICIPANT_AWARD, 0.0)]);
        // Within the exclusion range: no Build Master.
        let picks = coop_pick(&[(1, s(14, 0)), (2, s(10, 0))], "Medium", 7);
        assert_eq!(picks[0].1, PARTICIPANT_AWARD);
    }

    #[test]
    fn single_qualifying_callout_is_picked() {
        let st = SessionStats { regrow_pops: 376, ..Default::default() };
        assert_eq!(pick(&st, "Medium", 530436181), Some((FUMIGATOR, 376.0)));
        assert_eq!(pick(&SessionStats::default(), "Medium", 1), None);
    }
}
