//! A crash with no one to click OK must not wait for a dialog: the game is started the way CI and
//! an ssh session start it (no display), crashes at once (no window can open), writes its crash
//! report (logs/crash-<seconds>.txt, crash_report.rs), and exits. (Named `platform::` so the PR
//! workflow's `platform::` test filter runs it.)

#[cfg(target_os = "linux")]
mod platform {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    #[test]
    fn a_crash_without_a_display_writes_the_log_and_exits() {
        let home = std::env::temp_dir().join(format!("rrbtd6-headless-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("logs")).unwrap();
        // The log as the launcher leaves it, with the player's home folder in some lines: the
        // report keeps its last 200 lines, without the folder.
        let log: String = (0..250).map(|i| format!("log line {i} in {}/Games/RustTD6\n", home.display())).collect();
        std::fs::write(home.join("logs/game.log"), log).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_btd6-game"))
            .env_clear()
            .env("HOME", &home)
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            // Where the launcher points the game's logs; without it they'd go beside the checkout.
            .env("RRBTD6_LOG_DIR", home.join("logs"))
            .current_dir(&home)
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
                panic!("the game waited over 60 s after crashing without a display (a dialog?)");
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let mut stderr = String::new();
        use std::io::Read;
        child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
        assert!(!status.success(), "{stderr}");
        assert!(stderr.contains("no dialog: not an interactive run"), "{stderr}");
        let report = std::fs::read_dir(home.join("logs"))
            .into_iter()
            .flatten()
            .flatten()
            .find(|e| e.file_name().to_string_lossy().starts_with("crash-"))
            .and_then(|e| std::fs::read_to_string(e.path()).ok())
            .unwrap_or_default();
        assert!(report.contains("RustTD6"), "no crash report in logs/; stderr: {stderr}");
        for part in ["\nversion: ", "\nos: ", "\ngpu: ", "\nthread: ", "\nerror:\n", "\nbacktrace:\n", "\nlast 200 log lines:\n"] {
            assert!(report.contains(part), "{part}\n{report}");
        }
        assert!(report.contains("log line 249 in ~/Games/RustTD6") && !report.contains("log line 49 in"), "{report}");
        assert!(!report.contains(&home.display().to_string()), "the home folder is in the report:\n{report}");
        let _ = std::fs::remove_dir_all(&home);
    }
}
