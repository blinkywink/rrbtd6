//! Unpacking a downloaded mod zip (the online catalogue's, mod_catalog.rs) without trusting it.
//!
//! The caller checks the zip's size and SHA-256 against the catalogue first; this then refuses,
//! before anything is written:
//! - entry names outside `<folder>/`: absolute paths, drive letters, backslashes, `..` or `.`
//!   segments, empty segments, control or other unusual characters, names Windows treats
//!   specially (CON, NUL, COM1..., a trailing dot or space), over-long names;
//! - symbolic links and any other entry that isn't a plain file or folder (devices, pipes);
//!   encrypted entries;
//! - two entries that would land on the same file on a case-insensitive disk (Windows, macOS),
//!   or a file that is also used as a folder;
//! - more than `Limits::files` entries, a file over its own cap (`Limits::per_file`, smaller for
//!   mod.json and pictures), or more than `Limits::total` bytes in all.
//!
//! The sizes a zip declares can lie, so the bytes really written are counted as well: a file is
//! read through a cap one byte over its limit and stops the unpack once it passes it (a zip bomb
//! costs at most the limit). Files are created new in a folder made empty for this unpack
//! (`create_new`: an existing file or link at that name is an error, never followed). The caller
//! renames the finished folder into place, so a failed unpack leaves the installed mods as they
//! were.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::Path;

/// What one mod zip may unpack to.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Entries in the zip, folders included.
    pub files: usize,
    /// All files together: the unpack fails once they reach this.
    pub total: u64,
    /// Any one file (mod.json and pictures have their own, smaller caps).
    pub per_file: u64,
    /// mod.json.
    pub manifest: u64,
    /// Each .png.
    pub picture: u64,
}

/// Longest entry name, and longest single segment of one.
const MAX_NAME: usize = 255;
const MAX_SEGMENT: usize = 64;

/// Device names Windows reserves in any folder and with any extension (CON, nul.json, COM1.png).
fn windows_device(segment: &str) -> bool {
    let stem = segment.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit())
}

/// One plain path segment: letters, digits, `._- `, not `.`/`..`, not ending in a dot or a space,
/// not starting with a space, not a Windows device name.
fn segment_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_SEGMENT && s != "." && s != ".." && !s.ends_with('.') && !s.ends_with(' ') && !s.starts_with(' ')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._- ".contains(&b)) && !windows_device(s)
}

/// A zip entry name inside `<folder>/` that is safe to create on every system. A folder entry
/// ends in `/`; `<folder>/` itself is allowed (as a folder).
pub fn entry_name_ok(name: &str, folder: &str) -> bool {
    if name.len() > MAX_NAME || name.contains('\\') || name.contains(':') || name.starts_with('/') {
        return false;
    }
    let Some(rest) = name.strip_prefix(folder).and_then(|r| r.strip_prefix('/')) else { return false };
    if !segment_ok(folder) {
        return false;
    }
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    rest.is_empty() || rest.split('/').all(segment_ok)
}

/// The entry's path inside the folder, without `<folder>/` and a trailing `/`.
fn inner<'a>(name: &'a str, folder: &str) -> &'a str {
    let rest = &name[folder.len() + 1..];
    rest.strip_suffix('/').unwrap_or(rest)
}

/// A plain file or folder by its Unix mode (when the zip records one): no link, device or pipe.
fn plain_kind(mode: Option<u32>) -> bool {
    mode.is_none_or(|m| matches!(m & 0o170000, 0 | 0o100000 | 0o040000))
}

fn cap_for(path: &str, limits: &Limits) -> u64 {
    let cap = if path == "mod.json" {
        limits.manifest
    } else if path.to_ascii_lowercase().ends_with(".png") {
        limits.picture
    } else {
        limits.per_file
    };
    cap.min(limits.per_file)
}

fn unreadable() -> String {
    "The mod's zip can't be read".to_owned()
}

