//! Property and fuzz-style tests of reading BTD6 Mod Maker packages (mod_package.rs): malformed,
//! cut short, huge or deeply nested files give a plain error and never a panic or a hang; any JSON
//! that reads as a package writes back the same after one round trip; an editor rule with a field
//! this editor doesn't read is kept exactly as it was, never taken apart. No new dependency: a
//! small seeded generator, so a failure names the seed that reproduces it.

use super::*;
use std::time::{Duration, Instant};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// The keys a package, its bundles, rules, targets and operations use, plus strangers.
const KEYS: [&str; 34] = ["manifest", "modPackage", "id", "name", "version", "description", "gameVersion", "modifiers", "patches", "rules",
    "rootType", "rootId", "enabled", "target", "entityType", "filters", "ids", "minTiers", "crosspathTiers", "guids", "cascade", "label",
    "authoredOnGuid", "patch", "operations", "op", "path", "value", "segments", "member", "guid", "selector", "targets", "seed"];
const WORDS: [&str; 20] = ["Tower", "Bloon", "Hero", "GameModel", BUNDLE, "AllDescendants", "Set", "Inc", "Mul", "Add", "Remove", "Retype",
    "DartMonkey", "DartMonkey-200", "TowerModel", "BloonModel", "rate", "", "\u{0}\u{202e}", "1"];

/// Numbers that tend to break things: signs, zero, extremes, fractions.
fn number(r: &mut Rng) -> Value {
    match r.below(8) {
        0 => json!(0),
        1 => json!(-0.0),
        2 => json!(f64::MAX),
        3 => json!(f64::MIN_POSITIVE),
        4 => json!(u64::MAX),
        5 => json!(i64::MIN),
        6 => json!(r.below(4)),
        _ => json!((r.next() as f64) / 7.0 - 1e18),
    }
}

/// A random value shaped a little like a package (its keys and words), `depth` levels at most.
fn value(r: &mut Rng, depth: usize) -> Value {
    let leaf = depth == 0 || r.chance(3);
    match r.below(if leaf { 4 } else { 6 }) {
        0 => Value::Null,
        1 => Value::Bool(r.chance(2)),
        2 => number(r),
        3 => Value::String(r.pick(&WORDS).to_string()),
        4 => Value::Array((0..r.below(4)).map(|_| value(r, depth - 1)).collect()),
        _ => Value::Object((0..r.below(5)).map(|_| (r.pick(&KEYS).to_string(), value(r, depth - 1))).collect()),
    }
}

/// A rule in this editor's own shape (what read_rule takes apart), with random values.
fn editor_rule(r: &mut Rng) -> Value {
    let (target, cascade) = match r.below(4) {
        0 => (json!({"entityType": "Tower", "filters": {"ids": ["DartMonkey"], "minTiers": [r.below(6), 0, r.below(6)]}}), Some("AllDescendants")),
        1 => (json!({"entityType": "Tower", "filters": {"ids": ["DartMonkey"], "crosspathTiers": [0, r.below(6), 0]}}), None),
        2 => (json!({"entityType": "Bloon", "filters": {"ids": ["Red"]}}), Some("AllDescendants")),
        _ => (json!({"entityType": "Power", "filters": {"ids": ["MonkeyBoost"]}}), None),
    };
    let op = match r.below(3) {
        0 => json!({"op": *r.pick(&["Inc", "Mul", "Set"]), "id": format!("op{}", r.below(1000)), "path": "rate", "value": number(r)}),
        1 => json!({"id": "b", "path": "isGlobalRange", "value": r.chance(2), "segments": [{"member": "attacks", "guid": "g1"}]}),
        _ => json!({"op": *r.pick(&["Add", "Remove", "Retype"]), "id": "s", "path": "behaviors", "value": {"seed": "homing", "version": 1}}),
    };
    let mut rule = json!({"patch": {"operations": [op]}, "target": target, "authoredOnGuid": "g", "enabled": true, "label": "L"});
    if let Some(c) = cascade {
        rule["cascade"] = json!(c);
    }
    rule
}

fn package_with(rules: Vec<Value>) -> Value {
    json!({"manifest": {"id": "abc", "name": "Fuzz"}, "modifiers": [{"rootType": "GameModel", "name": BUNDLE, "rules": rules}]})
}

/// A fresh file under the system temp folder.
fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let path = std::env::temp_dir().join(format!("rrbtd6-modpkg-{name}-{}-{}.json", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&path, bytes).unwrap();
    path
}

fn read_bytes(bytes: &[u8]) -> Result<Draft, String> {
    let path = temp_file("read", bytes);
    let r = Draft::read(&path);
    let _ = std::fs::remove_file(&path);
    r
}

