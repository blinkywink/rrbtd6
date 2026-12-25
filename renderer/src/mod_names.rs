//! The game's own names, descriptions and pictures in a mod's widgets. A mod can't ship them, and a
//! script can't ask for them, so a widget says which one it wants and the HUD fills it in as it
//! builds the tree (presentation only: the script's tree stays as it was sent, co-op included).
//!
//! In a text (`m_text`), with other text around it or not:
//! - `{name:DartMonkey}`, `{about:DartMonkey}`: a tower's name and description;
//! - `{name:DartMonkey:0:3}`, `{about:DartMonkey:0:3}`: its upgrade on path 0-2, tier 1-5;
//! - `{name:DartMonkey:paragon}`: its Paragon.
//!
//! As an Image's whole `sprite`: `{icon:DartMonkey}` (the shop's), `{icon:DartMonkey:0:3}`,
//! `{icon:DartMonkey:paragon}` (its portrait) and `{icon:DartMonkey:3-2-0}` (the portrait at those
//! tiers). What isn't there is left out: a text without it, no picture.
use crate::game::Game;
use serde_json::Value;

/// No pictures (tests).
#[cfg(test)]
pub const NONE: Art = Art { upgrade: &|_, _, _, _| None, paragon: &|_| None, has: &|_| false };
/// Where the HUD keeps its pictures.
pub struct Art<'a> {
    /// `ui::find_icon` for (upgrade name, tower, path, tier from 0).
    pub upgrade: &'a dyn Fn(&str, &str, usize, usize) -> Option<String>,
    pub paragon: &'a dyn Fn(&str) -> Option<String>,
    pub has: &'a dyn Fn(&str) -> bool,
}

#[derive(Debug, PartialEq)]
enum Of { Tower, Upgrade(usize, usize), Paragon, Tiers(String) }
/// `DartMonkey`, `DartMonkey:0:3`, `DartMonkey:paragon` or `DartMonkey:3-2-0`.
fn parse(s: &str) -> Option<(&str, Of)> {
    let mut p = s.split(':');
    let tower = p.next()?;
    let of = match (p.next(), p.next()) {
        (None, _) => Of::Tower,
        (Some("paragon"), None) => Of::Paragon,
        (Some(t), None) => {
            let t: Vec<u8> = t.split('-').map(|x| x.parse().ok().filter(|n| *n <= 5)).collect::<Option<_>>()?;
            if t.len() != 3 { return None; }
            Of::Tiers(format!("{}{}{}", t[0], t[1], t[2]))
        }
        (Some(a), Some(b)) => Of::Upgrade(a.parse().ok().filter(|n| *n <= 2)?, b.parse().ok().filter(|n| (1..=5).contains(n))?),
    };
    p.next().is_none().then_some((tower, of))
}
fn tiers<'a>(g: &'a Game, tower: &str) -> Option<&'a crate::data::TowerTiers> {
    g.tower_tiers.get(g.tower_defs.iter().position(|(id, _)| id == tower)?)?.as_ref()
}
/// The name the game's texts go by.
fn key(g: &Game, tower: &str, of: &Of) -> Option<String> {
    match of {
        Of::Tower | Of::Tiers(_) => Some(tower.to_owned()),
        Of::Upgrade(path, tier) => tiers(g, tower)?.upgrades.iter().find(|u| u.path == *path && u.tier + 1 == *tier).map(|u| u.name.clone()),
        Of::Paragon => tiers(g, tower)?.paragon.as_ref().map(|p| p.name.clone()),
    }
}
fn words(g: &Game, what: &str, of: &str) -> Option<String> {
    let (tower, of) = parse(of)?;
    let key = key(g, tower, &of)?;
    match what {
        "name" => Some(crate::uitree::loc_text(&key).unwrap_or(key)),
        "about" => crate::uitree::loc_text(&format!("{key} Description")),
        _ => None,
    }
}
/// `s` with its `{name:...}` and `{about:...}` filled in; None if it has none.
fn text(g: &Game, s: &str) -> Option<String> {
    if !s.contains("{name:") && !s.contains("{about:") { return None; }
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match rest.find('}').and_then(|end| rest[1..end].split_once(':').filter(|w| matches!(w.0, "name" | "about")).map(|w| (end, w))) {
            Some((end, (what, of))) => { out.push_str(&words(g, what, of).unwrap_or_default()); rest = &rest[end + 1..]; }
            None => { out.push('{'); rest = &rest[1..]; }
        }
    }
    Some(out + rest)
}
/// The picture `{icon:...}` names (None: `s` isn't one; Some(None): there's no such picture).
fn icon(g: &Game, s: &str, art: &Art) -> Option<Option<String>> {
    let of = s.strip_prefix("{icon:")?.strip_suffix('}')?;
    let find = || {
        let (tower, of) = parse(of)?;
        let has = |n: &String| !n.is_empty() && (art.has)(n);
        match &of {
            Of::Tower => g.shop.iter().find(|i| i.id == tower).and_then(|i| i.icon.clone()).into_iter().chain([format!("{tower}Icon")]).find(has),
            Of::Paragon => tiers(g, tower)?.paragon.as_ref().map(|p| p.portrait.clone()).filter(has).or_else(|| (art.paragon)(tower)),
            Of::Tiers(t) => {
                let own = tiers(g, tower)?.tiers.get(t).map(|x| x.portrait.clone());
                own.into_iter().chain([format!("{t}-{tower}")]).find(has)
            }
            Of::Upgrade(path, tier) => {
                let up = tiers(g, tower)?.upgrades.iter().find(|u| u.path == *path && u.tier + 1 == *tier)?;
                up.icon.clone().filter(has).or_else(|| (art.upgrade)(&up.name, tower, *path, tier - 1))
            }
        }
    };
    Some(find())
}