/// Checks every entry of `bytes` (a zip whose files all sit under `<folder>/`) against `limits`,
/// then unpacks them into `stage`, which must not exist yet (it is created here). `too_big` is the
/// message for a size limit. On an error, `stage` may hold part of the mod: the caller removes it.
pub fn unpack(bytes: &[u8], folder: &str, stage: &Path, limits: &Limits, too_big: &str) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| unreadable())?;
    if zip.len() > limits.files {
        return Err("The mod's zip has too many files".into());
    }
    // 1. Names, kinds and declared sizes, before anything is written.
    let mut files = HashSet::new();
    let mut folders = HashSet::new();
    let mut declared = 0u64;
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(|_| unreadable())?;
        let name = f.name().to_owned();
        if !entry_name_ok(&name, folder) {
            return Err(format!("The mod's zip has a file outside its folder: {}", name.escape_debug()));
        }
        if f.is_symlink() || !plain_kind(f.unix_mode()) {
            return Err(format!("The mod's zip has a link or special file: {name}"));
        }
        if f.encrypted() {
            return Err(format!("The mod's zip has an encrypted file: {name}"));
        }
        let path = inner(&name, folder).to_ascii_lowercase();
        // Every folder above an entry, so a file can't also be a folder.
        let mut at = 0;
        while let Some(slash) = path[at..].find('/') {
            folders.insert(path[..at + slash].to_owned());
            at += slash + 1;
        }
        if f.is_dir() || path.is_empty() {
            if !path.is_empty() {
                folders.insert(path);
            }
            continue;
        }
        if f.size() > cap_for(&path, limits) {
            return Err(too_big.into());
        }
        declared = declared.saturating_add(f.size());
        if declared >= limits.total {
            return Err(too_big.into());
        }
        if !files.insert(path.clone()) {
            return Err(format!("The mod's zip has the same file twice: {name}"));
        }
    }
    if let Some(clash) = files.iter().find(|f| folders.contains(*f)) {
        return Err(format!("The mod's zip has a file and a folder both named {clash}"));
    }
    // 2. Unpack, counting what is really written.
    std::fs::create_dir(stage).map_err(|e| format!("Couldn't make a folder for the mod: {}", e.kind()))?;
    let mut written = 0u64;
    let mut buf = vec![0u8; 64 * 1024];
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|_| unreadable())?;
        let rest = inner(f.name(), folder).to_owned();
        if f.is_dir() || rest.is_empty() {
            if !rest.is_empty() {
                std::fs::create_dir_all(stage.join(&rest)).map_err(|e| e.to_string())?;
            }
            continue;
        }
        let out = stage.join(&rest);
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let cap = cap_for(&rest.to_ascii_lowercase(), limits);
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&out).map_err(|e| format!("Couldn't unpack {rest}: {}", e.kind()))?;
        let mut this = 0u64;
        loop {
            let n = f.read(&mut buf).map_err(|_| "The mod's zip can't be unpacked".to_owned())?;
            if n == 0 {
                break;
            }
            this += n as u64;
            written += n as u64;
            if this > cap || written >= limits.total {
                return Err(too_big.into());
            }
            file.write_all(&buf[..n]).map_err(|e| format!("Couldn't unpack {rest}: {}", e.kind()))?;
        }
    }
    Ok(())
}

