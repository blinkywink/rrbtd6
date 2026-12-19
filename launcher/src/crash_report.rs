//! The launcher's own crash report: a panic writes `logs/crash-<seconds>.txt` in the install
//! folder, in the game's report format (renderer/src/crash_report.rs: `version:`, `os:`, `gpu:`,
//! `backtrace:`, the log's last lines), so the next start offers it the same way
//! (crash_notice.rs). The log is setup.log; the launcher draws nothing on the graphics card, so the
//! `gpu:` line says so. Everything goes through redact.rs, as setup.log does: no name, home folder,
//! address or token. Only once the install folder is known (`set_install`, when setup.log opens):
//! before that a panic writes nothing, rather than a `logs` folder in Downloads.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The log's last lines kept in a report.
pub const LOG_LINES: usize = 200;
/// Reports kept (the newest), game's and launcher's together.
const KEEP: usize = 10;
/// Only the end of a big log is read.
const TAIL_BYTES: u64 = 256 << 10;

static INSTALL: OnceLock<PathBuf> = OnceLock::new();

/// Where reports go from now on: this install's `logs` folder.
pub fn set_install(dir: &Path) {
    let _ = INSTALL.set(dir.to_path_buf());
}

/// The panic hook: the report, then the default message (to the console, when there is one).
pub fn install_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(dir) = INSTALL.get() {
            let _ = save(dir, &info.to_string());
        }
        default_hook(info);
    }));
}

/// Writes a report for `error` into `install`'s logs folder.
pub fn save(install: &Path, error: &str) -> std::io::Result<PathBuf> {
    let log = tail(&install.join("setup.log"), LOG_LINES);
    let text = report(&Report {
        version: crate::APP_VERSION.trim(),
        os: &os_line(),
        thread: std::thread::current().name().unwrap_or("unnamed"),
        error,
        backtrace: &std::backtrace::Backtrace::force_capture().to_string(),
        log: log.as_deref(),
    });
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    write(&crate::crash_notice::dir(install), seconds, &crate::redact::redact(&text))
}

pub struct Report<'a> {
    pub version: &'a str,
    pub os: &'a str,
    pub thread: &'a str,
    pub error: &'a str,
    pub backtrace: &'a str,
    pub log: Option<&'a [String]>,
}

/// The first line that tells a launcher report from the game's (crash_notice.rs reads it).
pub const FIRST_LINE: &str = "RustTD6 launcher crash report. It stays on this computer unless you send it.";

pub fn report(r: &Report) -> String {
    let mut text = format!("{FIRST_LINE}\n\n");
    text.push_str(&format!(
        "version: {}\nos: {}\ngpu: not used by the launcher\nthread: {}\n\nerror:\n{}\n\nbacktrace:\n",
        r.version,
        r.os,
        r.thread,
        r.error.trim()
    ));
    for line in r.backtrace.lines() {
        text.push_str(line);
        text.push('\n');
    }
    match r.log {
        Some(lines) => {
            text.push_str(&format!("\nlast {} log lines (setup.log):\n", lines.len()));
            for line in lines {
                text.push_str(line);
                text.push('\n');
            }
        }
        None => text.push_str("\nlog: none (setup.log couldn't be read)\n"),
    }
    text
}

/// The system, as the game's report says it: OS and architecture, and the Linux distribution.
pub fn os_line() -> String {
    let mut line = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    if let Some(name) = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_owned())))
    {
        line.push_str(&format!(" ({name})"));
    }
    line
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
    let mut reports: Vec<((u64, u32), PathBuf)> =
        std::fs::read_dir(dir)?.flatten().filter_map(|e| Some((crate::crash_notice::order(e.file_name().to_str()?)?, e.path()))).collect();
    reports.sort();
    for (_, old) in reports.iter().take(reports.len().saturating_sub(KEEP)) {
        let _ = std::fs::remove_file(old);
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rrbtd6-launcher-crash-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_report_keeps_the_last_200_setup_log_lines_and_reads_like_the_games() {
        let install = temp("report");
        let log: String = (0..300).map(|i| format!("setup line {i}\n")).collect();
        std::fs::write(install.join("setup.log"), log).unwrap();
        let path = save(&install, "panicked at launcher/src/main.rs:1:1:\nsomething broke").unwrap();
        assert_eq!(path.parent().unwrap(), crate::crash_notice::dir(&install));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(FIRST_LINE));
        for part in ["\nversion: ", "\nos: ", "\ngpu: not used by the launcher", "\nthread: ", "something broke", "\nbacktrace:\n"] {
            assert!(text.contains(part), "{part}\n{text}");
        }
        assert!(text.contains("last 200 log lines (setup.log):\nsetup line 100\n"), "{text}");
        assert!(text.trim_end().ends_with("setup line 299"));
        // The launcher's notice reads it as it reads the game's.
        let (version, os, _) = crate::crash_notice::summary(&text);
        assert_eq!(version, crate::APP_VERSION.trim());
        assert!(!os.is_empty());
        assert_eq!(crate::crash_notice::unseen(&install).as_deref(), Some(path.as_path()));
        std::fs::remove_dir_all(&install).unwrap();
    }

    #[test]
    fn a_report_holds_no_home_folder() {
        let install = temp("private");
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
        if home.len() < 3 {
            return;
        }
        std::fs::write(install.join("setup.log"), format!("copying {home}/Downloads/rrbtd6\n")).unwrap();
        let path = save(&install, &format!("panicked: can't open {home}/Games/RustTD6/settings.json")).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(&home), "{text}");
        std::fs::remove_dir_all(&install).unwrap();
    }

    #[test]
    fn only_the_newest_reports_stay() {
        let dir = temp("keep").join("logs");
        for s in 0..(KEEP as u64 + 3) {
            write(&dir, 100 + s, "r").unwrap();
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), KEEP);
        assert!(!dir.join("crash-0000000100.txt").exists());
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }
}