/// Reading any value never panics; one that reads as a package writes back the same after one
/// round trip (read, write, read, write: the two writes are equal).
fn round_trip_settles(v: &Value) -> Result<(), String> {
    let Some(d) = Draft::from_package(v) else { return Ok(()) };
    let once = d.package();
    let again = Draft::from_package(&once).ok_or("its own package didn't read back")?.package();
    let twice = Draft::from_package(&again).ok_or("its own package didn't read back twice")?.package();
    if again != twice {
        return Err(format!("the package changed on a second round trip:\n{again}\n{twice}"));
    }
    Ok(())
}

#[test]
fn bad_files_give_a_plain_reason() {
    let ok = serde_json::to_vec(&package_with(vec![])).unwrap();
    assert!(read_bytes(&ok).is_ok());
    let mut bom = b"\xEF\xBB\xBF".to_vec();
    bom.extend_from_slice(&ok);
    assert!(read_bytes(&bom).is_ok(), "a byte order mark (Notepad) is fine");
    for (bytes, says) in [
        (&b""[..], "empty"),
        (b"  \n\t", "empty"),
        (b"{\"manifest\": {\"id\": \"a\"", "cut short"),
        (b"not json", "isn't valid JSON"),
        (b"{\"manifest\": {}} trailing", "isn't valid JSON"),
        (b"\xff\xfe{\x00}\x00", "isn't valid JSON"),
        (b"[]", "no \"manifest\""),
        (b"{\"manifest\": 3}", "no \"manifest\""),
        (b"{\"modPackage\": {\"manifest\": []}}", "no \"manifest\""),
        (b"{\"manifest\": {\"version\": 1e999}}", "isn't valid JSON"),
    ] {
        let e = read_bytes(bytes).err().unwrap_or_else(|| panic!("{:?} was read", String::from_utf8_lossy(bytes)));
        assert!(e.contains(says), "{:?}: {e}", String::from_utf8_lossy(bytes));
        assert!(e.starts_with("rrbtd6-modpkg-"), "the reason names the file: {e}");
    }
    let missing = std::env::temp_dir().join("rrbtd6-modpkg-no-such-file.json");
    assert!(Draft::read(&missing).unwrap_err().contains("can't be opened"));
    assert!(Draft::load(&missing).is_none());
}

#[test]
fn every_cut_of_a_real_package_fails_cleanly() {
    let mut r = Rng(7);
    let pkg = package_with((0..20).map(|_| editor_rule(&mut r)).collect());
    let bytes = serde_json::to_vec_pretty(&pkg).unwrap();
    assert!(read_bytes(&bytes).is_ok());
    for cut in 0..bytes.len() {
        // (Only the whole file is a package; a cut that is still valid JSON can't happen here.)
        let e = parse_package(&bytes[..cut]).unwrap_err();
        assert!(e.contains("cut short") || e.contains("empty") || e.contains("isn't valid JSON"), "cut at {cut}: {e}");
    }
}

#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    for depth in [129, 10_000, 1_000_000] {
        let text = format!("{{\"manifest\": {{}}, \"x\": {}{}}}", "[".repeat(depth), "]".repeat(depth));
        let e = parse_package(text.as_bytes()).unwrap_err();
        assert!(e.contains("nested too deeply"), "{depth}: {e}");
        let objects = format!("{}{}", "{\"a\":".repeat(depth), "}".repeat(depth));
        assert!(parse_package(objects.as_bytes()).unwrap_err().contains("nested too deeply"));
    }
    // Just under the limit, inside a rule: read, kept as a foreign rule, written back the same.
    let deep = (0..100).fold(json!(1), |v, _| json!([v]));
    let rule = json!({"patch": {"operations": [{"op": "Set", "path": "rate", "value": deep}]}, "target": {"entityType": "Tower", "filters": {"ids": ["DartMonkey"], "minTiers": [0, 0, 0]}}});
    let d = read_bytes(&serde_json::to_vec(&package_with(vec![rule.clone()])).unwrap()).unwrap();
    assert_eq!(d.keep_rules, vec![rule.clone()]);
    assert_eq!(d.package()["modifiers"][0]["rules"][0], rule);
}

