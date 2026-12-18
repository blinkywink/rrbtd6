//! The Mod Editor's data model (mod_editor.rs is its screen): what a player changed, written as
//! the ModPackageModel BTD6 58.0's own Mod Editor saves (docs/dev/OFFICIAL_MODS.md, "The format"),
//! so tools/assets/official_mods.py imports it exactly like a mod made in BTD6.
//!
//! A change is what 58.0's editor records for one field (CascadeAuthoring.BuildRule): a modifier
//! rule with one operation (Set / Inc / Mul: the value editor's Set, Add, Multiply), its target
//! (entity kind + filters: Cascade All = `minTiers`, Direct = `crosspathTiers` on towers), the
//! trail from the entity to the field's node (member + guid per step, SlimSegments) and the
//! entity it was made on (`authoredOnGuid`). Isolate writes a patch on that one node instead. A
//! ready-made option (a seed) is a structural Add / Remove / Retype rule naming it. Everything else
//! a loaded package holds (another editor's rules, patches) is kept as it was.
//!
//! The catalog (what can be edited, with each field's node guid and trail) is written by
//! `official_mods.py catalog` into <local_extracted>/game_model/mod_editor (docs/dev/MOD_EDITOR.md).
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// RustTD6's folder of mods made in its Mod Editor, beside local_extracted (the importer's
/// CREATED): <install>/mods_btd6_created/<id>.json.
pub const CREATED: &str = "mods_btd6_created";
/// The modifier bundle RustTD6's editor writes its rules into.
pub const BUNDLE: &str = "RustTD6 Mod Editor";
/// The game version the editor writes into a manifest.
pub const GAME_VERSION: &str = "58.0";

pub fn created_dir(root: &Path) -> PathBuf {
    root.parent().map(Path::to_path_buf).unwrap_or_default().join(CREATED)
}
pub fn catalog_dir(root: &Path) -> PathBuf {
    root.join("game_model/mod_editor")
}
/// A tower family's catalog file (official_mods.py family_file).
pub fn family_file(base: &str) -> String {
    let s: String = base.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    format!("{s}.json")
}

// ---- the catalog -------------------------------------------------------------------------------

