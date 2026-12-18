//! Monkey XP per tower (Btd6Player's tower XP): what each game earns (`Game::xp_towers`), moved
//! here at every round end as InGame.RoundEnd -> DrainXpAndCheckLevelUp -> Btd6Player.DrainXP
//! does, kept beside the local profile in tower-xp.json.
use std::{collections::BTreeMap, path::Path, sync::{Mutex, OnceLock}};

static XP: OnceLock<Mutex<BTreeMap<String, f64>>> = OnceLock::new();

/// A tower XP file's contents; None when it is missing or damaged. An entry that isn't a number
/// (a `null`, which is how a total that was not finite got written) is dropped, not the whole file.
fn read(path: &Path) -> Option<BTreeMap<String, f64>> {
    parse(&std::fs::read(path).ok()?)
}
fn parse(bytes: &[u8]) -> Option<BTreeMap<String, f64>> {
    let saved: BTreeMap<String, serde_json::Value> = serde_json::from_slice(bytes).ok()?;
    Some(saved.into_iter().filter_map(|(id, x)| Some((id, x.as_f64().filter(|x| x.is_finite())?))).collect())
}

/// tower-xp.json; if it is damaged, the one from before the last round (tower-xp.backup.json),
/// then a round's totals that were written but never put in place (tower-xp.tmp). The damaged
/// file is kept as tower-xp.damaged.json, as the next round end replaces it.
fn load(root: &Path) -> BTreeMap<String, f64> {
    let main = root.join("tower-xp.json");
    if let Some(xp) = read(&main) {
        return xp;
    }
    let recovered = ["tower-xp.backup.json", "tower-xp.tmp"].into_iter().find_map(|file| read(&root.join(file)));
    if main.exists() {
        let kept = std::fs::copy(&main, root.join("tower-xp.damaged.json")).is_ok();
        eprintln!("tower-xp.json is damaged; {}.{}", if recovered.is_some() { "using the totals from before it" } else { "tower XP starts again" }, if kept { " The damaged file is kept as tower-xp.damaged.json." } else { "" });
    }
    recovered.unwrap_or_default()
}

/// Writes the totals through a temporary file (an interrupted write keeps the old one), keeping
/// the last readable file as tower-xp.backup.json.
fn save(root: &Path, xp: &BTreeMap<String, f64>) -> std::io::Result<()> {
    use std::io::Write;
    let (file, tmp) = (root.join("tower-xp.json"), root.join("tower-xp.tmp"));
    let bytes = serde_json::to_vec_pretty(xp)?;
    let saved = (|| {
        {
            let mut output = std::fs::File::create(&tmp)?;
            output.write_all(&bytes)?;
            output.sync_all()?;
        }
        // (Through its own temporary file: a disk that fills up mid-copy keeps the old backup.)
        if let Ok(old) = std::fs::read(&file)
            && parse(&old).is_some()
        {
            crate::save_file::write(&root.join("tower-xp.backup.json"), &old)?;
        }
        std::fs::rename(&tmp, &file)
    })();
    if saved.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    saved
}

fn state(root: &Path) -> &'static Mutex<BTreeMap<String, f64>> {
    XP.get_or_init(|| Mutex::new(load(root)))
}

/// Reads tower-xp.json again (a restored profile backup).
pub fn reload(root: &Path) {
    if let Some(xp) = XP.get() {
        *xp.lock().unwrap() = load(root);
    }
}

/// Btd6Player.GetTowerXP: tower `id`'s Monkey XP.
pub fn get(root: &Path, id: &str) -> f64 {
    state(root).lock().unwrap().get(id).copied().unwrap_or(0.0)
}

