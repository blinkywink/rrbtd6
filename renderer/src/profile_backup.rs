//! Profile backups (DEVIATIONS.md): copies of the local profile's files in a dated folder under
//! Documents\RustTD6 Backups, and restoring one (the current state is backed up first). Local
//! only; nothing is uploaded.
use std::path::{Path, PathBuf};

/// The files a backup holds: the profile, each tower's Monkey XP and the settings.
pub(crate) const FILES: [&str; 3] = ["local-profile.json", "tower-xp.json", "settings.json"];

/// One backup folder, with what its profile says (for the list).
#[derive(Clone, Debug)]
pub(crate) struct Backup {
    pub dir: PathBuf,
    /// The folder's name: its local date and time ("2026-11-30 22.41.05").
    pub label: String,
    pub name: String,
    pub rank: u32,
}

/// Documents\RustTD6 Backups (RRBTD6_BACKUP_DIR instead, for tests).
pub(crate) fn folder() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("RRBTD6_BACKUP_DIR") {
        return Some(PathBuf::from(dir));
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    Some(PathBuf::from(home).join("Documents").join("RustTD6 Backups"))
}

/// The computer's local date and time, as a folder name that sorts by time.
fn stamp() -> String {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime { year: u16, month: u16, dow: u16, day: u16, hour: u16, minute: u16, second: u16, ms: u16 }
        unsafe extern "system" { fn GetLocalTime(t: *mut SystemTime); }
        let mut t = SystemTime { year: 0, month: 0, dow: 0, day: 0, hour: 0, minute: 0, second: 0, ms: 0 };
        unsafe { GetLocalTime(&mut t) };
        format!("{:04}-{:02}-{:02} {:02}.{:02}.{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second)
    }
    #[cfg(unix)]
    {
        #[repr(C)]
        struct Tm { sec: i32, min: i32, hour: i32, mday: i32, mon: i32, year: i32, wday: i32, yday: i32, isdst: i32, gmtoff: i64, zone: *const i8 }
        unsafe extern "C" { fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm; }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let mut tm = Tm { sec: 0, min: 0, hour: 0, mday: 0, mon: 0, year: 0, wday: 0, yday: 0, isdst: 0, gmtoff: 0, zone: std::ptr::null() };
        unsafe { localtime_r(&now, &mut tm) };
        format!("{:04}-{:02}-{:02} {:02}.{:02}.{:02}", tm.year + 1900, tm.mon + 1, tm.mday, tm.hour, tm.min, tm.sec)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        format!("{s}")
    }
}

/// Copies the profile files in `root` into a new dated folder in `into`; returns it.
pub(crate) fn backup_files(root: &Path, into: &Path) -> std::io::Result<PathBuf> {
    if !root.join(FILES[0]).is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no local profile yet"));
    }
    let base = stamp();
    let mut dir = into.join(&base);
    let mut n = 2;
    while dir.exists() {
        dir = into.join(format!("{base} ({n})"));
        n += 1;
    }
    std::fs::create_dir_all(&dir)?;
    for file in FILES {
        let source = root.join(file);
        if source.is_file() {
            std::fs::copy(&source, dir.join(file))?;
        }
    }
    Ok(dir)
}

/// The backups in `from`, newest first (folders holding a readable local-profile.json).
pub(crate) fn list(from: &Path) -> Vec<Backup> {
    let mut out: Vec<Backup> = std::fs::read_dir(from).into_iter().flatten().flatten().filter_map(|e| {
        let dir = e.path();
        let profile: crate::local_profile::Profile = serde_json::from_slice(&std::fs::read(dir.join(FILES[0])).ok()?).ok()?;
        Some(Backup { label: e.file_name().to_string_lossy().into_owned(), name: profile.name, rank: profile.rank.max(1), dir })
    }).collect();
    // Dated names sort by time; a "(2)" made in the same second comes after its first.
    out.sort_by(|a, b| b.label.cmp(&a.label));
    out
}