/// One editable field: its key, label (ModEditor localization key), group, kind (f / i / b), value,
/// node guid, field name, trail from its entity, and why the import can't take a change to it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Field {
    pub k: String,
    pub l: String,
    pub g: String,
    pub t: String,
    pub v: Value,
    pub n: String,
    pub p: String,
    #[serde(default)]
    pub s: Vec<(String, String)>,
    #[serde(default)]
    pub x: Option<String>,
    /// Kind "bits": a flags field shown as one switch per bit ([bit, label key]).
    #[serde(default)]
    pub m: Vec<(i64, String)>,
}
impl Field {
    pub fn is_bits(&self) -> bool {
        self.t == "bits"
    }
    pub fn is_bool(&self) -> bool {
        self.t == "b"
    }
    pub fn number(&self) -> f64 {
        self.v.as_f64().unwrap_or(0.0)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[allow(dead_code)] // (the catalog's whole record)
pub struct TowerEntry {
    pub id: String,
    #[serde(default)]
    pub guid: Option<String>,
    #[serde(default)]
    pub set: Option<i64>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub count: usize,
}

/// A bloon, Power or Monkey Knowledge entry (their fields are in the index).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Entity {
    pub id: String,
    #[serde(default, rename = "baseId")]
    pub base_id: Option<String>,
    #[serde(default)]
    pub guid: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub category: Option<i64>,
    #[serde(default)]
    pub fields: Vec<Field>,
    /// Bloons: the game browser's place (section, group key, dontShowInSandboxOnRelease,
    /// layerNumber); none when the browser leaves it out (SimpleViewTrees.BuildBloons).
    #[serde(default)]
    pub browse: Option<(String, String, bool, i64)>,
    /// Bloons: SpawnChildrenModel.children (ids, in order).
    #[serde(default)]
    pub children: Vec<String>,
    /// Bloons: damageDisplayStates (DamageStateModel), in order.
    #[serde(default)]
    pub states: Vec<VisualState>,
}

/// A bloon's DamageStateModel: its display (prefab name), healthPercent, and the 2D sprite when
/// one exists (Bloons/CeramicDamage1).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct VisualState {
    #[serde(default)]
    pub display: String,
    #[serde(default)]
    pub health: f64,
    #[serde(default)]
    pub sprite: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Seeds {
    #[serde(default)]
    pub projectile: Vec<String>,
    #[serde(default)]
    pub weapon: Vec<String>,
    #[serde(default)]
    pub emission: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[allow(dead_code)] // (the catalog's whole record)
pub struct Catalog {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub towers: Vec<TowerEntry>,
    #[serde(default)]
    pub bloons: Vec<Entity>,
    #[serde(default)]
    pub powers: Vec<Entity>,
    #[serde(default)]
    pub knowledge: Vec<Entity>,
    #[serde(default)]
    pub seeds: Seeds,
}
impl Catalog {
    pub fn load(dir: &Path) -> Option<Catalog> {
        serde_json::from_str(&std::fs::read_to_string(dir.join("catalog.json")).ok()?).ok()
    }
}

/// A weapon of a tower tier: its trail (attack, weapon), its projectile's trail, the seeds its
/// projectile / weapon already hold, and its emission's type.
#[derive(Clone, Debug, Default, Deserialize)]
#[allow(dead_code)] // (the catalog's whole record)
pub struct Weapon {
    #[serde(default)]
    pub name: Option<String>,
    pub guid: String,
    #[serde(default)]
    pub attack: Option<String>,
    #[serde(default)]
    pub seg: Vec<(String, String)>,
    #[serde(default)]
    pub projectile: Option<Vec<(String, String)>>,
    #[serde(default)]
    pub has: Vec<String>,
    #[serde(default)]
    pub emission: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[allow(dead_code)] // (the catalog's whole record)
pub struct Ability {
    #[serde(default)]
    pub name: Option<String>,
    pub guid: String,
}

/// One sub-tower of a tier: its name, its own icon sprite (none: its host tower's) and, when the
/// catalog could address it, its own tower view (what the row's JumpTo opens nested): fields,
/// weapons, abilities and its own sub-towers. Every segment of those starts at the host tower's
/// node, so an edit made nested is a change on the host tier (official_mods.py sub_towers).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct SubTower {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub guid: Option<String>,
    #[serde(default)]
    pub fields: Vec<Field>,
    #[serde(default)]
    pub weapons: Vec<Weapon>,
    #[serde(default)]
    pub abilities: Vec<Ability>,
    #[serde(default, rename = "subTowers")]
    pub sub_towers: Vec<SubTower>,
}
impl SubTower {
    /// Whether the catalog has this sub-tower's own view (it has a node to open).
    pub fn openable(&self) -> bool {
        self.guid.is_some()
    }
}

/// The indices (through `sub_towers`, outermost first) of the first sub-tower below `subs` that
/// `holds` accepts.
pub fn find_nested(subs: &[SubTower], holds: &dyn Fn(&SubTower) -> bool) -> Option<Vec<usize>> {
    for (i, s) in subs.iter().enumerate() {
        if holds(s) {
            return Some(vec![i]);
        }
        if let Some(mut rest) = find_nested(&s.sub_towers, holds) {
            rest.insert(0, i);
            return Some(rest);
        }
    }
    None
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Tier {
    pub name: String,
    pub guid: String,
    pub tiers: Vec<i64>,
    #[serde(default)]
    pub paragon: bool,
    #[serde(default)]
    pub fields: Vec<Field>,
    #[serde(default)]
    pub weapons: Vec<Weapon>,
    #[serde(default)]
    pub abilities: Vec<Ability>,
    /// The sub-tower tab's list (TowerCatalogService.GetSubTowers, official_mods.py sub_towers).
    #[serde(default, rename = "subTowers")]
    pub sub_towers: Vec<SubTower>,
    /// This tier's own upgrade (one path): its name.
    #[serde(default)]
    pub upgrade: Option<String>,
    /// Set on the editor's view of a sub-tower opened nested (never in the catalog): its name and
    /// icon. The tier's name / guid / tiers stay the host tier's, the entity the changes land on.
    #[serde(skip)]
    pub nested: Option<(String, Option<String>)>,
}
impl Tier {
    pub fn tiers3(&self) -> [i64; 3] {
        [self.tiers.first().copied().unwrap_or(0), self.tiers.get(1).copied().unwrap_or(0), self.tiers.get(2).copied().unwrap_or(0)]
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Upgrade {
    pub name: String,
    #[serde(default)]
    pub guid: Option<String>,
    pub path: usize,
    pub tier: i64,
    #[serde(default)]
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Family {
    pub id: String,
    #[serde(default)]
    pub tiers: Vec<Tier>,
    #[serde(default)]
    pub upgrades: Vec<Upgrade>,
}
impl Family {
    pub fn load(dir: &Path, base: &str) -> Option<Family> {
        serde_json::from_str(&std::fs::read_to_string(dir.join("towers").join(family_file(base))).ok()?).ok()
    }
    pub fn tier_named(&self, name: &str) -> Option<&Tier> {
        self.tiers.iter().find(|t| t.name == name)
    }
}

// ---- the draft ---------------------------------------------------------------------------------

/// The entity kinds a rule can target (ModifierResolver.Kinds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Tower,
    Bloon,
    Upgrade,
    Power,
    Knowledge,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Tower => "Tower",
            Kind::Bloon => "Bloon",
            Kind::Upgrade => "Upgrade",
            Kind::Power => "Power",
            Kind::Knowledge => "Knowledge",
        }
    }
    /// ModifierResolver.ResolveKind: by name, ignoring case; none means Tower.
    pub fn parse(name: Option<&str>) -> Option<Kind> {
        let name = name.unwrap_or("Tower");
        [Kind::Tower, Kind::Bloon, Kind::Upgrade, Kind::Power, Kind::Knowledge].into_iter().find(|k| k.name().eq_ignore_ascii_case(name))
    }
    /// The decoded model type of an Isolate patch's bundle (PatchBundle.rootType).
    fn root_type(self) -> &'static str {
        match self {
            Kind::Tower => "TowerModel",
            Kind::Bloon => "BloonModel",
            Kind::Upgrade => "UpgradeModel",
            Kind::Power => "PowerModel",
            Kind::Knowledge => "KnowledgeModel",
        }
    }
    fn from_root_type(t: &str) -> Option<Kind> {
        [Kind::Tower, Kind::Bloon, Kind::Upgrade, Kind::Power, Kind::Knowledge].into_iter().find(|k| k.root_type() == t)
    }
}

/// How far a change reaches (the value editor's Link type: CascadeReach + Isolate).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// AllDescendants: this tier and every upgrade above it (towers: `minTiers`; bloons: every
    /// bloon of its base).
    CascadeAll,
    /// DirectCrosspaths: towers with exactly these tiers (`crosspathTiers`); others: this entity.
    Direct,
    /// This one node only: a patch.
    Isolate,
}
impl Reach {
    pub const ALL: [Reach; 3] = [Reach::CascadeAll, Reach::Direct, Reach::Isolate];
    /// The ModEditor localization key of its name.
    pub fn label_key(self) -> &'static str {
        match self {
            Reach::CascadeAll => "CascadeAll",
            Reach::Direct => "Direct",
            Reach::Isolate => "Isolate",
        }
    }
    /// The link type's icon (ResizedImages/UI/ModSystem).
    pub fn icon(self) -> &'static str {
        match self {
            Reach::CascadeAll => "CascadeAllIcon",
            Reach::Direct => "DirectIcon",
            Reach::Isolate => "Isolate",
        }
    }
}

/// The value editor's Mod OP (CascadeOp Set / Add / Multiply = PatchOpKind Set / Inc / Mul).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Set,
    Add,
    Mul,
}
impl Op {
    pub fn kind(self) -> &'static str {
        match self {
            Op::Set => "Set",
            Op::Add => "Inc",
            Op::Mul => "Mul",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Op::Set => "Set",
            Op::Add => "Add",
            Op::Mul => "Mul",
        }
    }
    fn parse(kind: Option<&str>) -> Option<Op> {
        match kind.unwrap_or("Set").to_ascii_lowercase().as_str() {
            "set" => Some(Op::Set),
            "inc" => Some(Op::Add),
            "mul" => Some(Op::Mul),
            _ => None,
        }
    }
    /// What the value becomes (FoldValues for one op; float32 as the game computes).
    pub fn apply(self, base: f64, v: f64) -> f64 {
        let r = match self {
            Op::Set => v as f32,
            Op::Add => base as f32 + v as f32,
            Op::Mul => base as f32 * v as f32,
        };
        r as f64
    }
}

