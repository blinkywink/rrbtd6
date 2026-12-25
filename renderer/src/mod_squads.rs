//! Load-time content edits for large battles: `squad` (a shop tower that is a group of the game's own
//! towers, game/squads.rs), `crowd` (every bloon of a round becomes many that pay the same together)
//! and `shop_only`. Authors: mods/README.md, "Squads, crowds and big worlds". Example:
//! tools/mod_examples/army-war.
//!
//! A squad's price is worked out here from the game data the player has: what each member costs with
//! its upgrades, added up and divided by `share`. A mod carries no price of the game's.
use super::rules::Num;
use crate::game::squads::{Entry, Squad};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The `squad` edit.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SquadSpec {
    pub id: String,
    /// The tower it borrows its shop entry and card art from.
    pub base: String,
    /// Shop category: 1 primary, 2 military, 4 magic, 8 support (left out: the base's).
    #[serde(default)]
    pub set: Option<u32>,
    /// The ground it takes when placed; its members stand within `radius` less 4.
    pub radius: f32,
    /// A squad costs what its members cost, divided by this (`share` and `price` may be settings).
    pub share: Num,
    /// Per cent of that.
    #[serde(default = "full")]
    pub price: Num,
    pub roster: Vec<Entry>,
    /// Three paths of upgrade names, up to five each (their shown names and descriptions are `text`).
    pub upgrades: [Vec<String>; 3],
    /// The crosspath rule (left out: the game's 2 / 1 / 2).
    #[serde(default)]
    pub crosspath: Option<[u8; 3]>,
}

fn full() -> Num { Num::Value(100.0) }
/// A number of an edit is inside `range`, or a setting (its own limits, and `apply`, keep it there).
fn within(n: &Num, range: std::ops::RangeInclusive<f64>) -> bool {
    match n { Num::Value(v) => range.contains(v), Num::Setting(_) => true }
}
/// The number once settings are filled in.
fn number(n: &Num, what: &str, range: std::ops::RangeInclusive<f64>) -> Result<f64, String> {
    n.value().and_then(|v| if range.contains(&v) { Ok(v) } else { Err(format!("{what} is {} to {} (found {v})", range.start(), range.end())) })
}

impl SquadSpec {
    pub fn validate(&self) -> Result<(), String> {
        use super::content::identifier;
        if !identifier(&self.id) || !identifier(&self.base) || self.set.is_some_and(|s| !matches!(s, 1 | 2 | 4 | 8)) {
            return Err("A squad needs an id, a base tower and category 1, 2, 4 or 8".into());
        }
        if !(6.0..=80.0).contains(&self.radius) || !within(&self.share, 1.0..=1000.0) || !within(&self.price, 1.0..=1000.0) {
            return Err("A squad's radius is 6 to 80, its share 1 to 1000 and its price 1 to 1000 per cent".into());
        }
        if self.roster.is_empty() || self.roster.len() > 16 {
            return Err("A squad has 1 to 16 roster entries".into());
        }
        for e in &self.roster {
            if !identifier(&e.tower) || e.count_by > 2 || e.tiers_by > 2 || e.count.iter().any(|&n| n > 200)
                || e.tiers.iter().any(|t| t.len() != 3 || !t.bytes().all(|b| (b'0'..=b'5').contains(&b))) || !(0.1..=10.0).contains(&e.reach)
            {
                return Err(format!("Roster entry {}: count and tiers are six values each (counts to 200, tiers like \"302\"), count_by and tiers_by a path 0 to 2, reach 0.1 to 10", e.tower));
            }
        }
        if (0..6).any(|a| (0..6).any(|b| (0..6).any(|c| self.roster.iter().map(|e| e.at([a, b, c]).0).sum::<usize>() > 200))) {
            return Err("A squad has at most 200 members".into());
        }
        if self.upgrades.iter().any(|p| p.len() > 5 || p.iter().any(|n| n.trim().is_empty() || n.len() > 96 || n.chars().any(char::is_control))) {
            return Err("A squad has up to five named upgrades a path".into());
        }
        if self.crosspath.is_some_and(|[paths, high, above]| !(1..=3).contains(&paths) || high > 3 || above > 5) {
            return Err("A squad's crosspath is [paths 1 to 3, high 0 to 3, above 0 to 5]".into());
        }
        Ok(())
    }

