//! Trophy Store items in game: what the enabled ones change (game/trophy_changes.json, from
//! tools/assets/export_trophy_changes.py). The game gathers them in CosmeticHelper; so far bloon
//! skins (BloonAssetChange).
use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

/// The enabled items' changes, in profile order (the game gathers the profile's enabled item ids;
/// later ones overwrite earlier ones where they change the same thing).
fn enabled_changes(root: &Path) -> (Vec<Value>, HashMap<String, String>) {
    let profile = crate::local_profile::get(root);
    let ids: Vec<String> = profile.trophy_items.iter().filter(|(_, flags)| flags.0).map(|(id, _)| id.clone()).collect();
    changes_of(root, &ids)
}

/// The changes of items `ids`, in that order (another co-op player's enabled items).
fn changes_of(root: &Path, ids: &[String]) -> (Vec<Value>, HashMap<String, String>) {
    let Some(data) = std::fs::read_to_string(root.join("game/trophy_changes.json")).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return (Vec::new(), HashMap::new()) };
    let names = data["names"].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned()))).collect())
        .unwrap_or_default();
    let changes = ids.iter().filter_map(|id| data["items"][id.as_str()].as_array().cloned()).flatten().collect();
    (changes, names)
}

/// The local player's enabled items that change towers (props, pets), for their co-op profile.
pub fn tower_item_ids(root: &Path) -> Vec<String> {
    static CACHE: std::sync::Mutex<Option<(std::sync::Arc<Vec<String>>, Vec<String>)>> = std::sync::Mutex::new(None);
    let enabled = crate::local_profile::enabled_trophy_items(root);
    let mut cache = CACHE.lock().unwrap();
    if let Some((_, ids)) = cache.as_ref().filter(|(e, _)| **e == *enabled) {
        return ids.clone();
    }
    let Some(data) = std::fs::read_to_string(root.join("game/trophy_changes.json")).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return Vec::new() };
    let ids: Vec<String> = enabled.iter().filter(|id| data["items"][id.as_str()].as_array().is_some_and(|v| v.iter().any(|c| c["type"] == "Prop" || c["type"] == "TowerPet")))
        .take(256).cloned().collect();
    *cache = Some((enabled, ids.clone()));
    ids
}

/// Another co-op player's tower props and pets, from the items they enabled
/// (CosmeticHelper.ApplyCoopPlayerCosmeticsToTowerModel @0x18105eff0: a tower the local player
/// doesn't own gets its owner's cosmetics). Cached per item list.
pub fn player_tower_cosmetics(root: &Path, ids: &[String]) -> (std::sync::Arc<HashMap<String, Vec<TowerProp>>>, std::sync::Arc<HashMap<String, crate::pets::PetDef>>) {
    type Entry = (std::sync::Arc<HashMap<String, Vec<TowerProp>>>, std::sync::Arc<HashMap<String, crate::pets::PetDef>>);
    static CACHE: std::sync::Mutex<Vec<(Vec<String>, Entry)>> = std::sync::Mutex::new(Vec::new());
    let mut cache = CACHE.lock().unwrap();
    if let Some((_, e)) = cache.iter().find(|(k, _)| k.as_slice() == ids) {
        return e.clone();
    }
    let (changes, names) = changes_of(root, ids);
    let props = std::sync::Arc::new(props_of(&changes, &names, |n| root.join("models/props").join(n).join("meta.json").is_file()));
    let pets = std::sync::Arc::new(crate::pets::pets_of(&changes, &names, |n| root.join("models/pets").join(n).join("meta.json").is_file()));
    if cache.len() >= 8 {
        cache.remove(0);
    }
    cache.push((ids.to_vec(), (props.clone(), pets.clone())));
    (props, pets)
}

/// Bloon skins: CosmeticHelper.AddBloonAssetChange (VERIFIED-DECOMP @0x18105a850) keeps one change
/// per BloonAssetChange.bloonId (dictionary insert, overwriting: the last enabled one wins), and that
/// bloon's displays are swapped by its prefabSwaps (original -> swapToo). Here: the bloon's model and
/// damage-state models by prefab name. A skin whose models weren't exported (an install older than
/// the step that exports them) is left out rather than drawing nothing.
pub fn apply_bloon_skins(root: &Path, data: &mut crate::data::GameData) {
    let (changes, names) = enabled_changes(root);
    let exported = |name: &str| root.join("models/bloons").join(name).join("meta.json").is_file();
    for (id, swaps) in bloon_skins(&changes, &names, exported) {
        let Some(bloon) = data.bloons.get_mut(&id) else { continue };
        let swap = |m: &mut String| if let Some(to) = swaps.get(m.as_str()) { *m = to.clone(); };
        if let Some(m) = bloon.model.as_mut() { swap(m); }
        for d in &mut bloon.damage_models { swap(&mut d.model); }
    }
}

/// The pop effect every bloon shows instead of the Pop flipbook, if an enabled item sets one:
/// CosmeticHelper.AddBloonPopFX (VERIFIED-DECOMP @0x18105ac00) stores an applyGlobal change's id as
/// globalBloonPopFX, the last enabled one winning. Its popFX prefab is exported to effects/<name>
/// (a particle effect); None when none is enabled or it isn't exported yet. Cached on the enabled
/// items, so it's cheap per frame.
pub fn global_pop_fx(root: &Path) -> Option<String> {
    static CACHE: std::sync::Mutex<Option<(std::sync::Arc<Vec<String>>, Option<String>)>> = std::sync::Mutex::new(None);
    let enabled = crate::local_profile::enabled_trophy_items(root);
    let mut cache = CACHE.lock().unwrap();
    if let Some((ids, fx)) = cache.as_ref().filter(|(ids, _)| std::sync::Arc::ptr_eq(ids, &enabled) || **ids == *enabled) {
        let _ = ids;
        return fx.clone();
    }
    let (changes, names) = enabled_changes(root);
    let fx = global_pop(&changes, &names, |n| crate::packed::exists(&root.join("effects").join(n).join("effect.json")));
    *cache = Some((enabled, fx.clone()));
    fx
}

fn global_pop(changes: &[Value], names: &HashMap<String, String>, exported: impl Fn(&str) -> bool) -> Option<String> {
    let mut fx = None;
    for c in changes.iter().filter(|c| c["type"] == "BloonPopEffect" && c["change"]["applyGlobal"].as_i64() == Some(1)) {
        if let Some(name) = c["change"]["popFX"]["guidRef"].as_str().and_then(|g| names.get(g)).filter(|n| exported(n)) {
            fx = Some(name.clone());
        }
    }
    fx
}