/// The entity a change was made on.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub kind: Kind,
    /// Towers: the tier's name (DartMonkey-200); others: the entity's id.
    pub name: String,
    /// Towers: baseId; bloons: baseId; others: the id.
    pub base: String,
    pub guid: String,
    /// Towers: the tier's tiers.
    pub tiers: [i64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Amount {
    Num(f64),
    Bool(bool),
}
impl Amount {
    fn json(&self) -> Value {
        match self {
            Amount::Num(v) => json_number(*v),
            Amount::Bool(b) => Value::Bool(*b),
        }
    }
}
/// The `valueType` label the game's editor writes beside an enum value, as in real packages
/// ("BloonProperties:Purple", "BloonProperties:Lead, White": the type, then the flag names).
/// Only bloonProperties' four immunity bits (Lead 1, Black 2, White 4, Purple 8) are known here;
/// another value gets no label (the importer reads the number either way).
fn value_type(field: &str, value: &Amount) -> Option<String> {
    const NAMES: [(i64, &str); 4] = [(1, "Lead"), (2, "Black"), (4, "White"), (8, "Purple")];
    let Amount::Num(v) = value else { return None };
    let v = *v as i64;
    if field != "bloonProperties" || v <= 0 || v & !15 != 0 {
        return None;
    }
    let names: Vec<&str> = NAMES.iter().filter(|(b, _)| v & b != 0).map(|(_, n)| *n).collect();
    Some(format!("BloonProperties:{}", names.join(", ")))
}

/// A number as JSON: whole numbers as integers (Newtonsoft writes a boxed double with a ".0").
fn json_number(v: f64) -> Value {
    serde_json::Number::from_f64(v).map(Value::Number).unwrap_or(Value::from(0))
}

/// One field change.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub id: String,
    pub target: Target,
    /// The catalog field key (node guid : field).
    pub key: String,
    pub field: String,
    pub node: String,
    pub segs: Vec<(String, String)>,
    pub op: Op,
    pub value: Amount,
    pub reach: Reach,
}

