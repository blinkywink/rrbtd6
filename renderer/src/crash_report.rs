//! Crash reports. The panic hook writes `logs/crash-<seconds>.txt` beside the game's log: the
//! version, the OS, the graphics card (when the window got that far), the error, the backtrace
//! and the log's last lines. Nothing leaves the computer: on the next start the launcher shows a
//! notice with the folder and a GitHub issue link that holds only the version, the OS and the
//! first backtrace lines (launcher/src/crash_notice.rs, which reads the format written here).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The log lines a report keeps.
pub const LOG_LINES: usize = 200;
/// Reports kept in the folder; older ones are deleted when a new one is written.
const KEEP: usize = 10;
/// At most this much of the log's end is read for its last lines.
const TAIL_BYTES: u64 = 256 << 10;

static GPU: OnceLock<String> = OnceLock::new();

/// Where game.log is and crash reports go: the launcher passes its `logs` folder in
/// RRBTD6_LOG_DIR; without the launcher, `logs` beside the data folder.
pub fn log_dir(root: &Path) -> PathBuf {
    match std::env::var_os("RRBTD6_LOG_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => root.parent().unwrap_or(root).join("logs"),
    }
}

/// Once the window exists (on the main thread): the graphics card and driver, for a later report.
pub fn note_gpu() {
    use macroquad::miniquad;
    let gl = unsafe { macroquad::prelude::get_internal_gl() };
    if gl.quad_context.info().backend != miniquad::Backend::OpenGl {
        let _ = GPU.set(format!("{:?}", gl.quad_context.info().backend));
        return;
    }
    let read = |name: u32| {
        // SAFETY: the GL context is current on this thread; glGetString returns a static string or null.
        let p = unsafe { miniquad::gl::glGetString(name) };
        if p.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(p.cast()) }.to_string_lossy().trim().to_owned() }
    };
    // GL_RENDERER, GL_VENDOR, GL_VERSION.
    let _ = GPU.set(gpu_line(&read(0x1F01), &read(0x1F00), &read(0x1F02)));
}

fn gpu_line(renderer: &str, vendor: &str, version: &str) -> String {
    let mut line = if renderer.is_empty() { "unknown".to_owned() } else { renderer.to_owned() };
    if !vendor.is_empty() && !renderer.contains(vendor) {
        line.push_str(&format!(" ({vendor})"));
    }
    if !version.is_empty() {
        line.push_str(&format!(", OpenGL {version}"));
    }
    line
}

/// The OS as a report names it ("windows x86_64", on Linux with its release name).
pub fn os_line() -> String {
    let mut line = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    #[cfg(target_os = "linux")]
    if let Some(name) = std::fs::read_to_string("/etc/os-release").ok().and_then(|t| {
        t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_owned()))
    }) {
        line.push_str(&format!(" ({name})"));
    }
    line
}

/// The panic hook's part: writes the report and returns where (None when no folder took it).
pub fn save(root: &Path, info: &std::panic::PanicHookInfo) -> Option<PathBuf> {
    let thread = std::thread::current().name().unwrap_or("unnamed").to_owned();
    let dir = log_dir(root);
    let log = tail(&dir.join("game.log"), LOG_LINES);
    let text = report(&Report {
        version: env!("RRBTD6_VERSION"),
        os: &os_line(),
        gpu: GPU.get().map(String::as_str),
        thread: &thread,
        error: &info.to_string(),
        backtrace: &std::backtrace::Backtrace::force_capture().to_string(),
        log: log.as_deref(),
    });
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // (Without the player's name, home folder, addresses or tokens: coop/src/redact.rs.)
    write(&dir, seconds, &rrbtd6_coop::redact::redact(&text)).ok()
}

pub struct Report<'a> {
    pub version: &'a str,
    pub os: &'a str,
    pub gpu: Option<&'a str>,
    pub thread: &'a str,
    pub error: &'a str,
    pub backtrace: &'a str,
    /// The log's last lines; None: no log (started without the launcher).
    pub log: Option<&'a [String]>,
}

/// A report's text. The launcher reads the `version:` and `os:` lines and the lines under
/// `backtrace:`, so those keep their names.
pub fn report(r: &Report) -> String {
    let mut text = String::from("RustTD6 crash report. It stays on this computer unless you send it.\n\n");
    text.push_str(&format!("version: {}\nos: {}\ngpu: {}\nthread: {}\n\nerror:\n{}\n\nbacktrace:\n", r.version, r.os, r.gpu.unwrap_or("not known yet"), r.thread, r.error.trim()));
    for line in r.backtrace.lines() {
        text.push_str(line);
        text.push('\n');
    }
    match r.log {
        Some(lines) => {
            text.push_str(&format!("\nlast {} log lines:\n", lines.len()));
            for line in lines {
                text.push_str(line);
                text.push('\n');
            }
        }
        None => text.push_str("\nlog: none (started without the launcher, so the log went to the console)\n"),
    }
    text
}

/// The last `n` lines of a log (None: no log). Reads only the file's end.
pub fn tail(path: &Path, n: usize) -> Option<Vec<String>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut lines: Vec<&str> = text.lines().collect();
    // A cut first line is only part of one.
    if start > 0 && !lines.is_empty() {
        lines.remove(0);
    }
    let from = lines.len().saturating_sub(n);
    Some(lines[from..].iter().map(|l| l.to_string()).collect())
}

