//! The game started with RRBTD6_FORCE_GRAPHICS_FAILURE fails before its window opens and says why
//! (in an autotest the crash dialog's text goes to stderr, with no one to click OK).

fn run(mode: &str) -> (bool, String) {
    let home = std::env::temp_dir().join(format!("rrbtd6-graphics-fallback-{mode}-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_btd6-game"))
        .env("RRBTD6_FORCE_GRAPHICS_FAILURE", mode)
        .env("RRBTD6_AUTOTEST", "1")
        // (The crash log goes to the home folder: a scratch one.)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&home);
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn graphics_fallback_forced_context_failure_shows_the_driver_message() {
    let (ok, err) = run("context");
    assert!(!ok, "{err}");
    assert!(err.contains("crash dialog: RustTD6: graphics driver needed"), "{err}");
    assert!(err.contains("Graphics: "), "{err}");
    assert!(err.contains("RRBTD6_FORCE_GRAPHICS_FAILURE=context"), "{err}");
}

#[test]
fn graphics_fallback_forced_shader_failure_shows_the_driver_message() {
    let (ok, err) = run("shader");
    assert!(!ok, "{err}");
    assert!(err.contains("crash dialog: RustTD6: graphics driver needed"), "{err}");
    assert!(err.contains("shader error"), "{err}");
}