/// What a seed change does: add the ready-made option, take matching ones away, or replace the
/// node in a single slot (a weapon's emission).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedAction {
    Add,
    Remove,
    Retype,
}
impl SeedAction {
    fn kind(self) -> &'static str {
        match self {
            SeedAction::Add => "Add",
            SeedAction::Remove => "Remove",
            SeedAction::Retype => "Retype",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SeedChange {
    pub id: String,
    pub target: Target,
    /// The trail to the slot's owner (a projectile, a weapon) and the slot's member.
    pub segs: Vec<(String, String)>,
    pub member: String,
    pub seed: String,
    pub action: SeedAction,
    pub reach: Reach,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: u32,
    pub changes: Vec<Change>,
    pub seeds: Vec<SeedChange>,
    /// What a loaded package held that this editor doesn't write: the manifest's other members,
    /// other modifier bundles, rules of its bundle it can't read, other patch bundles.
    pub keep_manifest: Map<String, Value>,
    pub keep_bundles: Vec<Value>,
    pub keep_rules: Vec<Value>,
    pub keep_patches: Vec<Value>,
}

/// A new id (32 hex digits, as Guid "N").
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let mut h = blake3::Hasher::new();
    h.update(&t.to_le_bytes());
    h.update(&std::process::id().to_le_bytes());
    h.update(&N.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    h.finalize().to_hex()[..32].to_owned()
}

fn segments_json(segs: &[(String, String)]) -> Value {
    Value::Array(segs.iter().map(|(m, g)| json!({"member": m, "guid": g})).collect())
}
fn segments_of(v: Option<&Value>) -> Option<Vec<(String, String)>> {
    let Some(v) = v else { return Some(Vec::new()) };
    v.as_array()?.iter().map(|s| {
        let o = s.as_object()?;
        // (Only member + guid steps: what SlimSegments leaves.)
        if o.keys().any(|k| k != "member" && k != "guid") {
            return None;
        }
        Some((o.get("member")?.as_str()?.to_owned(), o.get("guid")?.as_str()?.to_owned()))
    }).collect()
}

impl Draft {
    pub fn new(name: &str) -> Draft {
        Draft { id: new_id(), name: name.to_owned(), version: 1, ..Default::default() }
    }

    /// The target filters of a rule (CascadeAuthoring.TowerFilters / BloonFilters / ExactFilters).
    fn filters(t: &Target, reach: Reach) -> (Value, Option<&'static str>) {
        match (t.kind, reach) {
            (Kind::Tower, Reach::CascadeAll) => (json!({"ids": [t.base], "minTiers": t.tiers}), Some("AllDescendants")),
            (Kind::Tower, _) => (json!({"ids": [t.base], "crosspathTiers": t.tiers}), None),
            (Kind::Bloon, Reach::CascadeAll) => (json!({"ids": [t.base]}), Some("AllDescendants")),
            (Kind::Bloon, _) => (json!({"guids": [t.guid]}), None),
            _ => (json!({"ids": [t.name]}), None),
        }
    }

    fn rule(t: &Target, reach: Reach, op: Value) -> Value {
        let (filters, cascade) = Self::filters(t, reach);
        let mut r = json!({
            "patch": {"operations": [op]},
            "target": {"entityType": t.kind.name(), "filters": filters},
            "authoredOnGuid": t.guid,
            "enabled": true,
            "label": t.name,
        });
        if let Some(c) = cascade {
            r["cascade"] = json!(c);
        }
        r
    }

    /// The ModPackageModel (Newtonsoft's shape: defaults left out).
    pub fn package(&self) -> Value {
        let mut manifest = self.keep_manifest.clone();
        manifest.insert("id".into(), json!(self.id));
        manifest.insert("name".into(), json!(self.name));
        manifest.insert("version".into(), json!(self.version.max(1).to_string()));
        manifest.insert("gameVersion".into(), json!(GAME_VERSION));
        manifest.insert("description".into(), json!(self.description));
        for list in ["contentTypes", "capabilities", "tags"] {
            manifest.entry(list).or_insert_with(|| json!([]));
        }
        let mut rules = Vec::new();
        let mut patches: Vec<Value> = Vec::new();
        for c in &self.changes {
            let mut op = Map::new();
            if c.op != Op::Set {
                op.insert("op".into(), json!(c.op.kind()));
            }
            op.insert("id".into(), json!(c.id));
            op.insert("path".into(), json!(c.field));
            op.insert("value".into(), c.value.json());
            if let Some(label) = value_type(&c.field, &c.value) {
                op.insert("valueType".into(), json!(label));
            }
            if c.reach == Reach::Isolate {
                // A patch on the node itself (the anchor is the field's own node).
                let target = json!({"selector": {"guid": c.node}, "operations": [Value::Object(op)]});
                let root = c.target.kind.root_type();
                if let Some(b) = patches.iter_mut().find(|b| b["rootType"] == root && b["rootId"] == c.target.name.as_str()) {
                    b["targets"].as_array_mut().unwrap().push(target);
                } else {
                    patches.push(json!({"rootType": root, "rootId": c.target.name, "targets": [target]}));
                }
                continue;
            }
            if !c.segs.is_empty() {
                op.insert("segments".into(), segments_json(&c.segs));
            }
            rules.push(Self::rule(&c.target, c.reach, Value::Object(op)));
        }
        for s in &self.seeds {
            let mut op = json!({"op": s.action.kind(), "id": s.id, "path": s.member, "value": {"seed": s.seed, "version": 1}});
            if !s.segs.is_empty() {
                op["segments"] = segments_json(&s.segs);
            }
            rules.push(Self::rule(&s.target, s.reach, op));
        }
        rules.extend(self.keep_rules.iter().cloned());
        let mut modifiers = Vec::new();
        if !rules.is_empty() {
            modifiers.push(json!({"rootType": "GameModel", "name": BUNDLE, "rules": rules, "enabled": true}));
        }
        modifiers.extend(self.keep_bundles.iter().cloned());
        patches.extend(self.keep_patches.iter().cloned());
        let mut out = json!({"manifest": manifest});
        if !patches.is_empty() {
            out["patches"] = Value::Array(patches);
        }
        if !modifiers.is_empty() {
            out["modifiers"] = Value::Array(modifiers);
        }
        out
    }

    /// Reads a package (plain, or wrapped as {"modPackage": ...}). What isn't this editor's own
    /// shape is kept to be written back unchanged.
    pub fn from_package(v: &Value) -> Option<Draft> {
        let pkg = if v.get("modPackage").is_some_and(Value::is_object) { &v["modPackage"] } else { v };
        let manifest = pkg.get("manifest")?.as_object()?;
        let mut d = Draft {
            id: manifest.get("id").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(new_id),
            name: manifest.get("name").and_then(Value::as_str).unwrap_or_default().to_owned(),
            description: manifest.get("description").and_then(Value::as_str).unwrap_or_default().to_owned(),
            version: manifest.get("version").and_then(|v| v.as_str().map(str::to_owned).or_else(|| v.as_u64().map(|n| n.to_string())))
                .and_then(|s| s.trim().parse().ok()).unwrap_or(1),
            ..Default::default()
        };
        d.keep_manifest = manifest.iter().filter(|(k, _)| !matches!(k.as_str(), "id" | "name" | "version" | "gameVersion" | "description"))
            .map(|(k, v)| (k.clone(), v.clone())).collect();
        for b in pkg.get("modifiers").and_then(Value::as_array).into_iter().flatten() {
            let ours = b.get("name").and_then(Value::as_str) == Some(BUNDLE)
                && b.get("rootType").and_then(Value::as_str).is_none_or(|t| t == "GameModel")
                && b.get("enabled").and_then(Value::as_bool) != Some(false);
            if !ours {
                d.keep_bundles.push(b.clone());
                continue;
            }
            for r in b.get("rules").and_then(Value::as_array).into_iter().flatten() {
                if !d.read_rule(r) {
                    d.keep_rules.push(r.clone());
                }
            }
        }
        for b in pkg.get("patches").and_then(Value::as_array).into_iter().flatten() {
            let kind = b.get("rootType").and_then(Value::as_str).and_then(Kind::from_root_type);
            let name = b.get("rootId").and_then(Value::as_str);
            let targets = b.get("targets").and_then(Value::as_array);
            let read = match (kind, name, targets) {
                (Some(kind), Some(name), Some(targets)) => targets.iter().map(|t| Self::read_patch(kind, name, t)).collect::<Option<Vec<_>>>(),
                _ => None,
            };
            match read {
                Some(changes) => d.changes.extend(changes),
                None => d.keep_patches.push(b.clone()),
            }
        }
        Some(d)
    }

    fn read_patch(kind: Kind, name: &str, t: &Value) -> Option<Change> {
        let sel = t.get("selector")?.as_object()?;
        if sel.keys().any(|k| k != "guid") || t.get("type").is_some_and(|v| !v.is_null()) {
            return None;
        }
        let node = sel.get("guid")?.as_str()?.to_owned();
        let ops = t.get("operations")?.as_array()?;
        let [op] = ops.as_slice() else { return None };
        let o = op.as_object()?;
        if o.keys().any(|k| !matches!(k.as_str(), "op" | "id" | "path" | "value" | "valueType")) {
            return None;
        }
        let field = o.get("path")?.as_str()?.to_owned();
        let value = match o.get("value")? {
            Value::Bool(b) => Amount::Bool(*b),
            v => Amount::Num(v.as_f64()?),
        };
        let base = match kind {
            Kind::Tower => name.split('-').next().unwrap_or(name).to_owned(),
            _ => name.to_owned(),
        };
        Some(Change {
            id: o.get("id").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(new_id),
            target: Target { kind, name: name.to_owned(), base, guid: String::new(), tiers: tiers_of_name(name) },
            key: format!("{node}:{field}"),
            field,
            node,
            segs: Vec::new(),
            op: Op::parse(o.get("op").and_then(Value::as_str))?,
            value,
            reach: Reach::Isolate,
        })
    }

    /// One of this editor's rules (a change or a seed change); false: not in its shape.
    fn read_rule(&mut self, r: &Value) -> bool {
        let Some(o) = r.as_object() else { return false };
        if o.keys().any(|k| !matches!(k.as_str(), "patch" | "target" | "authoredOnGuid" | "enabled" | "label" | "cascade")) {
            return false;
        }
        let Some(target) = o.get("target").and_then(Value::as_object) else { return false };
        let Some(kind) = Kind::parse(target.get("entityType").and_then(Value::as_str)) else { return false };
        let Some(filters) = target.get("filters").and_then(Value::as_object) else { return false };
        if target.keys().any(|k| k != "entityType" && k != "filters") {
            return false;
        }
        let guid = o.get("authoredOnGuid").and_then(Value::as_str).unwrap_or_default().to_owned();
        let name = o.get("label").and_then(Value::as_str).unwrap_or_default().to_owned();
        let all = o.get("cascade").and_then(Value::as_str) == Some("AllDescendants");
        let ids = filters.get("ids").and_then(Value::as_array).and_then(|a| match a.as_slice() {
            [Value::String(s)] => Some(s.clone()),
            _ => None,
        });
        let tiers = |key: &str| filters.get(key).and_then(Value::as_array).and_then(|a| {
            let v: Vec<i64> = a.iter().filter_map(Value::as_i64).collect();
            (v.len() == 3 && a.len() == 3).then(|| [v[0], v[1], v[2]])
        });
        let (target, reach) = match kind {
            Kind::Tower => {
                let Some(base) = ids else { return false };
                let (t, reach) = match (tiers("minTiers"), tiers("crosspathTiers"), filters.len()) {
                    (Some(t), None, 2) if all => (t, Reach::CascadeAll),
                    (None, Some(t), 2) if !all => (t, Reach::Direct),
                    _ => return false,
                };
                (Target { kind, name: if name.is_empty() { base.clone() } else { name }, base, guid, tiers: t }, reach)
            }
            Kind::Bloon => {
                if all && filters.len() == 1 {
                    let Some(base) = ids else { return false };
                    (Target { kind, name: if name.is_empty() { base.clone() } else { name }, base, guid, tiers: [0; 3] }, Reach::CascadeAll)
                } else if !all && filters.len() == 1 && filters.get("guids").and_then(Value::as_array).is_some_and(|g| g.len() == 1 && g[0].as_str() == Some(guid.as_str())) {
                    (Target { kind, name: name.clone(), base: name, guid, tiers: [0; 3] }, Reach::Direct)
                } else {
                    return false;
                }
            }
            _ => {
                let Some(id) = ids.filter(|_| !all && filters.len() == 1) else { return false };
                (Target { kind, name: id.clone(), base: id, guid, tiers: [0; 3] }, Reach::Direct)
            }
        };
        let Some(ops) = o.get("patch").and_then(|p| p.as_object()).filter(|p| p.keys().all(|k| k == "operations")).and_then(|p| p.get("operations")?.as_array()) else { return false };
        let [op] = ops.as_slice() else { return false };
        let Some(op) = op.as_object() else { return false };
        if op.keys().any(|k| !matches!(k.as_str(), "op" | "id" | "path" | "value" | "valueType" | "segments")) {
            return false;
        }
        let Some(segs) = segments_of(op.get("segments")) else { return false };
        let Some(path) = op.get("path").and_then(Value::as_str).map(str::to_owned) else { return false };
        let id = op.get("id").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(new_id);
        let kind_name = op.get("op").and_then(Value::as_str).unwrap_or("Set");
        let seed_action = match kind_name {
            "Add" => Some(SeedAction::Add),
            "Remove" => Some(SeedAction::Remove),
            "Retype" => Some(SeedAction::Retype),
            _ => None,
        };
        if let Some(action) = seed_action {
            let Some(v) = op.get("value").and_then(Value::as_object) else { return false };
            if v.get("version").and_then(Value::as_i64) != Some(1) || v.keys().any(|k| k != "seed" && k != "version") {
                return false;
            }
            let Some(seed) = v.get("seed").and_then(Value::as_str).map(str::to_owned) else { return false };
            self.seeds.push(SeedChange { id, target, segs, member: path, seed, action, reach });
            return true;
        }
        let Some(op_kind) = Op::parse(Some(kind_name)) else { return false };
        let value = match op.get("value") {
            Some(Value::Bool(b)) => Amount::Bool(*b),
            Some(v) => match v.as_f64() {
                Some(n) => Amount::Num(n),
                None => return false,
            },
            None => return false,
        };
        let node = segs.last().map(|s| s.1.clone()).unwrap_or_else(|| target.guid.clone());
        self.changes.push(Change { id, key: format!("{node}:{path}"), target, field: path, node, segs, op: op_kind, value, reach });
        true
    }

    /// The change made to a field of an entity (by catalog key), if any.
    pub fn change_for(&self, entity: &str, key: &str) -> Option<&Change> {
        self.changes.iter().find(|c| c.key == key && (c.target.name == entity || c.target.guid == entity))
    }
    /// Sets (replaces) the change of one field of one entity.
    pub fn set_change(&mut self, c: Change) {
        let same = |x: &Change| x.key == c.key && x.target.name == c.target.name;
        if let Some(at) = self.changes.iter().position(same) {
            self.changes[at] = c;
        } else {
            self.changes.push(c);
        }
    }
    pub fn remove_change(&mut self, entity: &str, key: &str) -> bool {
        let n = self.changes.len();
        self.changes.retain(|c| !(c.key == key && c.target.name == entity));
        n != self.changes.len()
    }
    /// Every change made on an entity (by its name).
    pub fn reset_entity(&mut self, entity: &str) {
        self.changes.retain(|c| c.target.name != entity);
        self.seeds.retain(|s| s.target.name != entity);
    }
    /// The seed change on a slot (by its trail and member) for one seed, if any.
    pub fn seed_for(&self, entity: &str, segs: &[(String, String)], seed: &str) -> Option<&SeedChange> {
        self.seeds.iter().find(|s| s.target.name == entity && s.segs == segs && s.seed == seed)
    }
    /// Toggles a seed on a slot: no change yet -> add it (or remove it when the slot has it;
    /// an emission seed replaces the slot's node); a change -> taken back. Returns the change now.
    pub fn toggle_seed(&mut self, target: &Target, segs: &[(String, String)], member: &str, seed: &str, present: bool, reach: Reach) -> Option<&SeedChange> {
        if let Some(at) = self.seeds.iter().position(|s| s.target.name == target.name && s.segs == segs && s.seed == seed) {
            self.seeds.remove(at);
            return None;
        }
        let action = if member == "emission" {
            // (One emission at a time: a new one replaces the last.)
            self.seeds.retain(|s| !(s.target.name == target.name && s.segs == segs && s.member == "emission"));
            if present { return None; }
            SeedAction::Retype
        } else if present {
            SeedAction::Remove
        } else {
            SeedAction::Add
        };
        self.seeds.push(SeedChange { id: new_id(), target: target.clone(), segs: segs.to_vec(), member: member.into(), seed: seed.into(), action, reach });
        self.seeds.last()
    }
    /// The entities with changes, in order of first change: (kind, base, name).
    pub fn edited(&self) -> Vec<(Kind, String, String)> {
        let mut out: Vec<(Kind, String, String)> = Vec::new();
        for t in self.changes.iter().map(|c| &c.target).chain(self.seeds.iter().map(|s| &s.target)) {
            if !out.iter().any(|(k, _, n)| *k == t.kind && *n == t.name) {
                out.push((t.kind, t.base.clone(), t.name.clone()));
            }
        }
        out
    }

    pub fn path(&self, root: &Path) -> PathBuf {
        created_dir(root).join(format!("{}.json", file_safe(&self.id)))
    }
    /// Writes <install>/mods_btd6_created/<id>.json (atomically).
    pub fn save(&self, root: &Path) -> std::io::Result<PathBuf> {
        let path = self.path(root);
        std::fs::create_dir_all(created_dir(root))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.package()).unwrap_or_default())?;
        std::fs::rename(&tmp, &path)?;
        Ok(path)
    }
    /// A package file (read_package), or None; why it couldn't be read goes to the log.
    pub fn load(path: &Path) -> Option<Draft> {
        Draft::read(path).map_err(|e| eprintln!("Mod Editor: {e}")).ok()
    }
    /// A package file as a draft, or a plain-words reason it can't be read.
    pub fn read(path: &Path) -> Result<Draft, String> {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let v = read_package(path).map_err(|e| format!("{name}: {e}"))?;
        Draft::from_package(&v).ok_or_else(|| format!("{name}: {NO_MANIFEST}"))
    }
}

