//! Operating-system glue that keeps the game working on PCs other than the one it is built on:
//! the discrete-GPU request on switchable-graphics laptops, one floating-point path on every CPU,
//! and plain-language dialogs instead of a window that just disappears.

/// NVIDIA Optimus / AMD PowerXpress: an exe exporting these runs on the discrete GPU of a
/// switchable-graphics laptop (both drivers read the exports at start; elsewhere they do nothing).
/// build.rs exports them (`/EXPORT:`).
#[cfg(windows)]
#[unsafe(no_mangle)]
#[used]
pub static NvOptimusEnablement: u32 = 1;
#[cfg(windows)]
#[unsafe(no_mangle)]
#[used]
pub static AmdPowerXpressRequestHighPerformance: i32 = 1;

/// The C runtime's math (sinf, atan2f ... the sim calls) on its plain SSE2 path on every CPU:
/// with FMA3 present it otherwise takes a different path, which may round differently, and co-op
/// needs every PC's simulation identical. The recordings match on both paths (regression run with
/// FMA3 off, 2026-11-24), so this only removes a way PCs could disagree.
pub fn lock_math() {
    #[cfg(all(windows, target_env = "msvc", target_arch = "x86_64"))]
    unsafe {
        unsafe extern "C" {
            fn _set_FMA3_enable(flag: i32) -> i32;
        }
        _set_FMA3_enable(0);
    }
}

/// Windows 11: the window's title bar in the brand blue (the website's --bg, #2f80f5) with white text, via
/// DwmSetWindowAttribute. Nothing else about the native window changes. Windows 10 and the other systems
/// ignore it (the attribute is refused, or there is nothing to call). Cheap to call every frame: it stops
/// after the first success.
pub fn show_window() {
    macroquad::miniquad::window::show_window();
}

/// Windows: the window is created hidden (no empty window while the data loads); `show_window` brings it up.
pub fn hide_window_until_ready() {
    macroquad::miniquad::window::hide_until_shown();
}

pub fn tint_title_bar() {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        static DONE: AtomicBool = AtomicBool::new(false);
        static TRIES: AtomicU32 = AtomicU32::new(0);
        if DONE.load(Ordering::Relaxed) || TRIES.fetch_add(1, Ordering::Relaxed) > 600 {
            return;
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn CreateIcon(instance: *mut c_void, width: i32, height: i32, planes: u8, bits: u8, and_bits: *const u8, xor_bits: *const u8) -> *mut c_void;
            fn SendMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
        }
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(hwnd: *mut c_void, attribute: u32, value: *const c_void, size: u32) -> i32;
        }
        let hwnd = macroquad::miniquad::window::raw_hwnd() as *mut c_void;
        if hwnd.is_null() {
            return;
        }
        // COLORREF is 0x00BBGGRR. DWMWA_CAPTION_COLOR 35, DWMWA_TEXT_COLOR 36, DWMWA_BORDER_COLOR 34.
        let set = |attribute: u32, color: u32| unsafe { DwmSetWindowAttribute(hwnd, attribute, &color as *const u32 as *const c_void, 4) };
        let ok = set(35, 0x00F5_802F) == 0;
        set(36, 0x00FF_FFFF);
        set(34, 0x00F5_802F);
        if ok {
            // The title bar's icon (ICON_SMALL): the white glyph alone, so it blends into the blue bar. The big
            // one (taskbar, Alt-Tab) stays the blue square. 32 x 32 RGBA, drawn at the bar's size by the system.
            const GLYPH: &[u8] = include_bytes!("../assets/icon/glyph32.rgba");
            let bgra: Vec<u8> = GLYPH.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
            let mask = [0u8; 32 * 4];    // AND mask: all zero, the alpha channel carries the shape
            let icon = unsafe { CreateIcon(std::ptr::null_mut(), 32, 32, 1, 32, mask.as_ptr(), bgra.as_ptr()) };
            if !icon.is_null() {
                unsafe { SendMessageW(hwnd, 0x0080, 0, icon as isize) };      // WM_SETICON, ICON_SMALL
            }
            DONE.store(true, Ordering::Relaxed);
        }
    }
}