/// Puts a backup's files in `root`: the others copied, then the profile through local_profile
/// (checked to parse first; the replaced one is kept as local-profile.backup.json). A backup made without
/// tower XP had none, so the current tower-xp.json goes; settings stay unless the backup has some.
pub(crate) fn restore_files(root: &Path, backup: &Path) -> Result<crate::local_profile::Profile, String> {
    let bytes = std::fs::read(backup.join(FILES[0])).map_err(|_| "That backup has no profile.".to_owned())?;
    let profile: crate::local_profile::Profile = serde_json::from_slice(&bytes).map_err(|_| "That backup's profile can't be read.".to_owned())?;
    let fail = |_| "Could not write the restored profile.".to_owned();
    for file in &FILES[1..] {
        let source = backup.join(file);
        if source.is_file() {
            let tmp = root.join(format!("{file}.restore"));
            std::fs::copy(&source, &tmp).map_err(fail)?;
            std::fs::rename(&tmp, root.join(file)).map_err(fail)?;
        } else if *file == "tower-xp.json" {
            let _ = std::fs::remove_file(root.join(file));
        }
    }
    crate::local_profile::write(root, &profile).map_err(fail)?;
    Ok(profile)
}

/// Backup: the current state into Documents\RustTD6 Backups. Returns the new folder.
pub(crate) fn backup(root: &Path) -> Result<PathBuf, String> {
    let into = folder().ok_or("Couldn't find your Documents folder.")?;
    crate::local_profile::save_current(root).map_err(|_| "Could not save the profile before backing it up.".to_owned())?;
    backup_files(root, &into).map_err(|e| format!("Backup failed ({e})."))
}

/// Restore: backs up the current state first, then loads `chosen`. Returns the automatic backup.
pub(crate) fn restore(root: &Path, chosen: &Path) -> Result<PathBuf, String> {
    let saved = backup(root)?;
    restore_files(root, chosen)?;
    crate::local_profile::reload(root);
    crate::tower_xp::reload(root);
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rrbtd6-backup-{name}-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    #[test]
    fn backup_then_restore_brings_every_file_back() {
        let (root, into) = (temp("root"), temp("into"));
        std::fs::write(root.join("local-profile.json"), r#"{"name":"Saved","rank":12,"wins":4}"#).unwrap();
        std::fs::write(root.join("tower-xp.json"), r#"{"DartMonkey":1500.0}"#).unwrap();
        std::fs::write(root.join("settings.json"), r#"{"volume":0.5}"#).unwrap();
        let first = backup_files(&root, &into).unwrap();
        // Same second: a second folder, not an overwrite.
        let second = backup_files(&root, &into).unwrap();
        assert_ne!(first, second);
        let listed = list(&into);
        assert_eq!(listed.len(), 2);
        assert_eq!((listed[0].name.as_str(), listed[0].rank), ("Saved", 12));
        assert_eq!(listed[0].dir, second, "newest first");
        // Play on, then restore the first.
        std::fs::write(root.join("local-profile.json"), r#"{"name":"Changed","rank":30}"#).unwrap();
        std::fs::write(root.join("tower-xp.json"), r#"{"DartMonkey":9.0}"#).unwrap();
        std::fs::write(root.join("settings.json"), r#"{"volume":1.0}"#).unwrap();
        let profile = restore_files(&root, &first).unwrap();
        assert_eq!((profile.name.as_str(), profile.rank, profile.wins), ("Saved", 12, 4));
        let written: crate::local_profile::Profile = serde_json::from_slice(&std::fs::read(root.join("local-profile.json")).unwrap()).unwrap();
        assert_eq!((written.name.as_str(), written.rank, written.wins), ("Saved", 12, 4));
        assert!(root.join("local-profile.backup.json").is_file(), "the replaced profile is kept");
        assert_eq!(std::fs::read_to_string(root.join("tower-xp.json")).unwrap(), r#"{"DartMonkey":1500.0}"#);
        assert_eq!(std::fs::read_to_string(root.join("settings.json")).unwrap(), r#"{"volume":0.5}"#);
        // A broken backup changes nothing.
        std::fs::write(second.join("local-profile.json"), "broken").unwrap();
        assert!(restore_files(&root, &second).is_err());
        assert_eq!(std::fs::read_to_string(root.join("settings.json")).unwrap(), r#"{"volume":0.5}"#);
        assert_eq!(list(&into).len(), 1, "unreadable backups aren't listed");
        std::fs::remove_dir_all(root).unwrap();
        std::fs::remove_dir_all(into).unwrap();
    }
    #[test]
    fn nothing_to_back_up_without_a_profile() {
        let (root, into) = (temp("empty"), temp("empty-into"));
        assert!(backup_files(&root, &into).is_err());
        assert!(list(&into).is_empty());
        std::fs::remove_dir_all(root).unwrap();
        std::fs::remove_dir_all(into).unwrap();
    }
}