/// Decals: overlay class ("Red", "RedRegrow", "Moab"...) -> (BloonDecal.layer, decal prefab name).
/// CosmeticHelper.AddBloonDecal (VERIFIED-DECOMP @0x18105a9b0) sets bloonDecals[overlay layer] to
/// the decal's id for each of its bloonOverlayLayers, overwriting: per class the last enabled decal
/// wins. Its prefabs are exported to models/projectiles/<name> like the bloon overlays. Cached on the
/// enabled items.
pub fn bloon_decals(root: &Path) -> std::sync::Arc<HashMap<String, (i32, String)>> {
    type Decals = std::sync::Arc<HashMap<String, (i32, String)>>;
    static CACHE: std::sync::Mutex<Option<(std::sync::Arc<Vec<String>>, Decals)>> = std::sync::Mutex::new(None);
    let enabled = crate::local_profile::enabled_trophy_items(root);
    let mut cache = CACHE.lock().unwrap();
    if let Some((_, decals)) = cache.as_ref().filter(|(ids, _)| std::sync::Arc::ptr_eq(ids, &enabled) || **ids == *enabled) {
        return decals.clone();
    }
    let (changes, names) = enabled_changes(root);
    let decals = std::sync::Arc::new(decals_of(&changes, &names));
    *cache = Some((enabled, decals.clone()));
    decals
}

fn decals_of(changes: &[Value], names: &HashMap<String, String>) -> HashMap<String, (i32, String)> {
    let mut out = HashMap::new();
    for c in changes.iter().filter(|c| c["type"] == "BloonDecal") {
        let layer = c["change"]["layer"].as_i64().unwrap_or(0) as i32;
        for l in c["change"]["bloonOverlayLayers"].as_array().into_iter().flatten() {
            if let (Some(class), Some(name)) = (l["bloonOverlayLayer"].as_str(), l["decal"]["guidRef"].as_str().and_then(|g| names.get(g))) {
                out.insert(class.to_owned(), (layer, name.clone()));
            }
        }
    }
    out
}

/// A tower prop (the Monkey Village flags): its display (models/props/<name>) and
/// Prop.displayOffsets, "top/middle/bottom" tier patterns ("x" any) -> Unity offset.
#[derive(Clone, Debug, PartialEq)]
pub struct TowerProp {
    pub display: String,
    pub offsets: Vec<(String, [f32; 3])>,
}

/// Enabled props by tower id, in profile order (the props group is exclusive, so one per tower
/// in practice). Cached on the enabled items.
pub fn tower_props(root: &Path) -> std::sync::Arc<HashMap<String, Vec<TowerProp>>> {
    type Props = std::sync::Arc<HashMap<String, Vec<TowerProp>>>;
    static CACHE: std::sync::Mutex<Option<(std::sync::Arc<Vec<String>>, Props)>> = std::sync::Mutex::new(None);
    let enabled = crate::local_profile::enabled_trophy_items(root);
    let mut cache = CACHE.lock().unwrap();
    if let Some((_, props)) = cache.as_ref().filter(|(ids, _)| std::sync::Arc::ptr_eq(ids, &enabled) || **ids == *enabled) {
        return props.clone();
    }
    let (changes, names) = enabled_changes(root);
    let props = std::sync::Arc::new(props_of(&changes, &names, |n| root.join("models/props").join(n).join("meta.json").is_file()));
    *cache = Some((enabled, props.clone()));
    props
}

fn props_of(changes: &[Value], names: &HashMap<String, String>, exported: impl Fn(&str) -> bool) -> HashMap<String, Vec<TowerProp>> {
    let mut out: HashMap<String, Vec<TowerProp>> = HashMap::new();
    for c in changes.iter().filter(|c| c["type"] == "Prop") {
        let change = &c["change"];
        let (Some(tower), Some(display)) = (change["towerId"].as_str(), change["display"]["guidRef"].as_str().and_then(|g| names.get(g))) else { continue };
        if !exported(display) {
            continue;
        }
        let keys = change["displayOffsets"]["keys"].as_array().cloned().unwrap_or_default();
        let values = change["displayOffsets"]["values"].as_array().cloned().unwrap_or_default();
        let offsets = keys.iter().zip(&values).filter_map(|(k, v)| {
            Some((k.as_str()?.to_owned(), [v["x"].as_f64()? as f32, v["y"].as_f64()? as f32, v["z"].as_f64()? as f32]))
        }).collect();
        out.entry(tower.to_owned()).or_default().push(TowerProp { display: display.clone(), offsets });
    }
    out
}

/// PropAssetChange.FindOffset (VERIFIED-DECOMP @0x180c25550, IsTierMatch @0x180c25a20, ParseTier
/// @0x180c25fe0): each "a/b/c" pattern matches when every given tier is at most the tower's; its
/// distance adds 10 per "x" (or unparsable) and (tower tier - n) per number. The smallest distance
/// wins, a later entry on a tie. None matching: the default offset (INFERRED: zero).
pub fn prop_offset(offsets: &[(String, [f32; 3])], tiers: [u8; 3]) -> [f32; 3] {
    let mut best = (i32::MAX, [0.0; 3]);
    'entries: for (key, offset) in offsets {
        let parts: Vec<&str> = key.split('/').collect();
        let mut distance = 0;
        for i in 0..3 {
            match parts.get(i).filter(|p| **p != "x").and_then(|p| p.parse::<i32>().ok()) {
                None => distance += 10,
                Some(n) => {
                    let d = tiers[i] as i32 - n;
                    if d < 0 {
                        continue 'entries;
                    }
                    distance += d;
                }
            }
        }
        if distance <= best.0 {
            best = (distance, *offset);
        }
    }
    best.1
}