/// Whether a blocking dialog may be shown: someone is there to click OK. Not in a test, an
/// autotest or recording run, CI, an ssh session, with RRBTD6_NO_DIALOG, or (Linux) without a
/// display: there the dialog would wait forever (or fail), so the text goes to stderr instead.
pub fn dialogs_allowed() -> bool {
    !cfg!(test) && dialogs_allowed_with(&|k: &str| std::env::var_os(k))
}

/// [`dialogs_allowed`] for a given environment (tests).
pub fn dialogs_allowed_with(var: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> bool {
    // Set and not "0" / "false": CI=false is how some tools say "not CI".
    let set = |k: &str| var(k).is_some_and(|v| !v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("false"));
    const NON_INTERACTIVE: [&str; 12] = [
        "RRBTD6_NO_DIALOG", "RRBTD6_REC", "RRBTD6_AUTOTEST", "CI", "GITHUB_ACTIONS", "TF_BUILD", "BUILDKITE",
        "JENKINS_URL", "GITLAB_CI", "SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY",
    ];
    if NON_INTERACTIVE.iter().any(|k| set(k)) {
        return false;
    }
    // X11 or Wayland: without either there's no screen to show a dialog on.
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
    if !set("DISPLAY") && !set("WAYLAND_DISPLAY") {
        return false;
    }
    true
}

/// A message box (blocking, when [`dialogs_allowed`]; otherwise the text on stderr and no wait).
/// `error`: the error icon, else the warning one.
pub fn message_box(title: &str, text: &str, error: bool) {
    if !dialogs_allowed() {
        eprintln!("{title} (no dialog: not an interactive run): {text}");
        return;
    }
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(window: *mut std::ffi::c_void, text: *const u16, title: *const u16, flags: u32) -> i32;
        }
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        // MB_OK | (MB_ICONERROR or MB_ICONWARNING) | MB_SETFOREGROUND | MB_TOPMOST
        let flags = 0x0 | if error { 0x10 } else { 0x30 } | 0x10000 | 0x40000;
        unsafe {
            MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(title).as_ptr(), flags);
        }
    }
    #[cfg(not(windows))]
    eprintln!("{title}: {text}");
    // Linux: a desktop dialog where zenity or kdialog is installed (the game has no console).
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let zenity = std::process::Command::new("zenity")
            .args([if error { "--error" } else { "--warning" }, "--no-markup", "--title", title, "--text", text])
            .status();
        if zenity.is_err() {
            let _ = std::process::Command::new("kdialog").args(["--title", title, if error { "--error" } else { "--sorry" }, text]).status();
        }
    }
    // A Mac app has no console: an alert (text through argv, so nothing in it needs quoting).
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("osascript")
            .args(["-e", "on run argv", "-e", if error { "display alert (item 1 of argv) message (item 2 of argv) as critical" } else { "display alert (item 1 of argv) message (item 2 of argv)" }, "-e", "end run", title, text])
            .status();
    }
}

/// What a panic says, for the player.
pub fn panic_reason(info: &std::panic::PanicHookInfo) -> String {
    let msg = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown error".into());
    match info.location() {
        Some(l) => format!("{msg}\n({}:{})", l.file(), l.line()),
        None => msg,
    }
}

/// After a crash on the game's main thread: what happened and where the details are. The crash
/// log is written before this; in a run with no one to click OK (see [`dialogs_allowed`]) the
/// text goes to stderr and the panic goes on to end the process, so nothing waits.
pub fn crash_dialog(reason: &str, log: Option<&std::path::Path>) {
    if std::thread::current().name() != Some("main") {
        return;
    }
    let (title, text) = crash_text(reason, log);
    if std::env::var_os("RRBTD6_AUTOTEST").is_some() {
        eprintln!("crash dialog: {title}\n{text}");
        return;
    }
    message_box(title, &text, true);
}