    pub fn apply(&self, game: &mut Value) -> Result<(), String> {
        if !game["towers"][&self.id].is_null() { return Err(format!("Tower {} already exists", self.id)); }
        let base = game["towers"].get(&self.base).ok_or_else(|| format!("Unknown base tower {}", self.base))?.clone();
        let base_states = game["tower_tiers"].get(&self.base).ok_or("Base tower has no tiers")?.clone();
        let mut shop = game["shop"].as_array().and_then(|l| l.iter().find(|s| s["id"] == self.base)).ok_or("Base tower is not in the shop")?.clone();
        let rule = self.crosspath.map_or(crate::data::Crosspath::GAME, |[paths, high, above]| crate::data::Crosspath { paths, high, above });
        let set = self.set.map(Value::from).or_else(|| base_states["tiers"]["000"].get("set").cloned()).unwrap_or(json!(1));
        let share = number(&self.share, "share", 1.0..=1000.0)? * 100.0 / number(&self.price, "price", 1.0..=1000.0)?;
        // Every state the rule and the named upgrades allow, with what its members cost.
        let mut states: std::collections::BTreeMap<[u8; 3], f64> = Default::default();
        for n in 0..216u8 {
            let t = [n / 36, n / 6 % 6, n % 6];
            if !rule.allows(t) || (0..3).any(|p| t[p] as usize > self.upgrades[p].len()) { continue; }
            let mut sum = 0.0;
            for e in &self.roster {
                let (count, tiers) = e.at(t);
                if count > 0 { sum += count as f64 * worth(game, &e.tower, tiers)?; }
            }
            states.insert(t, sum / share);
        }
        let mut tiers = serde_json::Map::new();
        let mut costs = serde_json::Map::new();
        let mut start = self.radius;
        for (t, price) in &states {
            let key = format!("{}{}{}", t[0], t[1], t[2]);
            let next = |p: usize| {
                let mut n = *t;
                n[p] += 1;
                states.get(&n).map(|c| (c - price).max(5.0))
            };
            costs.insert(key.clone(), json!([next(0), next(1), next(2)]));
            // The squad's card shows the portrait of its highest member (the first of equals).
            let best = self.roster.iter().map(|e| (e, e.at(*t))).filter(|(_, (n, _))| *n > 0)
                .min_by_key(|(_, (_, look))| std::cmp::Reverse(look.bytes().map(|b| b - b'0').max()));
            let portrait = best.and_then(|(e, (_, look))| game["tower_tiers"][&e.tower]["tiers"][look].get("portrait").cloned()).unwrap_or(json!(""));
            // Its circle reaches as far as most of its members do from the squad's edge.
            let most = self.roster.iter().map(|e| e.at(*t)).zip(&self.roster).max_by_key(|((n, _), _)| *n);
            let reach = most.and_then(|((_, look), e)| game["tower_tiers"][&e.tower]["tiers"][look]["range"].as_f64()).unwrap_or(0.0) as f32;
            let reach = self.radius + if reach < 400.0 { reach } else { 0.0 };
            if *t == [0; 3] { start = reach; }
            tiers.insert(key, json!({"range": reach, "set": set, "attacks": [], "portrait": portrait}));
        }
        let upgrades: Vec<Value> = self.upgrades.iter().enumerate().flat_map(|(p, names)| names.iter().enumerate().map(move |(k, name)| {
            // (Shown until a squad stands: its own price is the state's, `Squad::costs`.)
            json!({"name": name, "path": p, "tier": k, "cost": 0})
        })).collect();
        let price = (states[&[0; 3]] / 5.0).round() * 5.0;
        let mut tower = base.clone();
        for (k, v) in [("cost", json!(price)), ("range", json!(start)), ("radius", json!(self.radius)), ("global", json!(false)), ("foot", Value::Null), ("place_fx", Value::Null)] {
            tower[k] = v;
        }
        let model = tower["model"].as_str().unwrap_or(&self.base).to_owned();
        tower["model"] = json!(model);
        for (k, v) in [("id", json!(self.id)), ("cost", json!(price)), ("icon", tower["icon"].clone()), ("modded", json!(true)), ("hero", json!(false)), ("set", set)] {
            shop[k] = v;
        }
        let squad = Squad { roster: self.roster.clone(), radius: self.radius, costs: serde_json::from_value(Value::Object(costs)).map_err(|e| e.to_string())? };
        game["towers"][&self.id] = tower;
        game["tower_tiers"][&self.id] = json!({"tiers": tiers, "upgrades": upgrades, "crosspath": {"paths": rule.paths, "high": rule.high, "above": rule.above}, "squad": squad});
        game["shop"].as_array_mut().ok_or("Missing shop")?.push(shop);
        Ok(())
    }
}

