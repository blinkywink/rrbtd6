//! The game's log and its crash reports, both in `logs` beside the game. The game's output goes to
//! logs/game.log (the last run's is kept as game.prev.log), and a crash writes
//! logs/crash-<seconds>.txt (renderer/src/crash_report.rs; the launcher's own crashes write the same
//! kind of report, crash_report.rs here). On the next start the launcher says so
//! once, with Open folder and Report on GitHub. Nothing is sent by itself: the GitHub button only
//! opens a new-issue page prefilled with the version, the OS and the first backtrace lines, never a
//! file path or anything else from the report.

use std::fs;
use std::path::{Path, PathBuf};

/// Where new issues are filed (the repository's bug report form).
const NEW_ISSUE: &str = "https://github.com/blinkywink/rrbtd6/issues/new";
/// Backtrace lines that go in the issue link.
const FRAMES: usize = 10;
/// The name of the newest report already offered.
const SEEN: &str = "crash-seen.txt";

pub fn dir(install: &Path) -> PathBuf {
    install.join("logs")
}

/// The game's log for this run (stdout and stderr both go to it); the last run's becomes
/// game.prev.log. None when the folder can't be written: the output is then dropped, as before.
pub fn game_log(install: &Path) -> Option<fs::File> {
    let dir = dir(install);
    fs::create_dir_all(&dir).ok()?;
    let log = dir.join("game.log");
    if log.is_file() {
        let _ = fs::rename(&log, dir.join("game.prev.log"));
    }
    fs::File::create(log).ok()
}

/// The newest crash report not offered yet.
pub fn unseen(install: &Path) -> Option<PathBuf> {
    let dir = dir(install);
    let newest = fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|n| Some((order(&n)?, n)))
        .max()?;
    let seen = fs::read_to_string(dir.join(SEEN)).ok().and_then(|s| order(s.trim()));
    (Some(newest.0) > seen).then(|| dir.join(newest.1))
}

/// A report's place in time from its name: crash-<seconds>.txt, then crash-<seconds>-<n>.txt for
/// more in the same second.
pub(crate) fn order(name: &str) -> Option<(u64, u32)> {
    let stem = name.strip_prefix("crash-")?.strip_suffix(".txt")?;
    let (seconds, n) = stem.split_once('-').unwrap_or((stem, "0"));
    Some((seconds.parse().ok()?, n.parse().ok()?))
}

/// Remembers that `report` was offered, so the notice shows once.
pub fn mark_seen(report: &Path) {
    if let (Some(dir), Some(name)) = (report.parent(), report.file_name().and_then(|n| n.to_str())) {
        let _ = fs::write(dir.join(SEEN), name);
    }
}

/// Before the game starts: the notice for a crash in an earlier run, if there was one.
pub fn offer(install: &Path) {
    if crate::unattended() {
        return;
    }
    let Some(report) = unseen(install) else { return };
    mark_seen(&report);
    let text = fs::read_to_string(&report).unwrap_or_default();
    let (version, _, _) = summary(&text);
    crate::log(&format!("Crash report from an earlier run: {}", report.display()));
    // (A report from the launcher itself, crash_report.rs, names the launcher.)
    let what = if text.starts_with(crate::crash_report::FIRST_LINE) { "The RustTD6 launcher" } else { "RustTD6" };
    let body = format!(
        "{what}{} closed because of an error last time. A crash report was saved on this computer; nothing was sent.\n\n\
         Report on GitHub opens a new bug report with the version, your system and the first lines of the error filled in. You can attach the whole report from the folder.",
        if version.is_empty() { String::new() } else { format!(" {version}") }
    );
    loop {
        match crate::ui::ask("RustTD6 closed unexpectedly", &body, &["Open folder", "Report on GitHub", "Continue"]) {
            0 => open(report.parent().unwrap_or(install).as_os_str()),
            1 => {
                open(issue_url(&text).as_ref());
                return;
            }
            _ => return,
        }
    }
}