/// RRBTD6_COMPAT_TEST: every fallback a weaker PC can take, on this one (no instancing, no
/// compressed textures, no audio device), to check those paths still play.
pub fn compat_test_env() {
    if std::env::var_os("RRBTD6_COMPAT_TEST").is_none() {
        return;
    }
    for v in ["RRBTD6_NO_INSTANCING", "RRBTD6_NO_INSTANCED_BLOONS", "RRBTD6_NO_COMPRESSED_TEXTURES", "RRBTD6_NO_AUDIO_DEVICE"] {
        // SAFETY: called first thing in main, before any other thread exists.
        unsafe { std::env::set_var(v, "1") };
    }
}

/// The crash dialog's title and text. A failed OpenGL context, a GL function the driver lacks or
/// a shader it won't compile means the PC has no working graphics driver (fresh Windows, Remote
/// Desktop, a virtual machine, an old driver): that gets its own explanation, naming the card.
pub fn crash_text(reason: &str, log: Option<&std::path::Path>) -> (&'static str, String) {
    if crate::graphics_fallback::is_graphics_failure(reason) {
        return crate::graphics_fallback::text(reason, crate::graphics_fallback::gpu().as_deref());
    }
    let mut text = format!("RustTD6 {} stopped because of an error.\n\n{reason}", env!("RRBTD6_VERSION"));
    if let Some(log) = log {
        text.push_str(&format!("\n\nThe details were saved to:\n{}\n\nPlease include that file if you report this.", log.display()));
    }
    ("RustTD6 crashed", text)
}

#[cfg(test)]
mod tests {
    #[test]
    fn graphics_failures_get_the_driver_message() {
        let t = |r: &str| super::crash_text(r, None).0;
        assert_eq!(t("WGL: ARB_create_context required!\n(vendor\\miniquad\\src\\native\\windows\\wgl.rs:401:13)"), "RustTD6: graphics driver needed");
        assert_eq!(t("called `Option::unwrap()` on a `None` value\n(C:\\x\\vendor\\miniquad\\src\\native\\gl.rs:324:17)"), "RustTD6: graphics driver needed");
        assert_eq!(t("index out of bounds\n(renderer\\src\\game.rs:1:1)"), "RustTD6 crashed");
    }

    fn env(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<std::ffi::OsString> + use<> {
        let vars: Vec<(String, String)> = vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k: &str| vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.into())
    }
    // A desktop session on this OS: on Linux with a display.
    const DESKTOP: (&str, &str) = ("DISPLAY", ":0");

    #[test]
    fn a_desktop_session_shows_dialogs() {
        assert!(super::dialogs_allowed_with(&env(&[DESKTOP])));
        assert!(super::dialogs_allowed_with(&env(&[DESKTOP, ("CI", "false"), ("RRBTD6_NO_DIALOG", "0")])));
        assert!(super::dialogs_allowed_with(&env(&[("WAYLAND_DISPLAY", "wayland-0")])));
    }

    #[test]
    fn non_interactive_runs_never_show_a_dialog() {
        for k in ["RRBTD6_NO_DIALOG", "RRBTD6_REC", "RRBTD6_AUTOTEST", "CI", "GITHUB_ACTIONS", "SSH_CONNECTION", "SSH_TTY"] {
            assert!(!super::dialogs_allowed_with(&env(&[DESKTOP, (k, "1")])), "{k}");
        }
        // A test binary never shows one, whatever the environment.
        assert!(!super::dialogs_allowed());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_without_a_display_shows_no_dialog() {
        assert!(!super::dialogs_allowed_with(&env(&[])));
        assert!(!super::dialogs_allowed_with(&env(&[("DISPLAY", "")])));
    }

    #[test]
    fn a_message_box_in_a_test_returns_at_once() {
        // (Would block on Windows and macOS if it showed the dialog.)
        let t = std::time::Instant::now();
        super::message_box("RustTD6 test", "no one is here to click OK", true);
        assert!(t.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn the_crash_message_names_the_version_and_the_log() {
        let (_, text) = super::crash_text("boom", Some(std::path::Path::new("C:/Users/x/RustTD6-crash.log")));
        assert!(text.contains(env!("RRBTD6_VERSION")), "{text}");
        assert!(text.contains("RustTD6-crash.log"), "{text}");
    }
}
