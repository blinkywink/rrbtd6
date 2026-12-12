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

/// A message box (blocking). `error`: the error icon, else the warning one.
pub fn message_box(title: &str, text: &str, error: bool) {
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
    // Only the Windows and macOS dialogs show the icon.
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = error;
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

/// After a crash on the game's main thread: what happened and where the details are (outside
/// autotests, which have no one to click OK).
pub fn crash_dialog(reason: &str, log: Option<&std::path::Path>) {
    if std::env::var_os("RRBTD6_AUTOTEST").is_some() || std::thread::current().name() != Some("main") {
        return;
    }
    let (title, text) = crash_text(reason, log);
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

/// The crash dialog's title and text. A failed OpenGL context (WGL) or a GL function the driver
/// lacks means the PC has no real graphics driver (fresh Windows, Remote Desktop, a virtual
/// machine): that gets its own explanation.
pub fn crash_text(reason: &str, log: Option<&std::path::Path>) -> (&'static str, String) {
    if reason.starts_with("WGL:") || (reason.contains("miniquad") && (reason.contains("native\\gl.rs") || reason.contains("native/gl.rs"))) {
        let text = format!(
            "RustTD6 couldn't start its graphics.\n\nIt needs a graphics driver with OpenGL 3.1 or newer, which every PC that runs BTD6 has \
             once its graphics driver is installed.\n\nWhat to do:\n\
             \u{2022} Install the latest driver for your graphics card from NVIDIA, AMD or Intel (or through Windows Update).\n\
             \u{2022} If you are connected through Remote Desktop or a virtual machine, start RustTD6 on the PC itself.\n\n\
             Technical detail: {reason}"
        );
        return ("RustTD6: graphics driver needed", text);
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

    #[test]
    fn the_crash_message_names_the_version_and_the_log() {
        let (_, text) = super::crash_text("boom", Some(std::path::Path::new("C:/Users/x/RustTD6-crash.log")));
        assert!(text.contains(env!("RRBTD6_VERSION")), "{text}");
        assert!(text.contains("RustTD6-crash.log"), "{text}");
    }
}