/// Writes `crash-<seconds>.txt` (another name when that one exists) and keeps the newest `KEEP`.
pub fn write(dir: &Path, seconds: u64, text: &str) -> std::io::Result<PathBuf> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let mut n = 0;
    let (path, mut file) = loop {
        let name = if n == 0 { format!("crash-{seconds:010}.txt") } else { format!("crash-{seconds:010}-{n}.txt") };
        let path = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => break (path, f),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            Err(e) => return Err(e),
        }
    };
    file.write_all(text.as_bytes())?;
    drop(file);
    let mut reports: Vec<((u64, u32), PathBuf)> = std::fs::read_dir(dir)?
        .flatten()
        .filter_map(|e| Some((order(e.file_name().to_str()?)?, e.path())))
        .collect();
    reports.sort();
    for (_, old) in reports.iter().take(reports.len().saturating_sub(KEEP)) {
        let _ = std::fs::remove_file(old);
    }
    Ok(path)
}

/// A report's place in time from its name: crash-<seconds>.txt, then crash-<seconds>-<n>.txt.
/// (The launcher reads them in the same order.)
fn order(name: &str) -> Option<(u64, u32)> {
    let stem = name.strip_prefix("crash-")?.strip_suffix(".txt")?;
    let (seconds, n) = stem.split_once('-').unwrap_or((stem, "0"));
    Some((seconds.parse().ok()?, n.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rrbtd6-crash-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_report_has_every_part() {
        let log = vec!["loading maps".to_owned(), "map ready".to_owned()];
        let text = report(&Report {
            version: "0.870",
            os: "windows x86_64",
            gpu: Some("NVIDIA GeForce RTX 3060, OpenGL 4.6"),
            thread: "main",
            error: "panicked at renderer/src/hud.rs:10:5:\nboom",
            backtrace: "   0: std::backtrace::Backtrace::force_capture\n   1: btd6_game::hud::Hud::draw\n             at ./renderer/src/hud.rs:10:5",
            log: Some(&log),
        });
        for part in ["version: 0.870\n", "os: windows x86_64\n", "gpu: NVIDIA GeForce RTX 3060, OpenGL 4.6\n", "thread: main\n", "error:\npanicked at", "backtrace:\n   0: std::backtrace", "btd6_game::hud::Hud::draw", "last 2 log lines:\nloading maps\nmap ready\n"] {
            assert!(text.contains(part), "{part:?} missing from\n{text}");
        }
        let text = report(&Report { version: "1", os: "linux", gpu: None, thread: "sim", error: "e", backtrace: "", log: None });
        assert!(text.contains("gpu: not known yet") && text.contains("log: none"), "{text}");
    }

    #[test]
    fn the_gpu_line_names_card_vendor_and_driver() {
        assert_eq!(gpu_line("AMD Radeon RX 6600", "ATI Technologies Inc.", "4.6.0 Compatibility Profile 23.11"), "AMD Radeon RX 6600 (ATI Technologies Inc.), OpenGL 4.6.0 Compatibility Profile 23.11");
        assert_eq!(gpu_line("Intel(R) UHD Graphics 620", "Intel", "4.5.0"), "Intel(R) UHD Graphics 620, OpenGL 4.5.0");
        assert_eq!(gpu_line("", "", ""), "unknown");
    }

    #[test]
    fn tail_keeps_the_last_lines_of_a_big_log() {
        let dir = temp("tail");
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("game.log");
        assert_eq!(tail(&log, 200), None);
        std::fs::write(&log, "").unwrap();
        assert_eq!(tail(&log, 200), Some(vec![]));
        std::fs::write(&log, "a\nb\r\nc").unwrap();
        assert_eq!(tail(&log, 2), Some(vec!["b".into(), "c".into()]));
        // 1 MB of numbered lines: only the end is read, and the last 200 come back whole.
        let text: String = (0..60_000).map(|i| format!("line {i}\n")).collect();
        std::fs::write(&log, text).unwrap();
        let lines = tail(&log, LOG_LINES).unwrap();
        assert_eq!(lines.len(), 200);
        assert_eq!(lines[0], "line 59800");
        assert_eq!(lines[199], "line 59999");
        // A log with fewer whole lines than asked in its last 256 KiB (one huge line) loses the cut one.
        std::fs::write(&log, format!("{}\nend\n", "x".repeat(1 << 20))).unwrap();
        assert_eq!(tail(&log, 200), Some(vec!["end".into()]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reports_get_their_own_names_and_only_the_newest_stay() {
        let dir = temp("write").join("logs");
        let first = write(&dir, 1_700_000_000, "one").unwrap();
        let second = write(&dir, 1_700_000_000, "two").unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "one");
        assert_eq!(second.file_name().unwrap(), "crash-1700000000-1.txt");
        std::fs::write(dir.join("game.log"), "log").unwrap();
        for s in 0..15 {
            write(&dir, 1_800_000_000 + s, "x").unwrap();
        }
        let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names.len(), KEEP + 1, "{names:?}");
        assert_eq!(names[0], "crash-1800000005.txt");
        assert!(names.contains(&"game.log".to_owned()));
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn the_log_folder_comes_from_the_launcher_or_sits_beside_the_data() {
        // (Only this test sets the variable.)
        let root = Path::new("/games/RustTD6/local_extracted");
        unsafe { std::env::remove_var("RRBTD6_LOG_DIR") };
        assert_eq!(log_dir(root), Path::new("/games/RustTD6/logs"));
        unsafe { std::env::set_var("RRBTD6_LOG_DIR", "/elsewhere/logs") };
        assert_eq!(log_dir(root), Path::new("/elsewhere/logs"));
        unsafe { std::env::remove_var("RRBTD6_LOG_DIR") };
    }
}