/// What a tower at `tiers` costs in this game's data: its price and every upgrade on the way.
fn worth(game: &Value, tower: &str, tiers: &str) -> Result<f64, String> {
    let def = game["towers"].get(tower).ok_or_else(|| format!("Unknown squad member {tower}"))?;
    let tt = &game["tower_tiers"][tower];
    if tt["tiers"].get(tiers).is_none() { return Err(format!("{tower} has no tier state {tiers}")); }
    let mut sum = def["cost"].as_f64().ok_or_else(|| format!("{tower} has no price"))?;
    for (path, b) in tiers.bytes().enumerate() {
        for tier in 0..(b - b'0') as u64 {
            sum += tt["upgrades"].as_array().into_iter().flatten().find(|u| u["path"] == path as u64 && u["tier"] == tier)
                .and_then(|u| u["cost"].as_f64()).ok_or_else(|| format!("{tower} has no upgrade {}-{}", path + 1, tier + 1))?;
        }
    }
    Ok(sum)
}

/// The `shop_only` edit: the shop holds the hero and these towers, in this order. The hero's price and
/// what its levels cost can be shared out as a squad's are (`Squad`'s `share` and `price`).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ShopOnly {
    pub towers: Vec<String>,
    #[serde(default = "yes")]
    pub heroes: bool,
    #[serde(default = "one")]
    pub hero_share: Num,
    #[serde(default = "full")]
    pub hero_price: Num,
}
fn one() -> Num { Num::Value(1.0) }
fn yes() -> bool { true }

impl ShopOnly {
    pub fn validate(&self) -> Result<(), String> {
        if self.towers.is_empty() || self.towers.len() > 64 || !self.towers.iter().all(|t| super::content::identifier(t)) {
            return Err("shop_only names 1 to 64 towers".into());
        }
        if !within(&self.hero_share, 1.0..=1000.0) || !within(&self.hero_price, 1.0..=1000.0) {
            return Err("shop_only's hero_share and hero_price are 1 to 1000".into());
        }
        Ok(())
    }
    pub fn apply(&self, game: &mut Value) -> Result<(), String> {
        let shop = game["shop"].as_array().ok_or("Missing shop")?;
        let mut kept: Vec<Value> = if self.heroes { shop.iter().filter(|s| s["hero"] == true).cloned().collect() } else { Vec::new() };
        for id in &self.towers {
            kept.push(shop.iter().find(|s| s["id"] == *id).ok_or_else(|| format!("{id} is not in the shop"))?.clone());
        }
        let by = number(&self.hero_price, "hero_price", 1.0..=1000.0)? / 100.0 / number(&self.hero_share, "hero_share", 1.0..=1000.0)?;
        if by != 1.0 {
            for hero in kept.iter_mut().filter(|s| s["hero"] == true) {
                let id = hero["id"].as_str().ok_or("A hero has no id")?.to_owned();
                let cost = hero["cost"].as_f64().ok_or_else(|| format!("{id} has no price"))?;
                let cost = json!(((cost * by / 5.0).round() * 5.0).max(5.0));
                if let Some(t) = game["towers"].get_mut(&id) { t["cost"] = cost.clone(); }
                hero["cost"] = cost;
                if let Some(h) = game["tower_tiers"].get_mut(&id).and_then(|t| t.get_mut("hero")).filter(|h| h.is_object()) {
                    h["cost_per_xp"] = json!(h["cost_per_xp"].as_f64().unwrap_or(1.0) * by);
                }
            }
        }
        game["shop"] = Value::Array(kept);
        Ok(())
    }
}

