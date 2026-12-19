//! A launcher crash leaves a crash report and the launcher exits (it doesn't wait for a window or
//! for work that will never finish): the launcher is started with RRBTD6_LAUNCHER_FORCE_PANIC and
//! no display, the way CI starts it, and the report is checked in the folder it was given.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn a_launcher_crash_writes_a_report_and_exits() {
    let base = std::env::temp_dir().join(format!("rrbtd6-launcher-crash-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    // (A folder named like a person's, to check the report leaves it out.)
    let install = base.join("Users").join("PrivateName").join("RustTD6");
    std::fs::create_dir_all(&install).unwrap();
    let log: String = (0..250).map(|i| format!("earlier setup line {i}\n")).collect();
    std::fs::write(install.join("setup.log"), log).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rrbtd6-launcher"))
        .env("RRBTD6_LAUNCHER_FORCE_PANIC", &install)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            panic!("the launcher was still running 60 s after it crashed");
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let mut stderr = String::new();
    use std::io::Read;
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    assert!(!status.success(), "{stderr}");
    let reports: Vec<_> = std::fs::read_dir(install.join("logs"))
        .unwrap_or_else(|e| panic!("no logs folder ({e}); stderr: {stderr}"))
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("crash-"))
        .collect();
    assert_eq!(reports.len(), 1, "stderr: {stderr}");
    let report = std::fs::read_to_string(reports[0].path()).unwrap();
    for part in ["RustTD6 launcher crash report", "\nversion: ", "\nos: ", "\ngpu: ", "a crash on purpose", "\nbacktrace:\n", "last 200 log lines"] {
        assert!(report.contains(part), "{part}\n{report}");
    }
    assert!(report.contains("earlier setup line 249"), "{report}");
    assert!(!report.contains("earlier setup line 49\n"), "only the last 200 lines");
    assert!(!report.contains("PrivateName"), "{report}");
    let _ = std::fs::remove_dir_all(&base);
}