/// Btd6Player.DrainXP's tower part: each tower's earned XP added to its total (the game keeps
/// them as doubles), then the game's tally emptied. The account part (the player's rank XP) is
/// the profile's.
pub fn drain(root: &Path, game: &mut crate::game::Game) {
    game.xp_account = 0.0;
    if game.xp_towers.is_empty() {
        return;
    }
    let snapshot = {
        let mut xp = state(root).lock().unwrap();
        // (Only finite amounts: one that isn't would make the total unreadable when saved.)
        for (id, x) in game.xp_towers.drain(..).filter(|(_, x)| x.is_finite()) {
            *xp.entry(id).or_insert(0.0) += x as f64;
        }
        xp.clone()
    };
    let root = root.to_path_buf();
    std::thread::spawn(move || {
        let _ = save(&root, &snapshot);
    });
}

/// LocalizationManager.FormatFloat(x, "N0") in English: whole, rounded half away from zero,
/// with thousands separators.
pub fn format_n0(x: f64) -> String {
    let v = x.abs().round() as u64;
    let digits = v.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if x < 0.0 && v > 0 { format!("-{out}") } else { out }
}

#[cfg(test)]
mod tests {
    use super::{load, read, save};
    use std::collections::BTreeMap;

    fn folder(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("rrbtd6-tower-xp-{name}-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        root
    }

    #[test]
    fn a_full_disk_keeps_the_totals_and_their_backup() {
        let root = folder("full");
        let one = BTreeMap::from([("DartMonkey".to_owned(), 10.0)]);
        let two = BTreeMap::from([("DartMonkey".to_owned(), 20.0)]);
        save(&root, &one).unwrap();
        save(&root, &two).unwrap();
        for (file, round) in [("tower-xp.tmp", 30.0), ("tower-xp.backup.json.tmp", 40.0)] {
            if !crate::save_file::tests::full_disk(&root.join(file)) {
                return;
            }
            assert!(save(&root, &BTreeMap::from([("DartMonkey".to_owned(), round)])).is_err(), "{file}");
            assert_eq!(read(&root.join("tower-xp.json")), Some(two.clone()), "{file}");
            assert_eq!(read(&root.join("tower-xp.backup.json")), Some(one.clone()), "{file}");
            assert!(!root.join("tower-xp.tmp").exists(), "{file}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_damaged_file_falls_back_to_the_totals_before_it() {
        let root = folder("backup");
        let first = BTreeMap::from([("DartMonkey".to_owned(), 1500.0)]);
        let second = BTreeMap::from([("DartMonkey".to_owned(), 1800.0)]);
        save(&root, &first).unwrap();
        save(&root, &second).unwrap();
        assert_eq!(load(&root), second);
        std::fs::write(root.join("tower-xp.json"), b"{\"DartMonkey\": 18").unwrap();
        assert_eq!(load(&root), first);
        assert_eq!(std::fs::read(root.join("tower-xp.damaged.json")).unwrap(), b"{\"DartMonkey\": 18");
        // Saving over the damaged file leaves the good backup alone.
        save(&root, &first).unwrap();
        assert_eq!(read(&root.join("tower-xp.backup.json")), Some(first.clone()));
        // Nothing readable at all: tower XP starts again, without a panic.
        for file in ["tower-xp.json", "tower-xp.backup.json"] {
            std::fs::write(root.join(file), b"[").unwrap();
        }
        assert!(load(&root).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn one_bad_entry_does_not_lose_the_rest() {
        let root = folder("entries");
        std::fs::write(root.join("tower-xp.json"), r#"{"DartMonkey":1500.0,"BombShooter":null,"IceMonkey":"lots","Druid":2}"#).unwrap();
        assert_eq!(load(&root), BTreeMap::from([("DartMonkey".to_owned(), 1500.0), ("Druid".to_owned(), 2.0)]));
        for text in ["null", "7", "[]", "\"x\"", ""] {
            std::fs::write(root.join("tower-xp.json"), text).unwrap();
            assert!(load(&root).is_empty(), "{text}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn n0_groups_and_rounds() {
        assert_eq!(super::format_n0(0.0), "0");
        assert_eq!(super::format_n0(526.3158), "526");
        assert_eq!(super::format_n0(1973.6842), "1,974");
        assert_eq!(super::format_n0(2.5), "3");
        assert_eq!(super::format_n0(1234567.0), "1,234,567");
    }
}