/// The `crowd` edit: each bloon a round sends becomes `count`. They pay what the one paid between
/// them, and lives grow as much, so a leak of the whole crowd costs the same share.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Crowd {
    pub count: Num,
    /// Seconds between one bloon and the next at the least, over all lanes (MOAB-class: `moab_gap`): a
    /// group too short for its crowd is made longer.
    #[serde(default)]
    pub gap: f64,
    #[serde(default)]
    pub moab_gap: f64,
}

impl Crowd {
    pub fn validate(&self) -> Result<(), String> {
        if !within(&self.count, 1.0..=50.0) || ![self.gap, self.moab_gap].iter().all(|g| (0.0..=5.0).contains(g)) {
            return Err("A crowd is 1 to 50 bloons for one, with gaps of 0 to 5 seconds".into());
        }
        Ok(())
    }

    pub fn apply(&self, game: &mut Value) -> Result<(), String> {
        let k = number(&self.count, "count", 1.0..=50.0)?.round();
        let many = k as u64;
        let flag = |b: &Value, f: &str| b.get(f).is_some_and(|v| v == true);
        let kinds: std::collections::HashMap<String, (bool, bool)> = game["bloons"].as_object().ok_or("No bloons found")?.iter()
            .map(|(id, b)| (id.clone(), (flag(b, "isBoss"), flag(b, "isMoab")))).collect();
        let more = |g: &mut Value| -> Result<(), String> {
            let &(boss, moab) = kinds.get(g["bloon"].as_str().unwrap_or("")).unwrap_or(&(false, false));
            if boss { return Ok(()); }
            let count = g["count"].as_u64().ok_or("A round group has no count")? * many;
            let gap = if moab { self.moab_gap } else { self.gap };
            let long = g["duration"].as_f64().unwrap_or(0.0).max(gap * count.saturating_sub(1) as f64);
            g["count"] = json!(count.min(100_000));
            g["duration"] = json!(long);
            if let Some(o) = g.as_object_mut() { o.remove("start_frames"); o.remove("end_frames"); }
            Ok(())
        };
        for g in game["rounds"].as_array_mut().into_iter().flatten().filter_map(Value::as_array_mut).flatten() { more(g)?; }
        for g in game.get_mut("round_sets").and_then(Value::as_object_mut).into_iter().flat_map(|o| o.values_mut()).filter_map(Value::as_array_mut).flatten().filter_map(Value::as_array_mut).flatten() { more(g)?; }
        for g in game.get_mut("freeplay").and_then(Value::as_array_mut).into_iter().flatten() { more(g)?; }
        let times = |v: &mut Value, by: f64| if let Some(x) = v.as_f64() { *v = json!(x * by); };
        times(&mut game["start"]["lives"], k);
        for m in game.get_mut("modes").and_then(Value::as_object_mut).into_iter().flat_map(|o| o.values_mut()) {
            // (One life stays one life: a mode where any leak loses.)
            if m["lives"].as_f64().is_some_and(|l| l > 1.0) { times(&mut m["lives"], k); }
            // Every income is a `count`th, the round's bonus alone as it was.
            let was = m.get("cash_mult").and_then(Value::as_f64).unwrap_or(1.0);
            m["cash_mult"] = json!(was / k);
            for b in m.get_mut("bonus").and_then(Value::as_array_mut).into_iter().flatten() { times(b, k); }
        }
        Ok(())
    }
}