/// The biggest package file read (as community_mods.rs's share codes): far over a real one.
pub const MAX_PACKAGE: u64 = 16 * 1024 * 1024;
pub const NO_MANIFEST: &str = "this isn't a BTD6 mod package (it has no \"manifest\" object)";

/// A package file's JSON: at most MAX_PACKAGE bytes (a byte order mark allowed), or a reason.
/// serde_json stops at 128 levels of nesting, so a deeply nested file is an error, not a crash.
pub fn read_package(path: &Path) -> Result<Value, String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| format!("can't be opened ({})", e.kind()))?;
    if file.metadata().is_ok_and(|m| m.len() > MAX_PACKAGE) {
        return Err(too_big());
    }
    let mut bytes = Vec::new();
    file.take(MAX_PACKAGE + 1).read_to_end(&mut bytes).map_err(|e| format!("can't be read ({})", e.kind()))?;
    if bytes.len() as u64 > MAX_PACKAGE {
        return Err(too_big());
    }
    parse_package(&bytes)
}

fn too_big() -> String {
    format!("the file is over {} MiB, far bigger than a mod package", MAX_PACKAGE / (1024 * 1024))
}

/// A package's JSON from bytes, with the reason in plain words when it isn't one.
pub fn parse_package(bytes: &[u8]) -> Result<Value, String> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Err("the file is empty".into());
    }
    serde_json::from_slice(bytes).map_err(|e| {
        let at = format!("line {}, column {}", e.line(), e.column());
        match e.classify() {
            serde_json::error::Category::Eof => format!("the file is cut short (it ends at {at})"),
            _ if e.to_string().starts_with("recursion limit exceeded") => format!("the file is nested too deeply (at {at})"),
            serde_json::error::Category::Io => format!("can't be read ({e})"),
            _ => format!("the file isn't valid JSON (at {at})"),
        }
    })
}