/// The enabled changes and the name table, parsed once per set of enabled items.
fn cached_changes(root: &Path) -> std::sync::Arc<(Vec<Value>, HashMap<String, String>)> {
    type Parsed = std::sync::Arc<(Vec<Value>, HashMap<String, String>)>;
    static CACHE: std::sync::Mutex<Option<(std::sync::Arc<Vec<String>>, Parsed)>> = std::sync::Mutex::new(None);
    let enabled = crate::local_profile::enabled_trophy_items(root);
    let mut cache = CACHE.lock().unwrap();
    if let Some((_, parsed)) = cache.as_ref().filter(|(ids, _)| std::sync::Arc::ptr_eq(ids, &enabled) || **ids == *enabled) {
        return parsed.clone();
    }
    let parsed = std::sync::Arc::new(enabled_changes(root));
    *cache = Some((enabled, parsed.clone()));
    parsed
}

/// The enabled pets by tower id (pets::pets_of), models exported. Cached on the enabled items.
pub fn tower_pets(root: &Path) -> std::sync::Arc<HashMap<String, crate::pets::PetDef>> {
    type Pets = std::sync::Arc<HashMap<String, crate::pets::PetDef>>;
    static CACHE: std::sync::Mutex<Option<(std::sync::Arc<Vec<String>>, Pets)>> = std::sync::Mutex::new(None);
    let enabled = crate::local_profile::enabled_trophy_items(root);
    let mut cache = CACHE.lock().unwrap();
    if let Some((_, pets)) = cache.as_ref().filter(|(ids, _)| std::sync::Arc::ptr_eq(ids, &enabled) || **ids == *enabled) {
        return pets.clone();
    }
    let parsed = cached_changes(root);
    let pets = std::sync::Arc::new(crate::pets::pets_of(&parsed.0, &parsed.1, |n| root.join("models/pets").join(n).join("meta.json").is_file()));
    *cache = Some((enabled, pets.clone()));
    pets
}

/// A Power's skin: names (its effects) and display GUIDs swapped, and the Road Spikes pile list
/// replaced (prefabArraySwaps' swapToos).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerSkin {
    pub swaps: HashMap<String, String>,
    pub piles: Option<Vec<String>>,
    /// Every prefab swap by name: the Power tower's model folders (models/<tower>/tiers/<name>).
    pub models: HashMap<String, String>,
    /// Its Powers menu icon (a spriteSwap of the generic Power icon), in sprites/TrophyPowers.
    pub icon: Option<String>,
}