fn open(target: &std::ffi::OsStr) {
    use std::process::{Command, Stdio};
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("rundll32.exe");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = Command::new("open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut cmd = Command::new("xdg-open");
    let _ = cmd.arg(target).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// A report's version, OS and first backtrace frames (function names only, past the panic
/// machinery), each cleaned for a link.
pub fn summary(report: &str) -> (String, String, Vec<String>) {
    let field = |name: &str| {
        report.lines().find_map(|l| l.strip_prefix(name)).map(|v| clean(v.trim(), 80)).unwrap_or_default()
    };
    let version = field("version:");
    let os = field("os:");
    let mut frames = Vec::new();
    let mut started = false;
    for line in report.lines().skip_while(|l| l.trim() != "backtrace:").skip(1) {
        if line.trim().is_empty() {
            break;
        }
        // "  12: crate::module::function"; the "at <file>:<line>" lines under it are skipped.
        let Some((n, name)) = line.trim().split_once(": ") else { continue };
        if n.parse::<u32>().is_err() {
            continue;
        }
        let name = name.trim();
        if !started && runtime_frame(name) {
            continue;
        }
        started = true;
        if name.contains(['/', '\\']) || name == "<unknown>" {
            continue;
        }
        frames.push(clean(name, 160));
        if frames.len() == FRAMES {
            break;
        }
    }
    (version, os, frames)
}

/// The Rust runtime's own frames at the top of a panic's backtrace.
fn runtime_frame(name: &str) -> bool {
    ["std::", "core::", "alloc::", "backtrace", "rust_begin_unwind", "__rust", "_rust", "btd6_game::crash_report::", "btd6_game::main::{{closure}}", "rrbtd6_launcher::crash_report::", "<alloc::boxed::Box"]
        .iter()
        .any(|p| name.starts_with(p))
}

/// Printable characters only, at most `max` of them.
fn clean(text: &str, max: usize) -> String {
    text.chars().filter(|c| !c.is_control()).take(max).collect()
}

/// The new-issue link: the bug report form with the version, system and first frames. Any line
/// holding this user's name or home folder is left out.
pub fn issue_url(report: &str) -> String {
    let (version, os, frames) = summary(report);
    let private = private_words();
    let ok = |s: &str| {
        let lower = s.to_lowercase();
        !private.iter().any(|p| lower.contains(p.as_str()))
    };
    let version = if ok(&version) { version } else { String::new() };
    let os = if ok(&os) { os } else { String::new() };
    let frames: Vec<String> = frames.into_iter().filter(|f| ok(f)).collect();
    let mut extra = String::from("First lines of the crash report's backtrace:\n```\n");
    for f in &frames {
        extra.push_str(f);
        extra.push('\n');
    }
    extra.push_str("```\nThe whole report is in the logs folder of the RustTD6 install folder. Remove private details before attaching it.");
    let title = frames.first().map_or("Crash".to_owned(), |f| format!("Crash in {f}"));
    let fields = [
        ("template", "bug_report.yml".to_owned()),
        ("title", clean(&title, 120)),
        ("what", "RustTD6 closed because of an error.".to_owned()),
        ("version", if version.is_empty() { String::new() } else { format!("RustTD6 {version}") }),
        ("system", os),
        ("extra", extra),
    ];
    let query: Vec<String> = fields.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}={}", encode(v))).collect();
    format!("{NEW_ISSUE}?{}", query.join("&"))
}

/// This user's name and home folder, lowercase (three characters or more).
fn private_words() -> Vec<String> {
    let mut words: Vec<String> = ["USERNAME", "USER", "LOGNAME", "HOME", "USERPROFILE"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .map(|v| v.to_lowercase())
        .filter(|v| v.chars().count() >= 3)
        .collect();
    // The home folder's own name, which is usually the user name.
    for home in ["HOME", "USERPROFILE"] {
        if let Some(name) = std::env::var_os(home).and_then(|h| Path::new(&h).file_name().map(|n| n.to_string_lossy().to_lowercase()))
            && name.chars().count() >= 3
        {
            words.push(name);
        }
    }
    words
}

/// Percent-encoding for a query value (RFC 3986 unreserved characters stay as they are).
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = "RustTD6 crash report. It stays on this computer unless you send it.\n\n\
version: 0.870\nos: windows x86_64\ngpu: NVIDIA GeForce RTX 3060, OpenGL 4.6\nthread: main\n\n\
error:\npanicked at renderer\\src\\hud.rs:10:5:\nC:\\Users\\Jordan Smith\\RustTD6\\local_extracted\\ui missing\n\n\
backtrace:\n\
   0: std::backtrace_rs::backtrace::win64::trace\n             at /rustc/abc/library/std/src/../../backtrace/src/backtrace/win64.rs:85\n\
   1: std::backtrace::Backtrace::force_capture\n\
   2: btd6_game::crash_report::save\n\
   3: btd6_game::main::{{closure}}\n\
   4: <alloc::boxed::Box<F,A> as core::ops::function::Fn<Args>>::call\n\
   5: std::panicking::rust_panic_with_hook\n\
   6: core::panicking::panic_fmt\n\
   7: btd6_game::hud::Hud::draw\n             at C:\\Users\\Jordan Smith\\src\\rrbtd6\\renderer\\src\\hud.rs:10\n\
   8: btd6_game::frontend::FrontEnd::draw\n\
   9: <unknown>\n\
  10: C:\\Users\\Jordan Smith\\odd.dll\n\
  11: btd6_game::game_main::{{closure}}\n\n\
last 2 log lines:\nloading C:\\Users\\Jordan Smith\\RustTD6\nmap ready\n";

    #[test]
    fn the_summary_has_the_version_system_and_first_game_frames() {
        let (version, os, frames) = summary(REPORT);
        assert_eq!(version, "0.870");
        assert_eq!(os, "windows x86_64");
        assert_eq!(frames, ["btd6_game::hud::Hud::draw", "btd6_game::frontend::FrontEnd::draw", "btd6_game::game_main::{{closure}}"]);
        assert_eq!(summary(""), (String::new(), String::new(), vec![]));
        assert_eq!(summary("backtrace:\n"), (String::new(), String::new(), vec![]));
    }

    #[test]
    fn the_issue_link_holds_no_path_or_log() {
        let url = issue_url(REPORT);
        assert!(url.starts_with("https://github.com/blinkywink/rrbtd6/issues/new?template=bug_report.yml&title=Crash%20in%20"), "{url}");
        assert!(url.contains("&version=RustTD6%200.870&system=windows%20x86_64&"), "{url}");
        assert!(url.contains("btd6_game%3A%3Ahud%3A%3AHud%3A%3Adraw"), "{url}");
        for private in ["Jordan", "Users", "local_extracted", "map%20ready", "hud.rs", "rustc", "panicked", "NVIDIA"] {
            assert!(!url.contains(private), "{private} in {url}");
        }
        assert!(url.len() < 4000);
        // Every character is safe in a link.
        assert!(url.bytes().all(|b| b.is_ascii_graphic()), "{url}");
    }

    #[test]
    fn lines_with_the_user_name_stay_out_of_the_link() {
        let name = private_words().into_iter().find(|w| !w.contains(['/', '\\']));
        let Some(name) = name else { return };
        let report = format!("version: 0.870\nos: linux ({name} edition)\n\nbacktrace:\n   0: btd6_game::{name}::boom\n   1: btd6_game::hud::draw\n");
        let url = issue_url(&report);
        assert!(!url.to_lowercase().contains(&encode(&name).to_lowercase()), "{url}");
        assert!(url.contains("hud%3A%3Adraw") && !url.contains("system="), "{url}");
    }

    #[test]
    fn a_report_is_offered_once_and_a_newer_one_again() {
        let install = std::env::temp_dir().join(format!("rrbtd6-crash-notice-{}", std::process::id()));
        let _ = fs::remove_dir_all(&install);
        assert_eq!(unseen(&install), None);
        let logs = dir(&install);
        fs::create_dir_all(&logs).unwrap();
        fs::write(logs.join("game.log"), "x").unwrap();
        assert_eq!(unseen(&install), None);
        fs::write(logs.join("crash-1700000000.txt"), REPORT).unwrap();
        fs::write(logs.join("crash-1700000005.txt"), REPORT).unwrap();
        let newest = unseen(&install).unwrap();
        assert!(newest.ends_with("crash-1700000005.txt"));
        mark_seen(&newest);
        assert_eq!(unseen(&install), None);
        fs::write(logs.join("crash-1700000005-1.txt"), REPORT).unwrap();
        assert!(unseen(&install).unwrap().ends_with("crash-1700000005-1.txt"));
        // The game's log is started fresh each run, the last one kept.
        drop(game_log(&install).unwrap());
        assert_eq!(fs::read_to_string(logs.join("game.prev.log")).unwrap(), "x");
        assert_eq!(fs::read_to_string(logs.join("game.log")).unwrap(), "");
        let _ = fs::remove_dir_all(&install);
    }

    #[test]
    fn encoding_keeps_only_safe_characters() {
        assert_eq!(encode("a b&c=d/é\n`"), "a%20b%26c%3Dd%2F%C3%A9%0A%60");
    }
}