fn file_safe(id: &str) -> String {
    let s: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(64).collect();
    if s.is_empty() { "mod".into() } else { s }
}

/// A tower tier's tiers from its name (DartMonkey-201 -> [2, 0, 1]); none: [0, 0, 0].
pub fn tiers_of_name(name: &str) -> [i64; 3] {
    let Some((_, t)) = name.rsplit_once('-') else { return [0; 3] };
    let d: Vec<i64> = t.chars().filter_map(|c| c.to_digit(10).map(i64::from)).collect();
    if d.len() == 3 && t.len() == 3 { [d[0], d[1], d[2]] } else { [0; 3] }
}


pub fn is_created_source(source: &Path) -> bool {
    source.parent().and_then(Path::file_name).is_some_and(|n| n == CREATED)
}

/// What the last import made of a created mod (official_mods.py's report).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    /// The import is of this file as it is now.
    pub current: bool,
    pub imported: bool,
    /// [path, before, after]
    pub changes: Vec<(String, Value, Value)>,
    pub why: Vec<String>,
}

/// The import report's entry for a created mod's file (matched by file name in mods_btd6_created).
pub fn summary(mods_dir: &Path, source: &Path) -> Option<Summary> {
    let report: Value = serde_json::from_slice(&std::fs::read(mods_dir.join(".btd6_official_import.json")).ok()?).ok()?;
    if !is_created_source(source) {
        return None;
    }
    let name = source.file_name()?;
    let same = |s: &Value| s["source"].as_str().map(PathBuf::from).is_some_and(|p| p.file_name() == Some(name) && is_created_source(&p));
    let digest = std::fs::read(source).ok().map(|b| {
        use sha2::Digest;
        let h = sha2::Sha256::digest(&b);
        h.iter().map(|b| format!("{b:02x}")).collect::<String>()
    });
    let current = |s: &Value| digest.is_some() && s["sha256"].as_str() == digest.as_deref();
    if let Some(s) = report["imported"].as_array().into_iter().flatten().find(|s| same(s)) {
        let changes = s["changes"].as_array().into_iter().flatten().filter_map(|c| {
            let c = c.as_array()?;
            Some((c.first()?.as_str()?.to_owned(), c.get(1).cloned().unwrap_or(Value::Null), c.get(2).cloned().unwrap_or(Value::Null)))
        }).collect();
        return Some(Summary { current: current(s), imported: true, changes, why: Vec::new() });
    }
    let s = report["skipped"].as_array().into_iter().flatten().find(|s| same(s))?;
    let why = s["why"].as_array().into_iter().flatten().filter_map(|w| w.as_str().map(str::to_owned)).collect();
    Some(Summary { current: current(s), imported: false, changes: Vec::new(), why })
}

/// A compiled-data path made readable: /tower_tiers/DartMonkey/tiers/200/attacks/0/rate ->
/// "DartMonkey 200 · attacks 0 · rate".
pub fn describe_path(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let skip = |p: &&str| matches!(*p, "tower_tiers" | "towers" | "tiers" | "bloons");
    let shown: Vec<String> = parts.iter().filter(|p| !skip(p)).map(|p| p.replace("~1", "/").replace("~0", "~")).collect();
    shown.join(" \u{b7} ")
}
/// A value as the summary shows it (numbers trimmed).
pub fn show_value(v: &Value) -> String {
    match v {
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { format!("{}", (f * 1000.0).round() / 1000.0) }
        }
        Value::Bool(b) => if *b { "on".into() } else { "off".into() },
        Value::Null => "none".into(),
        Value::String(s) => s.clone(),
        Value::Array(a) => format!("{} items", a.len()),
        Value::Object(_) => "changed".into(),
    }
}