/// The enabled Power skins by Power id. CosmeticHelper.AddPowerAssetChange (VERIFIED-DECOMP
/// @0x18105b030) sets powerAssetChanges[powerId] to the change's id, overwriting: the last enabled
/// one per Power. Only swaps whose replacement was exported (an effect, or a display the projectile
/// index has). Cached on the enabled items.
pub fn power_skins(root: &Path) -> std::sync::Arc<HashMap<String, PowerSkin>> {
    type Skins = std::sync::Arc<HashMap<String, PowerSkin>>;
    static CACHE: std::sync::Mutex<Option<(std::sync::Arc<Vec<String>>, Skins)>> = std::sync::Mutex::new(None);
    let enabled = crate::local_profile::enabled_trophy_items(root);
    let mut cache = CACHE.lock().unwrap();
    if let Some((_, skins)) = cache.as_ref().filter(|(ids, _)| std::sync::Arc::ptr_eq(ids, &enabled) || **ids == *enabled) {
        return skins.clone();
    }
    let parsed = cached_changes(root);
    let index: HashMap<String, Value> = std::fs::read_to_string(root.join("models/projectiles/index.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let effect = |n: &str| crate::packed::exists(&root.join("effects").join(n).join("effect.json"));
    let sprite = |n: &str| root.join("sprites/TrophyPowers").join(format!("{n}.png")).is_file();
    let skins = std::sync::Arc::new(power_skins_of(&parsed.0, &parsed.1, |g| index.contains_key(g), effect, sprite));
    *cache = Some((enabled, skins.clone()));
    skins
}

fn power_skins_of(changes: &[Value], names: &HashMap<String, String>, display: impl Fn(&str) -> bool, effect: impl Fn(&str) -> bool, sprite: impl Fn(&str) -> bool) -> HashMap<String, PowerSkin> {
    let mut out = HashMap::new();
    for c in changes.iter().filter(|c| c["type"] == "PowerAssetChange") {
        let change = &c["change"];
        let Some(power) = change["powerId"].as_str() else { continue };
        let mut skin = PowerSkin::default();
        for s in change["prefabSwaps"].as_array().into_iter().flatten() {
            let (Some(from), Some(to)) = (s["original"]["guidRef"].as_str(), s["swapToo"]["guidRef"].as_str()) else { continue };
            if let (Some(f), Some(t)) = (names.get(from), names.get(to)) {
                skin.models.insert(f.clone(), t.clone());
            }
            if display(from) && display(to) {
                skin.swaps.insert(from.to_owned(), to.to_owned());
            } else if let (Some(f), Some(t)) = (names.get(from), names.get(to)) {
                if effect(f) && effect(t) {
                    skin.swaps.insert(f.clone(), t.clone());
                }
            }
        }
        // Sprite swaps: a portrait (the Power tower's, renamed in its data like the displays), or the
        // Power's own icon (its original, the generic Power icon, isn't a file of its own).
        for s in change["spriteSwaps"].as_array().into_iter().flatten() {
            let Some(to) = s["swapToo"]["guidRef"].as_str().and_then(|g| names.get(g)).filter(|t| sprite(t)) else { continue };
            match s["original"]["guidRef"].as_str().and_then(|g| names.get(g)) {
                Some(from) => {
                    skin.swaps.insert(from.clone(), to.clone());
                }
                None => skin.icon = Some(to.clone()),
            }
        }
        for arr in change["prefabArraySwaps"].as_array().into_iter().flatten() {
            let piles: Vec<String> = arr["swapToos"].as_array().into_iter().flatten().filter_map(|g| g["guidRef"].as_str().map(str::to_owned)).collect();
            if !piles.is_empty() && piles.iter().all(|g| display(g)) {
                skin.piles = Some(piles);
            }
        }
        out.insert(power.to_owned(), skin);
    }
    out
}

/// The model folders a Power tower's skin renames (its tier index and attack displays), for tower
/// `name` (its Power's id): where the replacement was exported beside the original.
pub fn power_tower_models(root: &Path, name: &str, tiers: &Path) -> HashMap<String, String> {
    power_skins(root).get(name).map(|s| s.models.iter().filter(|(_, to)| tiers.join(to).join("meta.json").is_file())
        .map(|(f, t)| (f.clone(), t.clone())).collect()).unwrap_or_default()
}

/// A number that changes when the enabled Power skins or hero animation swaps do (the tower
/// visuals reload then).
pub fn power_skin_signature(root: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    static CACHE: std::sync::Mutex<Option<(std::sync::Arc<Vec<String>>, u64)>> = std::sync::Mutex::new(None);
    let enabled = crate::local_profile::enabled_trophy_items(root);
    if let Some((_, sig)) = CACHE.lock().unwrap().as_ref().filter(|(ids, _)| std::sync::Arc::ptr_eq(ids, &enabled) || **ids == *enabled) {
        return *sig;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let skins = power_skins(root);
    let mut keys: Vec<_> = skins.iter().map(|(k, v)| (k.clone(), { let mut m: Vec<_> = v.models.iter().collect(); m.sort(); format!("{m:?}") })).collect();
    keys.sort();
    keys.hash(&mut h);
    animation_swap_ids(&cached_changes(root).0).hash(&mut h);
    let sig = h.finish();
    *CACHE.lock().unwrap() = Some((enabled, sig));
    sig
}

/// The enabled changes that swap a hero's clips (animationSwaps), by id: their models are
/// exported as <level>@<id> (export_trophy_changes.py).
fn animation_swap_ids(changes: &[Value]) -> Vec<String> {
    changes.iter().filter(|c| c["type"] == "TowerAssetChange" && c["change"]["animationSwaps"].as_array().is_some_and(|a| !a.is_empty()))
        .filter_map(|c| c["change"]["id"].as_str().map(str::to_owned)).collect()
}

/// A hero's model folders while its kept Place & Upgrade change swaps its placement / upgrade
/// clips (TowerAssetChange.animationSwaps through the Animator's override controller: Pat's Super
/// Jump...): each level's folder to the one exported with the swapped clips, where it was.
pub fn hero_animation_models(root: &Path, name: &str, tiers: &Path) -> HashMap<String, String> {
    let parsed = cached_changes(root);
    let Some(id) = animation_swap_change(&parsed.0, name) else { return HashMap::new() };
    std::fs::read_dir(tiers).into_iter().flatten().flatten().filter_map(|e| {
        let dir = e.file_name().to_string_lossy().into_owned();
        let to = format!("{dir}@{id}");
        (!dir.contains('@') && tiers.join(&to).join("meta.json").is_file()).then_some((dir, to))
    }).collect()
}

/// The id of the change hero `name` keeps that swaps its clips (the last kept slot's, as
/// reveal_delay: INFERRED slot order).
fn animation_swap_change(changes: &[Value], name: &str) -> Option<String> {
    kept_slots(changes, name, 16).iter().flatten().filter(|c| c["animationSwaps"].as_array().is_some_and(|a| !a.is_empty()))
        .next_back().and_then(|c| c["id"].as_str().map(str::to_owned))
}

/// TowerSet names (TowerSetHelpers) as the game data's set flags.
fn set_flag(name: &str) -> u32 {
    match name.trim() {
        "Primary" => 1,
        "Military" => 2,
        "Magic" => 4,
        "Support" => 8,
        "Hero" => 16,
        _ => 0,
    }
}

/// The effect prefab names a tower's placement and upgrade effects are swapped to (PlacementEffect
/// -> PlacementEffectBats...), for tower `id` in set `set` (flags). CosmeticHelper.AddTowerAssetChange
/// (VERIFIED-DECOMP @0x18105b3e0) files each change under its exclusivity slot (0 placement,
/// 1 projectile, 2 placement + upgrade effects, 3 cosmetic) of every tower it covers (towerId, else
/// each tower in applyTowerSets), keeping a slot's first change. Here the placement slots (0, 2).
/// A change for one skin (skinId) only while the tower shows that skin: INFERRED that our heroes and
/// towers show their default skin, whose id is the tower's.
pub fn tower_effect_swaps(root: &Path, id: &str, set: u32) -> HashMap<String, String> {
    let parsed = cached_changes(root);
    let exported = |n: &str| crate::packed::exists(&root.join("effects").join(n).join("effect.json"));
    effect_swaps(&parsed.0, &parsed.1, id, set, exported)
}

fn effect_swaps(changes: &[Value], names: &HashMap<String, String>, id: &str, set: u32, exported: impl Fn(&str) -> bool) -> HashMap<String, String> {
    slot_swaps(changes, names, id, set, &[0, 2], exported)
}

/// Seconds a newly made tower stays hidden while its placement item's effect plays (Brickell's
/// Aerial Deployment 4.8 s...). DisplayModel.ApplyTowerAssetChange (VERIFIED-DECOMP @0x18111d2a0)
/// sets the tower and attack displays' delayedReveal (DisplayModel_TowerDisplay /
/// DisplayModel_AttackDisplay, unless lockDisplayDelayModification) to the change's;
/// DisplayBehavior.Initialise (@0x181028850) copies it to the node's delayTillReveal when the display
/// is made, Scene.PresentModels (@0x18150e410) counts it down by Time.deltaTime and
/// DisplayNode.get_Active (@0x180fa0940) hides the node while it's above 0. INFERRED: the kept
/// changes apply in slot order, so the last slot with a change sets it.
pub fn tower_reveal_delay(root: &Path, id: &str, set: u32) -> f32 {
    let parsed = cached_changes(root);
    reveal_delay(&parsed.0, id, set)
}

fn reveal_delay(changes: &[Value], id: &str, set: u32) -> f32 {
    kept_slots(changes, id, set).iter().flatten().last().and_then(|c| c["delayedReveal"].as_f64()).unwrap_or(0.0) as f32
}

/// Projectile skins (the projectile slot, 1): a tower's projectile display names swapped
/// (Dart -> Snowball...), the replacements in models/projectiles. Built once per frame; each tower
/// kind's swaps are worked out on first use.
pub struct ProjectileSkins {
    parsed: std::sync::Arc<(Vec<Value>, HashMap<String, String>)>,
    root: std::path::PathBuf,
    any: bool,
    towers: std::cell::RefCell<HashMap<(String, u32), HashMap<String, String>>>,
}

impl ProjectileSkins {
    pub fn new(root: &Path) -> Self {
        let parsed = cached_changes(root);
        let any = parsed.0.iter().any(|c| c["type"] == "TowerAssetChange" && c["change"]["exclusivity"].as_u64() == Some(1));
        ProjectileSkins { parsed, root: root.to_owned(), any, towers: Default::default() }
    }
    /// The display tower `id` (in set `set`) shows instead of projectile display `name`, if any.
    pub fn get(&self, id: &str, set: u32, name: &str) -> Option<String> {
        if !self.any {
            return None;
        }
        let mut towers = self.towers.borrow_mut();
        let swaps = towers.entry((id.to_owned(), set)).or_insert_with(|| {
            let exported = |n: &str| self.root.join("models/projectiles").join(n).is_dir();
            slot_swaps(&self.parsed.0, &self.parsed.1, id, set, &[1], exported)
        });
        swaps.get(name).cloned()
    }
}

/// The projectile skins' effect swaps (ExplosionMedium -> PupmkinExplosionMedium...) written into the
/// game data: TowerAssetChange swaps prefab references in the tower's own models (the game's
/// ApplyCosmeticsToGameModel), so here the effect names in game.json's tower_tiers[tower] that both
/// sides of a swap name (an exported effect each). None when no enabled skin swaps an effect (the
/// 70 MB game.json isn't touched then).
pub fn tower_effects(root: &Path) -> Option<impl FnOnce(&str) -> Option<String> + '_> {
    let parsed = cached_changes(root);
    let effect = |n: &str| crate::packed::exists(&root.join("effects").join(n).join("effect.json"));
    let mut per_tower: Vec<(String, HashMap<String, String>)> = Vec::new();
    for c in parsed.0.iter().filter(|c| c["type"] == "TowerAssetChange" && c["change"]["exclusivity"].as_u64() == Some(1)) {
        let Some(id) = c["change"]["towerId"].as_str().filter(|t| !t.is_empty()) else { continue };
        if per_tower.iter().any(|(t, _)| t == id) {
            continue;
        }
        let swaps: HashMap<String, String> = slot_swaps(&parsed.0, &parsed.1, id, 0, &[1], effect).into_iter().filter(|(from, _)| effect(from)).collect();
        if !swaps.is_empty() {
            per_tower.push((id.to_owned(), swaps));
        }
    }
    // Power skins: the placed items' displays and pile sprites (game.json power_projectiles).
    let powers = power_skins(root);
    // Tower sounds: audio swaps of the changes each tower keeps, in any slot (Snowflakes' placing
    // sounds for every monkey), the clips in audio/. Needs the towers' sets, so only looked at when
    // an enabled change swaps a sound.
    let sounds = parsed.0.iter().any(|c| c["type"] == "TowerAssetChange" && c["change"]["audioSwaps"].as_array().is_some_and(|a| !a.is_empty()));
    if per_tower.is_empty() && powers.values().all(|s| s.swaps.is_empty() && s.piles.is_none()) && !sounds {
        return None;
    }
    Some(move |json: &str| {
        let mut v: Value = serde_json::from_str(json).ok()?;
        if sounds {
            let audio = |n: &str| root.join("audio").join(format!("{n}.ogg")).is_file();
            let sets: Vec<(String, u32)> = v["shop"].as_array().into_iter().chain(v["heroes"].as_array()).flatten()
                .filter_map(|e| Some((e["id"].as_str()?.to_owned(), e["set"].as_u64()? as u32))).collect();
            for (id, set) in &sets {
                let found = slot_audio(&parsed.0, &parsed.1, id, *set, audio);
                if found.is_empty() {
                    continue;
                }
                match per_tower.iter_mut().find(|(t, _)| t == id) {
                    Some((_, swaps)) => swaps.extend(found),
                    None => per_tower.push((id.clone(), found)),
                }
            }
        }
        for (id, swaps) in &per_tower {
            if let Some(tiers) = v.get_mut("tower_tiers").and_then(|t| t.get_mut(id.as_str())) {
                rename(tiers, swaps);
            }
        }
        for (id, skin) in powers.iter().filter(|(_, s)| !s.swaps.is_empty() || s.piles.is_some()) {
            // (The Power tower's portrait, for one that places a tower.)
            if let Some(t) = v.get_mut("power_towers").and_then(|t| t.get_mut(id.as_str())) {
                rename(t, &skin.swaps);
            }
            if let Some(p) = v.get_mut("power_projectiles").and_then(|t| t.get_mut(id.as_str())) {
                rename(p, &skin.swaps);
                if let (Some(piles), Some(list)) = (&skin.piles, p.get_mut("pierce_sprites")) {
                    if list.as_array().is_some_and(|l| l.len() == piles.len()) {
                        *list = Value::from(piles.clone());
                    }
                }
            }
        }
        serde_json::to_string(&v).ok()
    })
}

pub(crate) fn rename(v: &mut Value, swaps: &HashMap<String, String>) {
    match v {
        Value::String(s) => {
            if let Some(to) = swaps.get(s.as_str()) {
                *s = to.clone();
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| rename(x, swaps)),
        Value::Object(o) => o.values_mut().for_each(|x| rename(x, swaps)),
        _ => {}
    }
}

/// The audio swaps of every change a tower keeps (any slot), by clip name, where the replacement
/// clip was exported.
fn slot_audio(changes: &[Value], names: &HashMap<String, String>, id: &str, set: u32, exported: impl Fn(&str) -> bool) -> HashMap<String, String> {
    let mut slots: [Option<&Value>; 4] = [None; 4];
    for c in changes.iter().filter(|c| c["type"] == "TowerAssetChange") {
        let change = &c["change"];
        let slot = change["exclusivity"].as_u64().unwrap_or(9) as usize;
        if slot < 4 && slots[slot].is_none() && covers(change, id, set) {
            slots[slot] = Some(change);
        }
    }
    let mut out = HashMap::new();
    for change in slots.iter().flatten() {
        for s in change["audioSwaps"].as_array().into_iter().flatten() {
            let from = s["original"]["guidRef"].as_str().and_then(|g| names.get(g));
            let to = s["swapToo"]["guidRef"].as_str().and_then(|g| names.get(g));
            if let (Some(from), Some(to)) = (from, to) {
                if exported(to) {
                    out.insert(from.clone(), to.clone());
                }
            }
        }
    }
    out
}

/// Whether a TowerAssetChange covers tower `id` in set `set` (AddTowerAssetChange: towerId, for its
/// default skin here, else applyTowerSets).
fn covers(change: &Value, id: &str, set: u32) -> bool {
    let tower = change["towerId"].as_str().unwrap_or("");
    if !tower.is_empty() {
        let skin = change["skinId"].as_str().unwrap_or("");
        tower == id && (skin.is_empty() || skin == id)
    } else if let Some(sets) = change["applyTowerSets"].as_str().filter(|s| !s.is_empty()) {
        sets.split(',').any(|s| set_flag(s) & set != 0)
    } else {
        false
    }
}

/// The change a tower keeps in each exclusivity slot (the first enabled one covering it).
fn kept_slots<'a>(changes: &'a [Value], id: &str, set: u32) -> [Option<&'a Value>; 4] {
    let mut slots: [Option<&Value>; 4] = [None; 4];
    for c in changes.iter().filter(|c| c["type"] == "TowerAssetChange") {
        let change = &c["change"];
        let tower = change["towerId"].as_str().unwrap_or("");
        let covers = if !tower.is_empty() {
            let skin = change["skinId"].as_str().unwrap_or("");
            tower == id && (skin.is_empty() || skin == id)
        } else if let Some(sets) = change["applyTowerSets"].as_str().filter(|s| !s.is_empty()) {
            sets.split(',').any(|s| set_flag(s) & set != 0)
        } else {
            false
        };
        let slot = change["exclusivity"].as_u64().unwrap_or(9) as usize;
        if covers && slot < 4 && slots[slot].is_none() {
            slots[slot] = Some(change);
        }
    }
    slots
}

/// The prefab swaps of the changes a tower keeps in the given exclusivity slots.
fn slot_swaps(changes: &[Value], names: &HashMap<String, String>, id: &str, set: u32, wanted: &[usize], exported: impl Fn(&str) -> bool) -> HashMap<String, String> {
    let slots = kept_slots(changes, id, set);
    let mut out = HashMap::new();
    for change in wanted.iter().filter_map(|&k| slots[k]) {
        for s in change["prefabSwaps"].as_array().into_iter().flatten() {
            let from = s["original"]["guidRef"].as_str().and_then(|g| names.get(g));
            let to = s["swapToo"]["guidRef"].as_str().and_then(|g| names.get(g));
            if let (Some(from), Some(to)) = (from, to) {
                if exported(to) {
                    out.insert(from.clone(), to.clone());
                }
            }
        }
    }
    out
}

/// The global pop effect's sounds (BloonPopFX.popSound1..4, soundEffectTimeDelay / FF) on every
/// bloon's pop sounds when the enabled pop item has them (the same item as global_pop_fx: the last
/// enabled applyGlobal one). A delay of -1 keeps the bloon's own. INFERRED: the item's sounds replace
/// each bloon's PopEffectModel sounds, as its effect replaces the Pop flipbook.
pub fn apply_pop_sounds(root: &Path, data: &mut crate::data::GameData) {
    let parsed = cached_changes(root);
    let audio = |n: &str| root.join("audio").join(format!("{n}.ogg")).is_file();
    let Some((names, frames, frames_ff)) = pop_sounds(&parsed.0, &parsed.1, audio) else { return };
    for b in data.bloons.values_mut() {
        if let Some(p) = b.pop_sound.as_mut() {
            p.names = names.clone();
            if let Some(f) = frames {
                p.frames = f;
            }
            if let Some(f) = frames_ff {
                p.frames_ff = f;
            }
        }
    }
}

fn pop_sounds(changes: &[Value], names: &HashMap<String, String>, exported: impl Fn(&str) -> bool) -> Option<(Vec<String>, Option<u32>, Option<u32>)> {
    let change = changes.iter().filter(|c| c["type"] == "BloonPopEffect" && c["change"]["applyGlobal"].as_i64() == Some(1)).next_back()?;
    let change = &change["change"];
    let clips: Vec<String> = (1..=4).filter_map(|i| change[format!("popSound{i}")]["guidRef"].as_str().and_then(|g| names.get(g)).filter(|n| exported(n)).cloned()).collect();
    if clips.is_empty() {
        return None;
    }
    let delay = |k: &str| change[k].as_i64().filter(|d| *d >= 0).map(|d| d as u32);
    Some((clips, delay("soundEffectTimeDelay"), delay("soundEffectTimeDelayFF")))
}

/// bloon id -> {original prefab name: skin prefab name}, the last change per bloon winning.
fn bloon_skins(changes: &[Value], names: &HashMap<String, String>, exported: impl Fn(&str) -> bool) -> HashMap<String, HashMap<String, String>> {
    let mut per_bloon = HashMap::new();
    for c in changes.iter().filter(|c| c["type"] == "BloonAssetChange") {
        let change = &c["change"];
        let Some(bloon) = change["bloonId"].as_str() else { continue };
        let swaps: HashMap<String, String> = change["prefabSwaps"].as_array().into_iter().flatten().filter_map(|s| {
            let from = names.get(s["original"]["guidRef"].as_str()?)?;
            let to = names.get(s["swapToo"]["guidRef"].as_str()?)?;
            exported(to).then(|| (from.clone(), to.clone()))
        }).collect();
        per_bloon.insert(bloon.to_owned(), swaps);
    }
    per_bloon
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn last_enabled_skin_per_bloon_wins_and_unexported_models_are_skipped() {
        let names: HashMap<String, String> = [("a", "Bad3D"), ("b", "BadBones"), ("c", "BadPinata"), ("d", "BadDamageState3D1"), ("e", "BadPinataDS1")]
            .into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        let swap = |o: &str, t: &str| json!({"original": {"guidRef": o}, "swapToo": {"guidRef": t}});
        let changes = vec![
            json!({"type": "BloonAssetChange", "change": {"bloonId": "Bad", "prefabSwaps": [swap("a", "b")]}}),
            json!({"type": "BloonDecal", "change": {}}),
            json!({"type": "BloonAssetChange", "change": {"bloonId": "Bad", "prefabSwaps": [swap("a", "c"), swap("d", "e")]}}),
        ];
        let skins = bloon_skins(&changes, &names, |n| n != "BadPinataDS1");
        assert_eq!(skins.len(), 1);
        assert_eq!(skins["Bad"].get("Bad3D").map(String::as_str), Some("BadPinata"));
        assert!(!skins["Bad"].contains_key("BadDamageState3D1"));
    }
    #[test]
    fn the_last_enabled_global_pop_effect_wins() {
        let names: HashMap<String, String> = [("p", "BonePop"), ("q", "PinataPop"), ("r", "HeartsPop")]
            .into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        let pop = |g: &str, global: i64| json!({"type": "BloonPopEffect", "change": {"applyGlobal": global, "popFX": {"guidRef": g}}});
        assert_eq!(global_pop(&[pop("p", 1), pop("q", 0)], &names, |_| true).as_deref(), Some("BonePop"));
        assert_eq!(global_pop(&[pop("p", 1), pop("r", 1)], &names, |_| true).as_deref(), Some("HeartsPop"));
        assert_eq!(global_pop(&[pop("p", 1), pop("r", 1)], &names, |n| n != "HeartsPop").as_deref(), Some("BonePop"));
        assert_eq!(global_pop(&[pop("q", 0)], &names, |_| true), None);
    }
    #[test]
    fn the_last_enabled_decal_per_overlay_class_wins() {
        let names: HashMap<String, String> = [("h", "HatMed"), ("H", "HatMoab"), ("b", "BeardMed")]
            .into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        let decal = |layers: &[(&str, &str)]| json!({"type": "BloonDecal", "change": {"layer": 0,
            "bloonOverlayLayers": layers.iter().map(|(c, g)| json!({"bloonOverlayLayer": c, "decal": {"guidRef": g}})).collect::<Vec<_>>()}});
        let d = decals_of(&[decal(&[("Red", "h"), ("Moab", "H")]), decal(&[("Red", "b")])], &names);
        assert_eq!(d["Red"].1, "BeardMed");
        assert_eq!(d["Moab"].1, "HatMoab");
        assert_eq!(d.len(), 2);
    }
    #[test]
    fn prop_offsets_pick_the_closest_tier_pattern() {
        // The Village flags' table.
        let o = |k: &str, x: f32| (k.to_owned(), [x, 0.0, 0.0]);
        let table = vec![o("x/x/x", 1.0), o("x/3/x", 2.0), o("3/x/x", 3.0), o("x/x/3", 4.0), o("x/x/5", 5.0), o("x/5/x", 6.0), o("5/x/x", 7.0)];
        assert_eq!(prop_offset(&table, [0, 0, 0])[0], 1.0);
        assert_eq!(prop_offset(&table, [2, 0, 2])[0], 1.0);
        assert_eq!(prop_offset(&table, [3, 0, 2])[0], 3.0);
        assert_eq!(prop_offset(&table, [0, 4, 2])[0], 2.0);
        assert_eq!(prop_offset(&table, [0, 2, 5])[0], 5.0);
        assert_eq!(prop_offset(&table, [5, 2, 0])[0], 7.0);
        // A tie goes to the later entry: x/x/3 (20 + 1) against... nothing else at 2/0/4.
        assert_eq!(prop_offset(&table, [2, 0, 4])[0], 4.0);
        assert_eq!(prop_offset(&[], [5, 0, 0]), [0.0; 3]);
    }
    #[test]
    fn props_keep_their_tower_and_offsets() {
        let names: HashMap<String, String> = [("f".to_owned(), "FlagUK".to_owned())].into_iter().collect();
        let c = json!({"type": "Prop", "change": {"towerId": "MonkeyVillage", "display": {"guidRef": "f"},
            "displayOffsets": {"keys": ["x/x/x"], "values": [{"x": -10.0, "y": 0.0, "z": -3.0}]}}});
        let p = props_of(&[c.clone()], &names, |_| true);
        assert_eq!(p["MonkeyVillage"], vec![TowerProp { display: "FlagUK".into(), offsets: vec![("x/x/x".into(), [-10.0, 0.0, -3.0])] }]);
        assert!(props_of(&[c], &names, |_| false).is_empty());
    }
    #[test]
    fn tower_effects_follow_the_first_change_per_slot_and_the_default_skin() {
        let names: HashMap<String, String> = [("u", "UpgradeEffect"), ("b", "UpgradeEffectBats"), ("g", "UpgradeEffectGhosts"),
            ("h", "HeroPlacementEffect"), ("q", "QuincyFireworks"), ("c", "CyberFireworks")].into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        let set_change = |to: &str, sets: &str| json!({"type": "TowerAssetChange", "change": {"towerId": "", "applyTowerSets": sets, "skinId": "", "exclusivity": 2,
            "prefabSwaps": [{"original": {"guidRef": "u"}, "swapToo": {"guidRef": to}}]}});
        let hero = |to: &str, skin: &str| json!({"type": "TowerAssetChange", "change": {"towerId": "Quincy", "applyTowerSets": "", "skinId": skin, "exclusivity": 0,
            "prefabSwaps": [{"original": {"guidRef": "h"}, "swapToo": {"guidRef": to}}]}});
        let changes = [set_change("b", "Primary,Military,Magic,Support"), set_change("g", "Primary"), hero("c", "Cyber Quincy"), hero("q", "Quincy")];
        let dart = effect_swaps(&changes, &names, "DartMonkey", 1, |_| true);
        assert_eq!(dart["UpgradeEffect"], "UpgradeEffectBats");
        let quincy = effect_swaps(&changes, &names, "Quincy", 16, |_| true);
        assert_eq!(quincy.get("HeroPlacementEffect").map(String::as_str), Some("QuincyFireworks"));
        assert!(!quincy.contains_key("UpgradeEffect"));
        assert!(effect_swaps(&changes, &names, "DartMonkey", 1, |_| false).is_empty());
    }
    #[test]
    fn a_heros_placement_item_delays_its_reveal() {
        let change = |tower: &str, sets: &str, slot: u64, delay: f64| json!({"type": "TowerAssetChange", "change": {"towerId": tower,
            "applyTowerSets": sets, "skinId": "", "exclusivity": slot, "delayedReveal": delay, "prefabSwaps": []}});
        let changes = [change("AdmiralBrickell", "", 0, 4.817), change("", "Primary,Military,Magic,Support", 2, 0.0)];
        assert!((reveal_delay(&changes, "AdmiralBrickell", 16) - 4.817).abs() < 1e-6);
        assert_eq!(reveal_delay(&changes, "Quincy", 16), 0.0);
        assert_eq!(reveal_delay(&changes, "DartMonkey", 1), 0.0);
    }
    #[test]
    fn a_heros_clip_swap_names_its_kept_change() {
        let change = |tower: &str, slot: u64, id: &str, swaps: bool| json!({"type": "TowerAssetChange", "change": {"towerId": tower,
            "applyTowerSets": "", "skinId": "", "exclusivity": slot, "id": id, "prefabSwaps": [],
            "animationSwaps": if swaps { json!([{"original": {"guidRef": "a"}, "swapToo": {"guidRef": "b"}}]) } else { json!([]) }}});
        let changes = [change("PatFusty", 0, "PatFustyPlacementSuperjump", true), change("PatFusty", 0, "Other", true), change("Quincy", 0, "QuincyPlain", false)];
        assert_eq!(animation_swap_change(&changes, "PatFusty").as_deref(), Some("PatFustyPlacementSuperjump"));
        assert_eq!(animation_swap_change(&changes, "Quincy"), None);
        assert_eq!(animation_swap_ids(&changes), ["PatFustyPlacementSuperjump", "Other"]);
    }
    #[test]
    fn projectile_skins_use_only_the_projectile_slot() {
        let names: HashMap<String, String> = [("d", "Dart"), ("s", "Snowball"), ("u", "UpgradeEffect"), ("b", "UpgradeEffectBats")]
            .into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        let change = |slot: u64, tower: &str, from: &str, to: &str| json!({"type": "TowerAssetChange", "change": {"towerId": tower, "applyTowerSets": if tower.is_empty() { "Primary" } else { "" },
            "skinId": "", "exclusivity": slot, "prefabSwaps": [{"original": {"guidRef": from}, "swapToo": {"guidRef": to}}]}});
        let changes = [change(1, "DartMonkey", "d", "s"), change(2, "", "u", "b")];
        let proj = slot_swaps(&changes, &names, "DartMonkey", 1, &[1], |_| true);
        assert_eq!(proj.len(), 1);
        assert_eq!(proj["Dart"], "Snowball");
        assert!(slot_swaps(&changes, &names, "TackShooter", 1, &[1], |_| true).is_empty());
        // No placement change with a delay: shown at once.
        assert_eq!(reveal_delay(&changes, "DartMonkey", 1), 0.0);
    }
    #[test]
    fn effect_names_are_renamed_only_inside_the_tower() {
        let swaps: HashMap<String, String> = [("ExplosionMedium".to_owned(), "PupmkinExplosionMedium".to_owned())].into_iter().collect();
        let mut v = json!({"a": ["ExplosionMedium", {"fx": "ExplosionMedium", "n": 3}], "b": "ExplosionMediumX"});
        rename(&mut v, &swaps);
        assert_eq!(v, json!({"a": ["PupmkinExplosionMedium", {"fx": "PupmkinExplosionMedium", "n": 3}], "b": "ExplosionMediumX"}));
    }
    #[test]
    fn power_skins_keep_exported_swaps_and_the_last_skin() {
        let names: HashMap<String, String> = [("e", "MonkeyBoostFullScreen"), ("f", "MonkeyBoostFireworksFullScreen"), ("s", "MonkeyBoostSugarRushFullScreen")]
            .into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        let skin = |to: &str| json!({"type": "PowerAssetChange", "change": {"powerId": "MonkeyBoost", "prefabArraySwaps": [],
            "prefabSwaps": [{"original": {"guidRef": "e"}, "swapToo": {"guidRef": to}}, {"original": {"guidRef": "g1"}, "swapToo": {"guidRef": "g2"}}]}});
        let skins = power_skins_of(&[skin("f"), skin("s")], &names, |g| g.starts_with('g'), |_| true, |_| true);
        assert_eq!(skins["MonkeyBoost"].swaps["MonkeyBoostFullScreen"], "MonkeyBoostSugarRushFullScreen");
        assert_eq!(skins["MonkeyBoost"].swaps["g1"], "g2");
    }
    #[test]
    fn tower_sounds_follow_the_kept_changes_in_any_slot() {
        let names: HashMap<String, String> = [("m", "PlaceTowerMonkey01"), ("s", "PlaceTowerSnowflakes01"), ("b", "PlaceTowerMonkeyBats01")]
            .into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        let set = |to: &str| json!({"type": "TowerAssetChange", "change": {"towerId": "", "applyTowerSets": "Primary,Military", "skinId": "", "exclusivity": 2,
            "audioSwaps": [{"original": {"guidRef": "m"}, "swapToo": {"guidRef": to}}]}});
        let changes = [set("s"), set("b")];
        assert_eq!(slot_audio(&changes, &names, "DartMonkey", 1, |_| true)["PlaceTowerMonkey01"], "PlaceTowerSnowflakes01");
        assert!(slot_audio(&changes, &names, "Alchemist", 4, |_| true).is_empty());
        assert!(slot_audio(&changes, &names, "DartMonkey", 1, |_| false).is_empty());
    }
    #[test]
    fn the_last_global_pop_item_brings_its_sounds() {
        let names: HashMap<String, String> = (1..=4).map(|i| (format!("c{i}"), format!("PopConfetti0{i}"))).collect();
        let item = |sounds: bool, d: i64| json!({"type": "BloonPopEffect", "change": {"applyGlobal": 1, "soundEffectTimeDelay": d, "soundEffectTimeDelayFF": -1,
            "popSound1": {"guidRef": if sounds { "c1" } else { "" }}, "popSound2": {"guidRef": if sounds { "c2" } else { "" }},
            "popSound3": {"guidRef": ""}, "popSound4": {"guidRef": ""}}});
        let (clips, f, ff) = pop_sounds(&[item(false, -1), item(true, 20)], &names, |_| true).unwrap();
        assert_eq!(clips, vec!["PopConfetti01", "PopConfetti02"]);
        assert_eq!((f, ff), (Some(20), None));
        assert!(pop_sounds(&[item(true, 20), item(false, -1)], &names, |_| true).is_none());
    }
    #[test]
    fn the_exported_sepia_skin_maps_every_moab_class_model() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/trophy_changes.json");
        let Some(data) = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return };
        let names: HashMap<String, String> = serde_json::from_value(data["names"].clone()).unwrap();
        let changes: Vec<Value> = data["items"]["BloonsAllMOABSepia"].as_array().unwrap().clone();
        let skins = bloon_skins(&changes, &names, |_| true);
        assert_eq!(skins["Bad"]["Bad3D"], "BadSepia");
        assert_eq!(skins["Bad"]["BadDamageState3D1"], "BadSepiaDS1");
        assert!(skins.len() >= 12, "{:?}", skins.keys().collect::<Vec<_>>());
    }
}