#[test]
fn huge_files_are_refused_before_they_are_read() {
    let path = temp_file("huge", b"");
    std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(MAX_PACKAGE + 1).unwrap();
    let started = Instant::now();
    assert!(Draft::read(&path).unwrap_err().contains("MiB"));
    assert!(started.elapsed() < Duration::from_secs(1), "refused by its size, not read");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_big_package_reads_in_time() {
    // About 12 MiB: tens of thousands of rules, long strings, a long array.
    let mut r = Rng(11);
    let mut rules: Vec<Value> = (0..40_000).map(|_| editor_rule(&mut r)).collect();
    rules.push(json!({"label": "x".repeat(2 * 1024 * 1024)}));
    rules.push(json!({"patch": {"operations": vec![json!(1); 200_000]}}));
    let bytes = serde_json::to_vec(&package_with(rules)).unwrap();
    assert!((bytes.len() as u64) < MAX_PACKAGE);
    let started = Instant::now();
    let d = read_bytes(&bytes).unwrap();
    let pkg = d.package();
    assert!(started.elapsed() < Duration::from_secs(60), "{:?}", started.elapsed());
    assert_eq!(pkg["modifiers"][0]["rules"].as_array().unwrap().len(), 40_002);
}

/// Random package-like JSON (thousands of values, a seed each): reading never panics, and what
/// reads settles after one round trip.
#[test]
fn random_packages_never_panic_and_settle() {
    for seed in 1..=4000u64 {
        let mut r = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let mut v = value(&mut r, 6);
        // Most of them with a real manifest, so the deeper parts are read too.
        if r.chance(4) {
            v = json!({"manifest": {"id": "abc", "name": "x", "version": value(&mut r, 1)}, "modifiers": [{"name": BUNDLE, "rules": [value(&mut r, 5), editor_rule(&mut r)]}],
                "patches": [{"rootType": *r.pick(&["TowerModel", "BloonModel", "x"]), "rootId": "DartMonkey-200", "targets": [value(&mut r, 4)]}]});
        } else if let Value::Object(m) = &mut v {
            m.insert("manifest".into(), value(&mut r, 2));
        }
        if let Err(e) = round_trip_settles(&v) {
            panic!("seed {seed}: {e}\ninput: {v}");
        }
        // And as text, cut or damaged: a plain error or a draft, nothing else.
        let mut text = serde_json::to_vec(&v).unwrap();
        if !text.is_empty() {
            let i = r.below(text.len());
            text[i] = *r.pick(b"{}[]\",:0\\");
            text.truncate(text.len() - r.below(text.len().min(4)));
        }
        let _ = parse_package(&text).map(|v| Draft::from_package(&v).map(|d| d.package()));
    }
}

/// Every rule in the editor's shape reads back as the same values; the same rule with one field
/// this editor doesn't read anywhere in it is kept exactly as it was.
#[test]
fn editor_rules_read_back_and_unknown_fields_keep_the_rule_whole() {
    let places: [&[&str]; 4] = [&[], &["target"], &["patch"], &["patch", "operations", "0"]];
    for seed in 1..=2000u64 {
        let mut r = Rng(seed.wrapping_mul(0xd1b5_4a32_d192_ed03) | 1);
        let rule = editor_rule(&mut r);
        let d = Draft::from_package(&package_with(vec![rule.clone()])).unwrap();
        assert!(d.keep_rules.is_empty(), "seed {seed}: the editor's own rule wasn't read: {rule}");
        assert_eq!(d.changes.len() + d.seeds.len(), 1);
        let back = d.package()["modifiers"][0]["rules"][0].clone();
        let (was, now) = (&rule["patch"]["operations"][0]["value"], &back["patch"]["operations"][0]["value"]);
        // (Numbers are written as the game's editor writes them, as doubles: compared as numbers.)
        assert!(was == now || was.as_f64().is_some_and(|w| now.as_f64() == Some(w)), "seed {seed}: {was} read back as {now}");
        assert_eq!(back["target"], rule["target"], "seed {seed}");
        assert_eq!(Draft::from_package(&d.package()).unwrap().package(), d.package(), "seed {seed}");

        let mut odd = rule.clone();
        let mut at = &mut odd;
        for step in *r.pick(&places) {
            at = match step.parse::<usize>() {
                Ok(i) => &mut at[i],
                Err(_) => &mut at[*step],
            };
        }
        at.as_object_mut().unwrap().insert(format!("unknownField{}", r.below(100)), value(&mut r, 2));
        let d = Draft::from_package(&package_with(vec![odd.clone()])).unwrap();
        assert!(d.changes.is_empty() && d.seeds.is_empty(), "seed {seed}: a rule with a field we don't read was taken apart: {odd}");
        assert_eq!(d.keep_rules, vec![odd.clone()]);
        assert_eq!(d.package()["modifiers"][0]["rules"][0], odd, "seed {seed}: kept as it was");
    }
}