#[cfg(test)]
#[path = "mod_package_fuzz.rs"]
mod fuzz;

#[cfg(test)]
mod tests {
    use super::*;

    /// tools/tests/data/mod_editor_catalog.json: official_mods.py's catalog of the synthetic
    /// world its tests build (test_official_mods.py EditorTests writes and checks it).
    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tools/tests/data").join(name)
    }

    fn synthetic_draft() -> Draft {
        let dir = fixture("mod_editor_catalog");
        let fam = Family::load(&dir, "DartMonkey").expect("the synthetic catalog (python -I tools/tests/test_official_mods.py writes it)");
        let base = fam.tier_named("DartMonkey").unwrap();
        let t100 = fam.tier_named("DartMonkey-100").unwrap();
        let target = |t: &Tier| Target { kind: Kind::Tower, name: t.name.clone(), base: fam.id.clone(), guid: t.guid.clone(), tiers: t.tiers3() };
        let field = |t: &Tier, p: &str| t.fields.iter().find(|f| f.p == p).unwrap().clone();
        let mut d = Draft { id: "0123456789abcdef0123456789abcdef".into(), name: "Sharp Darts".into(), description: "More pierce.".into(), version: 1, ..Default::default() };
        let mut n = 0;
        let mut id = || { n += 1; format!("op{n}") };
        let pierce = field(base, "pierce");
        d.set_change(Change { id: id(), target: target(base), key: pierce.k.clone(), field: pierce.p.clone(), node: pierce.n.clone(), segs: pierce.s.clone(), op: Op::Add, value: Amount::Num(1.0), reach: Reach::CascadeAll });
        let rate = field(t100, "rate");
        d.set_change(Change { id: id(), target: target(t100), key: rate.k.clone(), field: rate.p.clone(), node: rate.n.clone(), segs: rate.s.clone(), op: Op::Mul, value: Amount::Num(0.5), reach: Reach::Direct });
        let range = field(base, "range");
        d.set_change(Change { id: id(), target: target(base), key: range.k.clone(), field: range.p.clone(), node: range.n.clone(), segs: range.s.clone(), op: Op::Set, value: Amount::Num(50.0), reach: Reach::Isolate });
        let flag = field(base, "isGlobalRange");
        d.set_change(Change { id: id(), target: target(base), key: flag.k.clone(), field: flag.p.clone(), node: flag.n.clone(), segs: flag.s.clone(), op: Op::Set, value: Amount::Bool(true), reach: Reach::Direct });
        let w = &base.weapons[0];
        let proj = w.projectile.clone().unwrap();
        d.toggle_seed(&target(base), &proj, "behaviors", "homing", w.has.contains(&"homing".to_owned()), Reach::CascadeAll);
        d.toggle_seed(&target(base), &w.seg, "emission", "emission.arc", false, Reach::Direct);
        for (i, s) in d.seeds.iter_mut().enumerate() {
            s.id = format!("seed{i}");
        }
        d
    }

    #[test]
    fn the_package_matches_the_shared_fixture_and_reads_back() {
        let d = synthetic_draft();
        let pkg = d.package();
        let golden = fixture("mod_editor_package.json");
        // RRBTD6_BLESS=1 rewrites it (test_official_mods.py imports it on the synthetic model).
        if std::env::var_os("RRBTD6_BLESS").is_some() {
            std::fs::write(&golden, serde_json::to_string_pretty(&pkg).unwrap() + "\n").unwrap();
        }
        let want: Value = serde_json::from_str(&std::fs::read_to_string(&golden).unwrap()).unwrap();
        assert_eq!(pkg, want, "the package changed: check it imports (test_official_mods.py), then RRBTD6_BLESS=1");
        // The editor's shapes, as CascadeAuthoring writes them.
        let rules = pkg["modifiers"][0]["rules"].as_array().unwrap();
        assert_eq!(rules[0]["target"]["filters"], json!({"ids": ["DartMonkey"], "minTiers": [0, 0, 0]}));
        assert_eq!(rules[0]["cascade"], "AllDescendants");
        assert_eq!(rules[0]["patch"]["operations"][0]["op"], "Inc");
        assert_eq!(rules[1]["target"]["filters"], json!({"ids": ["DartMonkey"], "crosspathTiers": [1, 0, 0]}));
        assert!(rules[1].get("cascade").is_none());
        assert!(rules[2]["patch"]["operations"][0].get("op").is_none(), "Set is the default: left out");
        assert_eq!(pkg["patches"][0]["targets"][0]["operations"][0]["path"], "range");
        // Read back: the same draft.
        let back = Draft::from_package(&pkg).unwrap();
        assert_eq!(back.changes.len(), d.changes.len());
        for a in &d.changes {
            let b = back.changes.iter().find(|b| b.key == a.key).unwrap();
            if a.reach == Reach::Isolate {
                assert_eq!((&a.key, &a.field, a.op, &a.value, &a.target.name), (&b.key, &b.field, b.op, &b.value, &b.target.name));
            } else {
                assert_eq!(a, b);
            }
        }
        assert_eq!(back.seeds, d.seeds);
        assert_eq!(back.package(), pkg);
        // Wrapped as BTD6 stores drafts, too.
        assert_eq!(Draft::from_package(&json!({"modPackage": pkg.clone(), "creationId": "x"})).unwrap().package(), pkg);
    }

    #[test]
    fn foreign_parts_of_a_package_are_kept() {
        let pkg = json!({"manifest": {"id": "abc", "name": "Theirs", "version": "3", "openSource": true, "icon": {"background": "x"}},
            "patches": [{"rootType": "TowerModel", "rootId": "DartMonkey", "targets": [{"type": "TowerModel", "selector": {"guid": "aa", "key": "k"}, "operations": [{"op": "Set", "path": "cost", "value": 5}]}]}],
            "modifiers": [{"name": "Other", "rules": [{"patch": {"operations": [{"op": "Logic", "path": "x"}]}}]},
                          {"rootType": "GameModel", "name": BUNDLE, "enabled": true, "rules": [
                              {"patch": {"operations": [{"op": "Mul", "id": "q", "path": "rate", "value": 2}]}, "target": {"entityType": "Tower", "filters": {"ids": ["DartMonkey"], "minTiers": [0, 0, 0]}},
                               "authoredOnGuid": "g", "cascade": "AllDescendants", "enabled": true, "label": "DartMonkey", "priority": 3}]}]});
        let d = Draft::from_package(&pkg).unwrap();
        assert_eq!((d.version, d.changes.len(), d.keep_rules.len(), d.keep_bundles.len(), d.keep_patches.len()), (3, 0, 1, 1, 1));
        let out = d.package();
        assert_eq!(out["manifest"]["openSource"], true);
        assert_eq!(out["manifest"]["icon"], json!({"background": "x"}));
        assert_eq!(out["patches"], pkg["patches"]);
        assert_eq!(out["modifiers"][0]["rules"][0], pkg["modifiers"][1]["rules"][0]);
        assert_eq!(out["modifiers"][1], pkg["modifiers"][0]);
    }

    #[test]
    fn rules_of_any_shape_are_kept_and_never_panic() {
        // A rule for a real target with an empty "patch" used to panic here and close the game.
        let tower = json!({"entityType": "Tower", "filters": {"ids": ["DartMonkey"], "minTiers": [0, 0, 0]}});
        let hero = json!({"entityType": "Hero", "filters": {"ids": ["Quincy"]}});
        let patches = [json!({}), json!({"operations": 3}), json!({"operations": []}), json!(null), json!({"operations": [null]}),
            json!({"operations": [{}]}), json!({"operations": [{"op": "Mul", "path": 5, "value": "x", "segments": "y"}]}),
            json!({"operations": [{"op": "Mul", "path": "rate", "value": 2}, {"op": "Add", "path": "rate", "value": 1}]})];
        let mut odd = vec![json!({}), json!(null), json!([]), json!("x"), json!({"patch": {}}), json!({"patch": {}, "target": 1})];
        for patch in patches {
            odd.push(json!({"patch": patch.clone(), "target": tower.clone(), "cascade": "AllDescendants", "label": "DartMonkey", "authoredOnGuid": "g"}));
            odd.push(json!({"patch": patch, "target": hero.clone()}));
        }
        for rule in odd {
            let pkg = json!({"manifest": {"id": "abc", "name": "Odd"}, "modifiers": [{"rootType": "GameModel", "name": BUNDLE, "rules": [rule.clone()]}]});
            let d = Draft::from_package(&pkg).unwrap_or_else(|| panic!("the package was turned away over {rule}"));
            assert!(d.changes.is_empty() && d.seeds.is_empty(), "{rule}");
            assert_eq!(d.keep_rules, vec![rule.clone()], "an unread rule is kept as it was");
            assert_eq!(d.package()["modifiers"][0]["rules"][0], rule);
        }
    }

    #[test]
    fn toggling_seeds_adds_removes_and_replaces_emissions() {
        let t = Target { kind: Kind::Tower, name: "DartMonkey".into(), base: "DartMonkey".into(), guid: "g".into(), tiers: [0; 3] };
        let segs = vec![("behaviors".to_owned(), "a".to_owned())];
        let mut d = Draft::new("x");
        assert_eq!(d.toggle_seed(&t, &segs, "behaviors", "homing", false, Reach::CascadeAll).unwrap().action, SeedAction::Add);
        assert!(d.toggle_seed(&t, &segs, "behaviors", "homing", false, Reach::CascadeAll).is_none());
        assert!(d.seeds.is_empty());
        assert_eq!(d.toggle_seed(&t, &segs, "behaviors", "homing", true, Reach::CascadeAll).unwrap().action, SeedAction::Remove);
        d.toggle_seed(&t, &segs, "emission", "emission.arc", false, Reach::Direct);
        d.toggle_seed(&t, &segs, "emission", "emission.random", false, Reach::Direct);
        let emissions: Vec<_> = d.seeds.iter().filter(|s| s.member == "emission").map(|s| (s.seed.as_str(), s.action)).collect();
        assert_eq!(emissions, vec![("emission.random", SeedAction::Retype)]);
    }

    #[test]
    fn flag_values_carry_the_games_value_type_label() {
        assert_eq!(value_type("bloonProperties", &Amount::Num(5.0)).as_deref(), Some("BloonProperties:Lead, White"));
        assert_eq!(value_type("bloonProperties", &Amount::Num(8.0)).as_deref(), Some("BloonProperties:Purple"));
        assert_eq!(value_type("bloonProperties", &Amount::Num(0.0)), None);
        assert_eq!(value_type("bloonProperties", &Amount::Num(16.0)), None);
        assert_eq!(value_type("speed", &Amount::Num(5.0)), None);
    }

    #[test]
    fn ops_fold_as_the_game_does_and_paths_read_well() {
        assert_eq!(Op::Add.apply(2.0, 1.0), 3.0);
        assert_eq!(Op::Mul.apply(0.95, 0.5), (0.95f32 * 0.5f32) as f64);
        assert_eq!(Op::Set.apply(9.0, 0.1), 0.1f32 as f64);
        assert_eq!(tiers_of_name("DartMonkey-201"), [2, 0, 1]);
        assert_eq!(tiers_of_name("Quincy"), [0, 0, 0]);
        assert_eq!(describe_path("/tower_tiers/DartMonkey/tiers/200/attacks/0/rate"), "DartMonkey \u{b7} 200 \u{b7} attacks \u{b7} 0 \u{b7} rate");
        assert_eq!(show_value(&json!(0.5)), "0.5");
        assert_eq!(show_value(&json!(3.0)), "3");
        assert_eq!(family_file("Dart Monkey"), "Dart_Monkey.json");
    }

    #[test]
    fn summaries_come_from_the_import_report() {
        let dir = std::env::temp_dir().join(format!("rrbtd6_mod_summary_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let created = dir.join(CREATED);
        std::fs::create_dir_all(&created).unwrap();
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        let src = created.join("abc.json");
        std::fs::write(&src, b"{}").unwrap();
        let sha = "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";
        std::fs::write(dir.join("mods/.btd6_official_import.json"), json!({
            "imported": [{"id": "btd6-abc", "source": src.to_string_lossy(), "sha256": sha, "changes": [["/towers/DartMonkey/cost", 200.0, 300.0]]}],
            "skipped": [{"source": created.join("bad.json").to_string_lossy(), "why": ["nope"], "sha256": "x"}]}).to_string()).unwrap();
        let s = summary(&dir.join("mods"), &src).unwrap();
        assert!(s.imported && s.current);
        assert_eq!(s.changes, vec![("/towers/DartMonkey/cost".to_owned(), json!(200.0), json!(300.0))]);
        let s = summary(&dir.join("mods"), &created.join("bad.json")).unwrap();
        assert_eq!((s.imported, s.current, s.why), (false, false, vec!["nope".to_owned()]));
        assert!(summary(&dir.join("mods"), &dir.join("elsewhere/abc.json")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