/// No link on the way from `base` to `base/<rel>`: every part of the path that already exists
/// is a real folder (or, for the last part, a real file). A co-op room's file is written only
/// where this holds, so a link the player (or anything else) left in a mod folder is never
/// followed out of it.
pub fn no_links_below(base: &Path, rel: &str) -> bool {
    if std::fs::symlink_metadata(base).is_ok_and(|m| m.file_type().is_symlink()) {
        return false;
    }
    let mut at = base.to_path_buf();
    for part in rel.split('/') {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => return false,
            Ok(_) => {}
            Err(_) => return true,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const LIMITS: Limits = Limits { files: 16, total: 64 * 1024, per_file: 32 * 1024, manifest: 4 * 1024, picture: 8 * 1024 };
    const BIG: &str = "too big";

    fn opts() -> zip::write::SimpleFileOptions {
        zip::write::SimpleFileOptions::default()
    }
    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in files {
            if name.ends_with('/') {
                w.add_directory(*name, opts()).unwrap();
            } else {
                w.start_file(*name, opts()).unwrap();
                w.write_all(data).unwrap();
            }
        }
        w.finish().unwrap().into_inner()
    }
    /// A fresh parent folder; the stage is `<it>/stage` (not created).
    fn place(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("rrbtd6-unpack-{name}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    /// Every file under `dir`, relative, sorted.
    fn listing(dir: &Path) -> Vec<String> {
        fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(base, &p, out);
                } else {
                    out.push(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let mut out = Vec::new();
        walk(dir, dir, &mut out);
        out.sort();
        out
    }
    /// Unpacks into a fresh place; returns the result and every file that ended up anywhere in
    /// that place (nothing may land outside `stage`).
    fn run(bytes: &[u8]) -> (Result<(), String>, Vec<String>) {
        let at = place("run");
        let r = unpack(bytes, "demo", &at.join("stage"), &LIMITS, BIG);
        let files = listing(&at);
        let _ = std::fs::remove_dir_all(&at);
        (r, files)
    }

    #[test]
    fn a_plain_mod_unpacks() {
        let z = zip_of(&[("demo/", b""), ("demo/mod.json", b"{}"), ("demo/assets/", b""), ("demo/assets/robot/mesh.bin", b"abc"), ("demo/icon.png", b"png")]);
        let (r, files) = run(&z);
        r.unwrap();
        assert_eq!(files, ["stage/assets/robot/mesh.bin", "stage/icon.png", "stage/mod.json"]);
    }

    #[test]
    fn names_that_leave_the_folder_or_trouble_a_system_are_refused() {
        for ok in ["demo/", "demo/mod.json", "demo/a b/c-d_e.f.png", "demo/assets/COM10.png", "demo/x/"] {
            assert!(entry_name_ok(ok, "demo"), "{ok}");
        }
        let long = format!("demo/{}", "a".repeat(MAX_SEGMENT + 1));
        let longer = format!("demo/{}", ["a"; 200].join("/"));
        for bad in ["mod.json", "demo", "other/mod.json", "demox/mod.json", "/demo/x", "demo/../x", "demo/a/../../x", "demo/./x", "demo/a\\b",
            "demo/C:x", "C:/demo/x", "demo//x", "demo/x.", "demo/x ", "demo/ x", "demo/CON", "demo/nul.json", "demo/a/LPT1.png", "demo/aux/x",
            "demo/\u{0}", "demo/a\nb", "demo/caf\u{e9}", "demo/a*b", "demo/a?b", "demo/a|b", "demo/a<b", "demo/a\"b", long.as_str(), longer.as_str()] {
            assert!(!entry_name_ok(bad, "demo"), "{bad:?}");
        }
        assert!(!entry_name_ok("../x/mod.json", ".."), "the folder itself must be plain");
    }

    #[test]
    fn crafted_paths_write_nothing() {
        for bad in ["demo/../evil.txt", "../evil.txt", "/etc/evil", "demo/a/../../evil", "demo\\..\\evil", "C:\\evil", "demo/CON", "other/x"] {
            let z = zip_of(&[("demo/mod.json", b"{}"), (bad, b"x")]);
            let (r, files) = run(&z);
            assert!(r.unwrap_err().contains("outside"), "{bad}");
            assert!(files.is_empty(), "{bad}: {files:?}");
        }
    }

    #[test]
    fn links_and_special_files_are_refused() {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        w.start_file("demo/mod.json", opts()).unwrap();
        w.write_all(b"{}").unwrap();
        w.add_symlink("demo/link", "/etc/passwd", opts()).unwrap();
        let z = w.finish().unwrap().into_inner();
        let (r, files) = run(&z);
        assert!(r.unwrap_err().contains("link"));
        assert!(files.is_empty());
        // A link to a folder, then a file "through" it.
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        w.add_symlink("demo/up", "..", opts()).unwrap();
        w.start_file("demo/up/evil", opts()).unwrap();
        let z = w.finish().unwrap().into_inner();
        assert!(run(&z).0.is_err());
        // Devices, pipes and sockets by their recorded Unix mode.
        assert!(plain_kind(Some(0o100644)) && plain_kind(Some(0o040755)) && plain_kind(None));
        for special in [0o120777, 0o010644, 0o020644, 0o060644, 0o140755] {
            assert!(!plain_kind(Some(special)), "{special:o}");
        }
    }

    #[test]
    fn duplicates_and_file_folder_clashes_are_refused() {
        for set in [
            vec![("demo/a.json", &b"1"[..]), ("demo/A.JSON", b"2")],
            vec![("demo/x", b"1"), ("demo/x/y", b"2")],
            vec![("demo/x/y", b"1"), ("demo/X", b"2")],
            vec![("demo/x/", b""), ("demo/x", b"2")],
        ] {
            let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, data) in &set {
                if name.ends_with('/') {
                    w.add_directory(*name, opts()).unwrap();
                } else {
                    w.start_file(*name, opts()).unwrap();
                    w.write_all(data).unwrap();
                }
            }
            let z = w.finish().unwrap().into_inner();
            let (r, files) = run(&z);
            assert!(r.is_err(), "{set:?}");
            assert!(files.is_empty(), "{set:?}: {files:?}");
        }
    }

    #[test]
    fn too_many_files_or_bytes_are_refused() {
        let names: Vec<String> = (0..=LIMITS.files).map(|i| format!("demo/f{i}")).collect();
        let many: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
        assert!(run(&zip_of(&many)).0.unwrap_err().contains("too many"));
        let fits: Vec<(&str, &[u8])> = names[..LIMITS.files].iter().map(|n| (n.as_str(), &b"x"[..])).collect();
        run(&zip_of(&fits)).0.unwrap();

        let file = vec![7u8; LIMITS.per_file as usize];
        run(&zip_of(&[("demo/a.bin", &file)])).0.unwrap();
        let over = vec![7u8; LIMITS.per_file as usize + 1];
        assert_eq!(run(&zip_of(&[("demo/a.bin", &over)])).0.unwrap_err(), BIG);
        // Two files each under the per-file cap, together at the total.
        let half = vec![7u8; (LIMITS.total / 2) as usize];
        assert_eq!(run(&zip_of(&[("demo/a.bin", &half), ("demo/b.bin", &half)])).0.unwrap_err(), BIG);
        // mod.json and pictures have their own caps.
        let manifest = vec![b' '; LIMITS.manifest as usize + 1];
        assert_eq!(run(&zip_of(&[("demo/mod.json", &manifest)])).0.unwrap_err(), BIG);
        let picture = vec![0u8; LIMITS.picture as usize + 1];
        assert_eq!(run(&zip_of(&[("demo/gallery/Shot.PNG", &picture)])).0.unwrap_err(), BIG);
        run(&zip_of(&[("demo/gallery/shot.bin", &picture)])).0.unwrap();
    }

    /// Rewrites every recorded uncompressed size (local headers and central directory) to `to`.
    fn lie_about_sizes(zip: &mut [u8], to: u32) {
        let mut i = 0;
        while i + 4 <= zip.len() {
            match &zip[i..i + 4] {
                [0x50, 0x4b, 0x03, 0x04] => zip[i + 22..i + 26].copy_from_slice(&to.to_le_bytes()),
                [0x50, 0x4b, 0x01, 0x02] => zip[i + 24..i + 28].copy_from_slice(&to.to_le_bytes()),
                _ => {}
            }
            i += 1;
        }
    }

    #[test]
    fn a_zip_bomb_stops_at_the_limit() {
        // 64 MiB of zeros compresses to a few dozen KiB.
        let zeros = vec![0u8; 64 * 1024 * 1024];
        let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        w.start_file("demo/bomb.bin", deflated).unwrap();
        w.write_all(&zeros).unwrap();
        let honest = w.finish().unwrap().into_inner();
        assert!(honest.len() < 512 * 1024);
        let (r, files) = run(&honest);
        assert_eq!(r.unwrap_err(), BIG, "declared size refused before unpacking");
        assert!(files.is_empty());
        // The same zip claiming the file is 10 bytes: refused while unpacking, at most the cap written.
        let mut liar = honest.clone();
        lie_about_sizes(&mut liar, 10);
        let at = place("bomb");
        let r = unpack(&liar, "demo", &at.join("stage"), &LIMITS, BIG);
        assert!(r.is_err());
        let size = std::fs::metadata(at.join("stage/bomb.bin")).map_or(0, |m| m.len());
        assert!(size <= LIMITS.per_file, "{size}");
        let _ = std::fs::remove_dir_all(&at);
    }

    #[test]
    fn an_existing_stage_or_file_is_never_reused() {
        let at = place("exists");
        std::fs::create_dir(at.join("stage")).unwrap();
        assert!(unpack(&zip_of(&[("demo/mod.json", b"{}")]), "demo", &at.join("stage"), &LIMITS, BIG).is_err());
        let _ = std::fs::remove_dir_all(&at);
    }

    #[cfg(unix)]
    #[test]
    fn links_in_the_way_are_seen() {
        let at = place("links");
        std::fs::create_dir_all(at.join("mod/assets/a")).unwrap();
        assert!(no_links_below(&at.join("mod"), "assets/a/b.png"));
        assert!(no_links_below(&at.join("mod"), "missing/x/y.png"));
        std::os::unix::fs::symlink(at.join("mod/assets"), at.join("mod/art")).unwrap();
        assert!(!no_links_below(&at.join("mod"), "art/a/b.png"));
        std::os::unix::fs::symlink("/etc/hostname", at.join("mod/assets/a/c.png")).unwrap();
        assert!(!no_links_below(&at.join("mod"), "assets/a/c.png"));
        std::os::unix::fs::symlink(at.join("mod"), at.join("linked")).unwrap();
        assert!(!no_links_below(&at.join("linked"), "assets/a/b.png"));
        let _ = std::fs::remove_dir_all(&at);
    }

    /// A small deterministic generator (no new dependency for fuzz-style tests).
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
    }

    /// Thousands of damaged zips (bytes flipped, cut short, spliced, names garbled): never a
    /// panic or a hang, and never a file outside the stage folder.
    #[test]
    fn damaged_zips_fail_cleanly() {
        let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in [("demo/mod.json", &b"{\"id\":\"demo\"}"[..]), ("demo/assets/a/b.bin", &[1u8; 3000][..]), ("demo/icon.png", b"\x89PNG")] {
            w.start_file(name, deflated).unwrap();
            w.write_all(data).unwrap();
        }
        let good = w.finish().unwrap().into_inner();
        run(&good).0.unwrap();
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        let root = place("fuzz");
        let base = root.join("in");
        std::fs::create_dir(&base).unwrap();
        for round in 0..3000 {
            let mut z = good.clone();
            match round % 5 {
                0 => {
                    for _ in 0..1 + rng.below(8) {
                        let i = rng.below(z.len());
                        z[i] ^= 1 << rng.below(8);
                    }
                }
                1 => z.truncate(rng.below(good.len())),
                2 => {
                    let at = rng.below(z.len());
                    let len = rng.below(64);
                    let junk: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
                    z.splice(at..at, junk);
                }
                3 => {
                    // Garble a byte of a file name to a byte that matters to paths.
                    let names: Vec<usize> = z.windows(5).enumerate().filter(|(_, w)| w == b"demo/").map(|(i, _)| i).collect();
                    let i = names[rng.below(names.len())] + rng.below(12);
                    if i < z.len() {
                        z[i] = *[b'.', b'/', b'\\', b':', 0, b'C'].get(rng.below(6)).unwrap();
                    }
                }
                _ => {
                    let size = rng.next() as u32;
                    lie_about_sizes(&mut z, size);
                }
            }
            let stage = base.join(format!("s{round}"));
            let _ = unpack(&z, "demo", &stage, &LIMITS, BIG);
            for f in listing(&root) {
                assert!(f.starts_with(&format!("in/s{round}/")), "round {round}: {f} is outside the stage folder");
            }
            let _ = std::fs::remove_dir_all(&stage);
        }
        assert!(listing(&root).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