/// The tree with everything filled in; None if there was nothing to.
pub fn filled(g: &Game, tree: &Value, art: &Art) -> Option<Value> {
    fn any(v: &Value) -> bool {
        match v {
            Value::String(s) => ["{name:", "{about:", "{icon:"].iter().any(|t| s.contains(t)),
            Value::Array(a) => a.iter().any(any),
            Value::Object(m) => m.values().any(any),
            _ => false,
        }
    }
    fn fill(g: &Game, v: &mut Value, art: &Art) {
        match v {
            Value::Array(a) => a.iter_mut().for_each(|v| fill(g, v, art)),
            Value::Object(m) => {
                if let Some(t) = m.get("m_text").and_then(Value::as_str).and_then(|s| text(g, s)) { m.insert("m_text".into(), t.into()); }
                if let Some(i) = m.get("sprite").and_then(Value::as_str).and_then(|s| icon(g, s, art)) {
                    if i.is_none() { m.insert("enabled".into(), false.into()); }
                    m.insert("sprite".into(), i.into());
                }
                m.values_mut().filter(|v| v.is_array() || v.is_object()).for_each(|v| fill(g, v, art));
            }
            _ => {}
        }
    }
    any(tree).then(|| { let mut t = tree.clone(); fill(g, &mut t, art); t })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A tower with two upgrades and a Paragon, all names made up.
    fn game() -> Game {
        let up = |name: &str, path: usize, tier: usize| serde_json::json!({"name": name, "cost": 100.0, "path": path, "tier": tier});
        let d = serde_json::json!({"start": {"cash": 650.0, "lives": 150.0}, "bloons": {"Red": {"speed": 25.0, "maxHealth": 1, "radius": 6.0, "leakDamage": 1.0, "children": []}},
            "towers": {"Tester": {"cost": 200.0, "range": 32.0, "radius": 6.0, "icon": ""}},
            "tower_tiers": {"Tester": {"tiers": {}, "upgrades": [up("Long Arms", 0, 0), up("Longer Arms", 0, 1)]}},
            "shop": [{"id": "Tester", "cost": 200.0, "set": 1, "hero": false, "icon": "TesterShop"}],
            "rounds": [[{"bloon": "Red", "count": 1, "start": 0.0, "duration": 0.0}]],
            "map": {"areas": [], "path": [[-150.0, 0.0], [150.0, 0.0]]}});
        Game::new(serde_json::from_value(d).unwrap())
    }
    #[test]
    fn names_and_pictures_fill_in() {
        let g = game();
        let art = Art { upgrade: &|n, t, p, k| Some(format!("{t}/{n}/{p}{k}")), paragon: &|_| None, has: &|n| n == "TesterShop" };
        let tree = serde_json::json!({"name": "{name:Tester}", "comps": [{"type": "TextMeshProUGUI", "m_text": "Get {name:Tester:0:2}! {5} left"},
            {"type": "Image", "sprite": "{icon:Tester:0:1}"}, {"type": "Image", "sprite": "{icon:Tester}"}, {"type": "Image", "sprite": "{icon:Nobody}"}],
            "children": [{"comps": [{"type": "TextMeshProUGUI", "m_text": "{name:Tester:2:5}|{name:Tester:9:9}|{name:Tester}|{nope"}]}]});
        let t = filled(&g, &tree, &art).unwrap();
        assert_eq!(t["comps"][0]["m_text"], "Get Longer Arms! {5} left");
        assert_eq!(t["comps"][1]["sprite"], "Tester/Long Arms/00");
        assert_eq!(t["comps"][2]["sprite"], "TesterShop");
        assert!(t["comps"][3]["sprite"].is_null() && t["comps"][3]["enabled"] == false, "no such picture: nothing drawn, not a white box");
        assert_eq!(t["children"][0]["comps"][0]["m_text"], "||Tester|{nope");
        assert_eq!(t["name"], "{name:Tester}", "only texts and pictures");
        assert!(filled(&g, &serde_json::json!({"comps": [{"m_text": "{plain}"}]}), &art).is_none());
    }
    #[test]
    fn what_they_ask_for() {
        assert_eq!(parse("A:0:5"), Some(("A", Of::Upgrade(0, 5))));
        assert_eq!(parse("A:3-2-0"), Some(("A", Of::Tiers("320".into()))));
        assert_eq!(parse("A:paragon"), Some(("A", Of::Paragon)));
        for bad in ["A:0:6", "A:3:1", "A:0:0", "A:1-2", "A:9-0-0", "A:0:1:2"] { assert_eq!(parse(bad), None, "{bad}"); }
    }
}
