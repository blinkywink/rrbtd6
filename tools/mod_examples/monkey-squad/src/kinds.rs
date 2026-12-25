//! The towers of the squad and the waves that come for them.

/// How a tower gets along.
#[derive(Clone, Copy, PartialEq)]
pub enum Gait {
    /// Hops, like a frog.
    Hop,
    /// The same, but barely: a building.
    Heavy,
    /// Glides: what matters of it is in the air.
    Glide,
    /// On a cart: boats on land.
    Cart,
}
pub struct Kind {
    pub id: &'static str,
    pub gait: Gait,
    /// It shoots where it's told to, so it's told where the bloons are.
    pub aim: bool,
}
const fn k(id: &'static str) -> Kind { Kind { id, gait: Gait::Hop, aim: false } }
const fn g(id: &'static str, gait: Gait) -> Kind { Kind { id, gait, aim: false } }
/// In the shop's order.
pub const KINDS: [Kind; 26] = [
    k("DartMonkey"), k("BoomerangMonkey"), k("BombShooter"), k("TackShooter"), k("IceMonkey"), k("GlueGunner"), k("Desperado"),
    k("SniperMonkey"), g("MonkeySub", Gait::Cart), g("MonkeyBuccaneer", Gait::Cart), g("MonkeyAce", Gait::Glide),
    Kind { aim: true, ..g("HeliPilot", Gait::Glide) }, Kind { aim: true, ..k("MortarMonkey") }, Kind { aim: true, ..k("DartlingGunner") }, k("Skywarden"),
    k("WizardMonkey"), k("SuperMonkey"), k("NinjaMonkey"), k("Alchemist"), k("Druid"), k("Mermonkey"),
    g("BananaFarm", Gait::Heavy), k("SpikeFactory"), g("MonkeyVillage", Gait::Heavy), k("EngineerMonkey"), k("BeastHandler"),
];

#[derive(Clone, Copy)]
pub struct Bloon { pub name: &'static str, pub camo: bool, pub regrow: bool, pub fortified: bool }
const fn b(name: &'static str) -> Bloon { Bloon { name, camo: false, regrow: false, fortified: false } }
const fn camo(name: &'static str) -> Bloon { Bloon { camo: true, ..b(name) } }
const fn regrow(name: &'static str) -> Bloon { Bloon { regrow: true, ..b(name) } }
const fn fort(name: &'static str) -> Bloon { Bloon { fortified: true, ..b(name) } }

/// One wave: what keeps coming (a bloon, how many a minute), what comes all at once from every side
/// a few seconds in (a bloon, how many), and what comes one by one, spread over it.
pub struct Wave { pub stream: &'static [(Bloon, u16)], pub ring: Option<(Bloon, u8)>, pub big: Option<(Bloon, u8)>, pub note: &'static str }
const fn w(stream: &'static [(Bloon, u16)], ring: Option<(Bloon, u8)>, big: Option<(Bloon, u8)>, note: &'static str) -> Wave { Wave { stream, ring, big, note } }

/// About 45 seconds each. The boss comes with the last, by the mode's own rounds (mod.py).
pub const WAVES: [Wave; 18] = [
    w(&[(b("Red"), 66)], None, None, "Here they come"),
    w(&[(b("Red"), 80), (b("Blue"), 16)], None, None, ""),
    w(&[(b("Blue"), 60), (b("Red"), 50)], Some((b("Red"), 26)), None, "They're all around you"),
    w(&[(b("Green"), 26), (b("Blue"), 70)], None, None, ""),
    w(&[(b("Green"), 60), (b("Blue"), 44)], Some((b("Blue"), 30)), None, ""),
    w(&[(b("Green"), 60), (b("Yellow"), 24), (camo("Green"), 6)], None, None, ""),
    w(&[(b("Yellow"), 52), (b("Green"), 44)], Some((b("Green"), 34)), None, ""),
    w(&[(b("Pink"), 30), (b("Yellow"), 46), (b("Black"), 12)], None, Some((b("Moab"), 1)), "A MOAB is on its way"),
    w(&[(b("Pink"), 50), (b("White"), 20), (b("Lead"), 8)], None, None, "Leads"),
    w(&[(b("Zebra"), 26), (regrow("Pink"), 44), (b("Lead"), 10)], Some((b("Pink"), 34)), Some((b("Moab"), 2)), "Two MOABs"),
    w(&[(b("Rainbow"), 16), (b("Zebra"), 32), (b("Purple"), 16)], None, None, "Rainbows"),
    w(&[(b("Rainbow"), 30), (camo("Pink"), 24), (b("Lead"), 12)], None, Some((b("Moab"), 3)), "Three MOABs"),
    w(&[(b("Ceramic"), 10), (b("Rainbow"), 34)], Some((b("Zebra"), 30)), None, "Ceramics"),
    w(&[(b("Ceramic"), 22), (b("Zebra"), 44)], None, Some((b("monkey-squad-bfb"), 1)), "A BFB is on its way"),
    w(&[(b("Ceramic"), 28), (regrow("Rainbow"), 30), (fort("Lead"), 12)], Some((b("Rainbow"), 24)), Some((b("Moab"), 3)), ""),
    w(&[(b("Ceramic"), 38), (camo("Rainbow"), 20)], None, Some((fort("Moab"), 4)), "Fortified MOABs"),
    w(&[(b("Ceramic"), 44), (fort("Ceramic"), 10)], Some((b("Ceramic"), 20)), Some((b("monkey-squad-bfb"), 3)), "Almost there"),
    w(&[(b("Ceramic"), 36), (b("Rainbow"), 30)], None, Some((b("Moab"), 5)), "The boss is here"),
];
/// No more than this many bloons about, by wave: a squad that's behind isn't buried for good.
pub fn most(wave: usize) -> f64 { (40 + 10 * wave) as f64 }
