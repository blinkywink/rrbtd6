//! The setup window: one small native window that shows what the launcher is doing (a stage, a
//! bar, the time left and rotating tips) and, when something goes wrong, a plain message with
//! buttons in the same window. Everything the window shows also goes to setup.log.
//!
//! The window runs on its own thread; the launcher calls `stage`, `line` and `ask` from its own.
//! It's opened only when there is something to wait for (installing, updating, extracting), so an
//! up-to-date install starts the game without any window. Without a window (it couldn't be
//! created) `ask` falls back to a message box.
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};

const TIPS: &[&str] = &[
    "Copying Dart Monkeys...", "Inflating bloons...", "Sharpening tacks...", "Teaching the MOAB to sit still...",
    "Watering the Banana Farm...", "Giving the Glue Gunner a bath...", "Herding camo bloons...", "Polishing the Sun God...",
    "Rusting the code...", "Asking the Monkey Village for directions...", "Refilling mortar shells...", "Hiding from the BAD...",
    "Restocking Geraldo's shop...", "Untangling boomerangs...", "Counting every pop...", "Waking up the Ninja Monkey...",
    "Defrosting the Ice Monkey...", "Charging the Super Monkey's laser eyes...", "Bribing the Heli Pilot...",
];

#[derive(Default)]
#[allow(dead_code)] // some fields are read by one platform's window only
struct State {
    open: bool,
    hwnd: isize,
    stage: String,
    percent: Option<f32>,
    eta: String,
    tip: usize,
    ticks: u32,
    sweep: f32,
    // Message mode: a heading, a body and buttons; `choice` is set when one is clicked.
    message: Option<(String, String, Vec<String>)>,
    choice: Option<usize>,
    // Tick boxes shown with a message (label, ticked).
    checks: Vec<(String, bool)>,
    // Button and tick box rectangles from the last paint, for clicks.
    hits: Vec<(i32, i32, i32, i32)>,
    check_hits: Vec<(i32, i32, i32, i32)>,
    hover: Option<usize>,
    // The keyboard's place among a message's controls (`key`); None until Tab or an arrow is used.
    focus: Option<usize>,
    // The launcher's work is over (macOS / Linux: the window thread can end).
    done: bool,
}

/// The window's state, also after a panic while it was held (on the window's thread, say): it's plain
/// data that stays usable, so setup carries on instead of the launcher's own thread panicking too.
/// The first panic still goes to the crash report.
fn guard(lock: &Mutex<State>) -> MutexGuard<'_, State> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn state() -> &'static (Mutex<State>, Condvar) {
    static S: OnceLock<(Mutex<State>, Condvar)> = OnceLock::new();
    S.get_or_init(|| (Mutex::new(State { stage: "Getting ready".into(), ..Default::default() }), Condvar::new()))
}

/// Shows the window (once; later calls do nothing).
pub fn open() {
    #[cfg_attr(not(windows), allow(unused_variables))]
    let (lock, cv) = state();
    {
        let mut s = guard(lock);
        // Started by the old BTD6 setup mod, which shows its own progress window.
        if s.open || std::env::args().any(|a| a == "--from-installer") || crate::unattended() {
            return;
        }
        s.open = true;
        s.tip = (std::process::id() as usize) % TIPS.len();
    }
    #[cfg(windows)]
    std::thread::spawn(win::run);
    // macOS / Linux: the main thread (run_main_thread) opens it when asked.
    #[cfg(not(windows))]
    cv.notify_all();
    // Wait (briefly) until the window exists, so the first stage shows.
    let s = guard(lock);
    let _ = cv.wait_timeout_while(s, std::time::Duration::from_secs(5), |s| s.hwnd == 0 && s.open).unwrap_or_else(PoisonError::into_inner);
}

/// macOS / Linux: the launcher's work runs on another thread and this one, the main thread (where
/// macOS needs windows), shows the window when `open` is called. Returns when the work is done.
#[cfg(not(windows))]
pub fn run_main_thread() {
    let (lock, cv) = state();
    {
        let s = cv.wait_while(guard(lock), |s| !s.open && !s.done).unwrap_or_else(PoisonError::into_inner);
        if s.done && !s.open {
            return;
        }
    }
    // No desktop (a terminal over SSH): carry on without a window; output goes to the terminal.
    let desktop = cfg!(target_os = "macos") || std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some();
    if desktop {
        mq::run();
    }
    let mut s = guard(lock);
    s.hwnd = 0;
    s.open = false;
    cv.notify_all();
    drop(cv.wait_while(s, |s| !s.done).unwrap_or_else(PoisonError::into_inner));
}

/// macOS / Linux: the launcher's work is over; the window (if any) closes.
#[cfg(not(windows))]
pub fn finish() {
    let (lock, cv) = state();
    guard(lock).done = true;
    cv.notify_all();
}

pub fn is_open() -> bool {
    guard(&state().0).hwnd != 0
}

/// The current stage, in plain words ("Downloading RustTD6").
pub fn stage(text: &str) {
    crate::log(text);
    let mut s = guard(&state().0);
    s.stage = text.trim().trim_end_matches('.').to_string();
    s.percent = None;
    s.eta.clear();
    s.message = None;
    repaint(&s);
}

/// A download's progress: the bar fills to `done` of `total` bytes, with both in words beside it.
pub fn download(done: u64, total: u64) {
    let Some((percent, text)) = download_text(done, total) else { return };
    let mut s = guard(&state().0);
    s.percent = Some(percent);
    s.eta = text;
    repaint(&s);
}

/// The bar's fill (0 to 100) and the words for `done` of `total` bytes ("12.3 of 96.0 MB").
fn download_text(done: u64, total: u64) -> Option<(f32, String)> {
    if total == 0 {
        return None;
    }
    let mb = |bytes: u64| bytes as f64 / 1_048_576.0;
    let done = done.min(total);
    Some(((done as f64 * 100.0 / total as f64) as f32, format!("{:.1} of {:.1} MB", mb(done), mb(total))))
}

/// One line of extraction output: its progress lines move the bar
/// ("[###---]  12.3% | Preparing maps | ETA: ~5m (estimate)").
pub fn line(text: &str) {
    let t = text.trim();
    let Some(rest) = t.strip_prefix('[').and_then(|r| r.split_once(']')).map(|(_, r)| r) else { return };
    let parts: Vec<&str> = rest.split('|').map(str::trim).collect();
    if parts.len() < 3 {
        return;
    }
    let Ok(p) = parts[0].trim_end_matches('%').trim().parse::<f32>() else { return };
    let eta = parts[2].trim_start_matches("ETA:").trim().replace(" (estimate)", "");
    let eta = if let Some(m) = eta.strip_prefix('~') {
        format!("About {m} left")
    } else if eta.starts_with("estimating") {
        "Working out the time left...".into()
    } else {
        String::new()
    };
    let mut s = guard(&state().0);
    s.stage = parts[1].to_string();
    s.percent = Some(p.clamp(0.0, 100.0));
    s.eta = eta;
    repaint(&s);
}

/// Shows a message with buttons and waits for one; returns its index. Closing the window counts
/// as the last button.
pub fn ask(heading: &str, body: &str, buttons: &[&str]) -> usize {
    ask_checks(heading, body, &[], buttons).0
}

/// `ask` with tick boxes under the message; returns the button and each box's final state.
pub fn ask_checks(heading: &str, body: &str, checks: &[(&str, bool)], buttons: &[&str]) -> (usize, Vec<bool>) {
    crate::log(&format!("{heading}: {body}"));
    let defaults: Vec<bool> = checks.iter().map(|c| c.1).collect();
    if crate::unattended() {
        return (0, defaults);
    }
    if !is_open() {
        open();
    }
    let (lock, cv) = state();
    let mut s = guard(lock);
    if s.hwnd == 0 {
        drop(s);
        return (fallback_ask(heading, body, buttons), defaults);
    }
    s.message = Some((heading.into(), body.into(), buttons.iter().map(|b| b.to_string()).collect()));
    s.checks = checks.iter().map(|(l, v)| (l.to_string(), *v)).collect();
    s.choice = None;
    s.hover = None;
    s.focus = None;
    repaint(&s);
    #[cfg(windows)]
    win::bring_to_front(s.hwnd);
    let mut s = cv.wait_while(s, |s| s.choice.is_none() && s.hwnd != 0).unwrap_or_else(PoisonError::into_inner);
    let ticked = if s.checks.is_empty() { defaults } else { s.checks.iter().map(|c| c.1).collect() };
    s.checks.clear();
    (s.choice.unwrap_or(buttons.len().saturating_sub(1)), ticked)
}

pub fn close() {
    let mut s = guard(&state().0);
    #[cfg(not(windows))]
    {
        s.done = true;
        state().1.notify_all();
    }
    s.open = false;
    #[cfg(windows)]
    if s.hwnd != 0 {
        win::close(s.hwnd);
    }
    s.hwnd = 0;
}

fn repaint(s: &State) {
    #[cfg(windows)]
    if s.hwnd != 0 {
        win::invalidate(s.hwnd);
    }
    #[cfg(not(windows))]
    let _ = s;
}

/// A key that moves the keyboard focus over a message's controls or uses one.
#[derive(Clone, Copy, PartialEq, Debug)]
#[cfg_attr(windows, allow(dead_code))] // Left and Right: the Windows window maps them to Tab
enum Key {
    Tab,
    BackTab,
    Left,
    Right,
    Enter,
    Space,
    Escape,
}

/// What a key did.
#[derive(Clone, Copy, PartialEq, Debug)]
enum KeyResult {
    Nothing,
    Moved,
    Toggle(usize),
    Choose(usize),
}

/// Keyboard use of a message: its controls in Tab order are the tick boxes, then the buttons, and
/// `focus` is a place in that order (None until Tab or an arrow is pressed). Tab and Shift+Tab
/// (and the arrows) move around; Space ticks a box or presses a button; Enter presses the focused
/// button, or the main (first) one; Esc is the last button, like closing the window.
fn key(focus: &mut Option<usize>, checks: usize, buttons: usize, k: Key) -> KeyResult {
    let n = checks + buttons;
    if n == 0 {
        return KeyResult::Nothing;
    }
    if focus.is_some_and(|f| f >= n) {
        *focus = None;
    }
    match k {
        Key::Tab | Key::Right => {
            *focus = Some(focus.map_or(0, |f| (f + 1) % n));
            KeyResult::Moved
        }
        Key::BackTab | Key::Left => {
            *focus = Some(focus.map_or(n - 1, |f| (f + n - 1) % n));
            KeyResult::Moved
        }
        Key::Enter if buttons > 0 => KeyResult::Choose(focus.filter(|&f| f >= checks).map_or(0, |f| f - checks)),
        Key::Space => match *focus {
            Some(f) if f < checks => KeyResult::Toggle(f),
            Some(f) => KeyResult::Choose(f - checks),
            None => KeyResult::Nothing,
        },
        Key::Escape if buttons > 0 => KeyResult::Choose(buttons - 1),
        _ => KeyResult::Nothing,
    }
}

/// Buttons laid out in right-aligned rows `avail` wide: the indexes in each row (a row takes
/// buttons while they fit; a button wider than a row gets one to itself).
fn button_rows<T: Copy + Into<f64>>(widths: &[T], avail: T, gap: T) -> Vec<Vec<usize>> {
    let (avail, gap) = (avail.into(), gap.into());
    let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = 0.0;
    for (i, w) in widths.iter().map(|&w| w.into()).enumerate() {
        let empty = rows.last().is_none_or(Vec::is_empty);
        let need = if empty { w } else { used + gap + w };
        if need > avail && !empty {
            rows.push(Vec::new());
            used = w;
        } else {
            used = need;
        }
        rows.last_mut().unwrap().push(i);
    }
    rows
}

/// A message's body height so the whole window fits `max` (all in the same units): the body loses
/// what doesn't fit (never all of it: `min` stays), everything else is always shown.
fn body_fits(body: i32, rest: i32, max: i32, min: i32) -> i32 {
    body.min((max - rest).max(min.min(body)))
}

/// The tallest client area (logical pixels, 96 per inch) that fits a screen's work area of
/// `work` physical pixels at `dpi`, with `frame` physical pixels of title bar and borders.
#[cfg_attr(not(windows), allow(dead_code))]
fn max_client_height(work: i32, frame: i32, dpi: u32) -> i32 {
    ((work - frame).max(0) * 96 / dpi.max(96) as i32).max(200)
}

fn fallback_ask(heading: &str, body: &str, buttons: &[&str]) -> usize {
    // Two-choice questions as Yes / No; anything else as OK (the first button).
    let text = format!("{heading}\n\n{body}");
    if buttons.len() >= 2 {
        let r = crate::system::ask("RustTD6", &format!("{text}\n\nYes: {}\nNo: {}", buttons[0], buttons[1]), true);
        return match r { 6 => 0, 7 => 1, _ => buttons.len() - 1 };
    }
    crate::system::ask("RustTD6", &text, false);
    0
}

#[cfg(windows)]
mod win {
    use super::{body_fits, button_rows, guard, key, max_client_height, state, Key, KeyResult, TIPS};
    use std::ffi::c_void;

    type Hwnd = isize;
    #[repr(C)]
    struct WndClass { size: u32, style: u32, proc_: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize, cls: i32, wnd: i32,
        instance: isize, icon: isize, cursor: isize, brush: isize, menu: *const u16, name: *const u16, small_icon: isize }
    #[repr(C)]
    struct Msg { hwnd: Hwnd, message: u32, wparam: usize, lparam: isize, time: u32, x: i32, y: i32, private: u32 }
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Rect { l: i32, t: i32, r: i32, b: i32 }
    #[repr(C)]
    struct MonitorInfo { size: u32, monitor: Rect, work: Rect, flags: u32 }
    #[repr(C)]
    struct TrackMouse { size: u32, flags: u32, hwnd: Hwnd, hover: u32 }
    /// The "RustTD6" wordmark (assets/brand), flattened onto the header blue: raw RGBA, TITLE_W x TITLE_H (330 x 59).
    const TITLE_RGBA: &[u8] = include_bytes!("../assets/title.rgba");
    const TITLE_W: i32 = 330;
    const TITLE_H: i32 = 59;
    #[repr(C)]
    struct BmiHeader { size: u32, width: i32, height: i32, planes: u16, bit_count: u16, compression: u32, size_image: u32, xppm: i32, yppm: i32, clr_used: u32, clr_important: u32 }
    /// The wordmark as BGRA for GDI, made once.
    fn title_bgra() -> &'static [u8] {
        static BGRA: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        BGRA.get_or_init(|| TITLE_RGBA.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect())
    }
    /// Draws the wordmark `h` pixels tall at (x, y).
    unsafe fn draw_title(dc: isize, x: i32, y: i32, h: i32) {
        let w = h * TITLE_W / TITLE_H;
        let info = BmiHeader { size: std::mem::size_of::<BmiHeader>() as u32, width: TITLE_W, height: -TITLE_H, planes: 1, bit_count: 32, compression: 0, size_image: 0, xppm: 0, yppm: 0, clr_used: 0, clr_important: 0 };
        unsafe {
            SetStretchBltMode(dc, 4); // HALFTONE: smooth scaling
            StretchDIBits(dc, x, y, w, h, 0, 0, TITLE_W, TITLE_H, title_bgra().as_ptr() as *const c_void, &info, 0, 0x00CC0020); // SRCCOPY
        }
    }
    #[repr(C)]
    struct Paint { dc: isize, erase: i32, rc: Rect, restore: i32, update: i32, reserved: [u8; 32] }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassExW(c: *const WndClass) -> u16;
        fn CreateWindowExW(ex: u32, cls: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Hwnd, menu: isize, inst: isize, p: *mut c_void) -> Hwnd;
        fn DefWindowProcW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(m: *mut Msg, h: Hwnd, a: u32, b: u32) -> i32;
        fn TranslateMessage(m: *const Msg) -> i32;
        fn DispatchMessageW(m: *const Msg) -> isize;
        fn PostQuitMessage(code: i32);
        fn ShowWindow(h: Hwnd, cmd: i32) -> i32;
        fn DestroyWindow(h: Hwnd) -> i32;
        fn PostMessageW(h: Hwnd, m: u32, w: usize, l: isize) -> i32;
        fn InvalidateRect(h: Hwnd, r: *const Rect, erase: i32) -> i32;
        fn BeginPaint(h: Hwnd, p: *mut Paint) -> isize;
        fn EndPaint(h: Hwnd, p: *const Paint) -> i32;
        fn GetClientRect(h: Hwnd, r: *mut Rect) -> i32;
        fn SetTimer(h: Hwnd, id: usize, ms: u32, f: isize) -> usize;
        fn KillTimer(h: Hwnd, id: usize) -> i32;
        fn LoadCursorW(inst: isize, name: usize) -> isize;
        fn LoadIconW(inst: isize, name: usize) -> isize;
        fn GetSystemMetrics(i: i32) -> i32;
        fn GetDpiForWindow(h: Hwnd) -> u32;
        fn SetProcessDpiAwarenessContext(ctx: isize) -> i32;
        fn SetWindowPos(h: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, cy: i32, flags: u32) -> i32;
        fn AdjustWindowRectExForDpi(r: *mut Rect, style: u32, menu: i32, ex: u32, dpi: u32) -> i32;
        fn GetWindowRect(h: Hwnd, r: *mut Rect) -> i32;
        fn SetForegroundWindow(h: Hwnd) -> i32;
        fn FillRect(dc: isize, r: *const Rect, brush: isize) -> i32;
        fn DrawTextW(dc: isize, text: *const u16, n: i32, r: *mut Rect, format: u32) -> i32;
        fn MessageBoxW(h: *mut c_void, text: *const u16, title: *const u16, flags: u32) -> i32;
        fn TrackMouseEvent(t: *mut TrackMouse) -> i32;
        fn SetCursor(c: isize) -> isize;
        fn MonitorFromWindow(h: Hwnd, flags: u32) -> isize;
        fn GetMonitorInfoW(m: isize, info: *mut MonitorInfo) -> i32;
        fn GetKeyState(key: i32) -> i16;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateSolidBrush(c: u32) -> isize;
        fn DeleteObject(o: isize) -> i32;
        fn SelectObject(dc: isize, o: isize) -> isize;
        fn CreateFontW(h: i32, w: i32, e: i32, o: i32, weight: i32, i: u32, u: u32, s: u32, cs: u32, op: u32, cp: u32, q: u32, pf: u32, face: *const u16) -> isize;
        fn SetTextColor(dc: isize, c: u32) -> u32;
        fn SetBkMode(dc: isize, m: i32) -> i32;
        fn CreateCompatibleDC(dc: isize) -> isize;
        fn CreateCompatibleBitmap(dc: isize, w: i32, h: i32) -> isize;
        fn BitBlt(dst: isize, x: i32, y: i32, w: i32, h: i32, src: isize, sx: i32, sy: i32, rop: u32) -> i32;
        fn DeleteDC(dc: isize) -> i32;
        fn RoundRect(dc: isize, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
        fn GetStockObject(i: i32) -> isize;
        fn SetStretchBltMode(dc: isize, mode: i32) -> i32;
        fn StretchDIBits(dc: isize, xd: i32, yd: i32, wd: i32, hd: i32, xs: i32, ys: i32, ws: i32, hs: i32, bits: *const c_void, info: *const BmiHeader, usage: u32, rop: u32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
    }

    // Colours as 0x00BBGGRR: the site's blue, white and ink.
    const BLUE: u32 = 0x00F5802F;
    const BLUE_DARK: u32 = 0x00CC5F1B;
    const TRACK: u32 = 0x00F7E7DD;
    const WHITE: u32 = 0x00FFFFFF;
    const INK: u32 = 0x006B3013;
    const MUTED: u32 = 0x00866F4A;
    const SOFT: u32 = 0x00FFF2EA;
    const WIDTH: i32 = 520;
    const STYLE: u32 = 0x00C00000 | 0x00080000 | 0x00020000; // WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub fn invalidate(h: Hwnd) {
        unsafe { InvalidateRect(h, std::ptr::null(), 0) };
    }
    pub fn close(h: Hwnd) {
        unsafe { PostMessageW(h, 0x0010 + 0x0400, 0, 0) }; // a private "close now" message
    }
    pub fn bring_to_front(h: Hwnd) {
        unsafe {
            ShowWindow(h, 9); // SW_RESTORE
            SetForegroundWindow(h);
        }
    }

    pub fn run() {
        unsafe {
            SetProcessDpiAwarenessContext(-4); // per-monitor v2
            let inst = GetModuleHandleW(std::ptr::null());
            let name = wide("RustTD6Setup");
            let class = WndClass { size: std::mem::size_of::<WndClass>() as u32, style: 0x3, proc_, cls: 0, wnd: 0, instance: inst,
                icon: LoadIconW(inst, 1).max(LoadIconW(0, 32512)), cursor: LoadCursorW(0, 32512), brush: 0, menu: std::ptr::null(),
                name: name.as_ptr(), small_icon: 0 };
            RegisterClassExW(&class);
            let (w, h) = (WIDTH, 250);
            let hwnd = CreateWindowExW(0, name.as_ptr(), wide("RustTD6 Setup").as_ptr(), STYLE,
                (GetSystemMetrics(0) - w) / 2, (GetSystemMetrics(1) - h) / 2, w, h, 0, 0, inst, std::ptr::null_mut());
            let (lock, cv) = state();
            if hwnd == 0 {
                guard(lock).open = false;
                cv.notify_all();
                return;
            }
            guard(lock).hwnd = hwnd;
            resize(hwnd, 250);
            ShowWindow(hwnd, 5);
            SetTimer(hwnd, 1, 40, 0);
            cv.notify_all();
            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let mut s = guard(lock);
            s.hwnd = 0;
            cv.notify_all();
        }
    }

    fn scale(h: Hwnd, v: i32) -> i32 {
        let dpi = unsafe { GetDpiForWindow(h) }.max(96) as i32;
        v * dpi / 96
    }

    /// Sets the client area to WIDTH x `height` (logical pixels) at this window's DPI.
    fn resize(h: Hwnd, height: i32) {
        unsafe {
            let dpi = GetDpiForWindow(h).max(96);
            let mut r = Rect { l: 0, t: 0, r: scale(h, WIDTH), b: scale(h, height) };
            AdjustWindowRectExForDpi(&mut r, STYLE, 0, 0, dpi);
            let mut cur = Rect::default();
            GetWindowRect(h, &mut cur);
            let (w, hh) = (r.r - r.l, r.b - r.t);
            let cx = (cur.l + cur.r) / 2;
            let cy = (cur.t + cur.b) / 2;
            let (mut x, mut y) = (cx - w / 2, cy - hh / 2);
            // Kept inside the screen's work area (above the taskbar), top-left first.
            let mut info = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, monitor: Rect::default(), work: Rect::default(), flags: 0 };
            if GetMonitorInfoW(MonitorFromWindow(h, 2), &mut info) != 0 {
                x = x.min(info.work.r - w).max(info.work.l);
                y = y.min(info.work.b - hh).max(info.work.t);
            }
            SetWindowPos(h, 0, x, y, w, hh, 0x4 | 0x10); // NOZORDER | NOACTIVATE
        }
    }

    /// The tallest client area (logical pixels) that fits the work area of this window's screen.
    fn max_height(h: Hwnd) -> i32 {
        unsafe {
            let dpi = GetDpiForWindow(h).max(96);
            let mut info = MonitorInfo { size: std::mem::size_of::<MonitorInfo>() as u32, monitor: Rect::default(), work: Rect::default(), flags: 0 };
            if GetMonitorInfoW(MonitorFromWindow(h, 2), &mut info) == 0 { // MONITOR_DEFAULTTONEAREST
                return i32::MAX;
            }
            let mut frame = Rect::default();
            AdjustWindowRectExForDpi(&mut frame, STYLE, 0, 0, dpi);
            max_client_height(info.work.b - info.work.t, frame.b - frame.t, dpi)
        }
    }

    unsafe extern "system" fn proc_(h: Hwnd, m: u32, w: usize, l: isize) -> isize {
        unsafe {
            match m {
                0x0014 => return 1, // WM_ERASEBKGND: painted with the rest
                0x0113 => {
                    // WM_TIMER: the moving bar, and a new tip every ~4 s.
                    let mut s = guard(&state().0);
                    s.sweep = (s.sweep + 0.012) % 1.3;
                    s.ticks += 1;
                    if s.ticks.is_multiple_of(100) {
                        s.tip = (s.tip + 7) % TIPS.len();
                    }
                    if s.message.is_none() {
                        InvalidateRect(h, std::ptr::null(), 0);
                    }
                    return 0;
                }
                0x0200 => {
                    // WM_MOUSEMOVE: highlight the button under the pointer.
                    let (x, y) = ((l & 0xFFFF) as i16 as i32, ((l >> 16) & 0xFFFF) as i16 as i32);
                    let mut s = guard(&state().0);
                    let hover = s.hits.iter().position(|&(a, b, c, d)| x >= a && x < c && y >= b && y < d);
                    if hover.is_some() {
                        SetCursor(LoadCursorW(0, 32649)); // hand
                    }
                    if hover != s.hover {
                        s.hover = hover;
                        let mut t = TrackMouse { size: std::mem::size_of::<TrackMouse>() as u32, flags: 2, hwnd: h, hover: 0 }; // TME_LEAVE
                        TrackMouseEvent(&mut t);
                        InvalidateRect(h, std::ptr::null(), 0);
                    }
                    return 0;
                }
                0x02A3 => {
                    // WM_MOUSELEAVE
                    let mut s = guard(&state().0);
                    if s.hover.take().is_some() {
                        InvalidateRect(h, std::ptr::null(), 0);
                    }
                    return 0;
                }
                0x0202 => {
                    // WM_LBUTTONUP: a button.
                    let (x, y) = ((l & 0xFFFF) as i16 as i32, ((l >> 16) & 0xFFFF) as i16 as i32);
                    let (lock, cv) = state();
                    let mut s = guard(lock);
                    if s.message.is_some() {
                        if let Some(i) = s.check_hits.iter().position(|&(a, b, c, d)| x >= a && x < c && y >= b && y < d) {
                            if let Some(c) = s.checks.get_mut(i) {
                                c.1 = !c.1;
                            }
                            InvalidateRect(h, std::ptr::null(), 0);
                        } else if let Some(i) = s.hits.iter().position(|&(a, b, c, d)| x >= a && x < c && y >= b && y < d) {
                            s.choice = Some(i);
                            cv.notify_all();
                        }
                    }
                    return 0;
                }
                0x0100 => {
                    // WM_KEYDOWN: Tab / Shift+Tab, the arrows, Space, Enter and Esc over a message's controls.
                    let shift = GetKeyState(0x10) < 0;
                    let k = match w {
                        0x09 if shift => Key::BackTab,
                        0x09 | 0x27 | 0x28 => Key::Tab, // Tab, Right, Down
                        0x25 | 0x26 => Key::BackTab,    // Left, Up
                        0x0D => Key::Enter,
                        0x20 => Key::Space,
                        0x1B => Key::Escape,
                        _ => return DefWindowProcW(h, m, w, l),
                    };
                    let (lock, cv) = state();
                    let mut s = guard(lock);
                    let Some((_, _, buttons)) = &s.message else { return 0 };
                    let (checks, buttons) = (s.checks.len(), buttons.len());
                    let mut focus = s.focus;
                    match key(&mut focus, checks, buttons, k) {
                        KeyResult::Nothing => {}
                        KeyResult::Moved => {}
                        KeyResult::Toggle(i) => {
                            if let Some(c) = s.checks.get_mut(i) {
                                c.1 = !c.1;
                            }
                        }
                        KeyResult::Choose(i) => {
                            s.choice = Some(i);
                            cv.notify_all();
                        }
                    }
                    s.focus = focus;
                    InvalidateRect(h, std::ptr::null(), 0);
                    return 0;
                }
                0x0010 => {
                    // WM_CLOSE by the player: during a message it's the last button; while working,
                    // confirm, because setup stops (finished stages are kept).
                    let (lock, cv) = state();
                    let mut s = guard(lock);
                    if let Some((_, _, buttons)) = &s.message {
                        s.choice = Some(buttons.len().saturating_sub(1));
                        cv.notify_all();
                        return 0;
                    }
                    drop(s);
                    let text = wide("Stop setting up RustTD6?\n\nEverything finished so far is kept, so next time it carries on from here.");
                    if MessageBoxW(h as *mut c_void, text.as_ptr(), wide("RustTD6 Setup").as_ptr(), 0x4 | 0x30) == 6 {
                        crate::stop_children();
                        std::process::exit(0);
                    }
                    return 0;
                }
                0x0410 => {
                    // Our close: the launcher is done with the window.
                    KillTimer(h, 1);
                    DestroyWindow(h);
                    return 0;
                }
                0x0002 => {
                    PostQuitMessage(0);
                    return 0;
                }
                0x02E0 => {
                    // WM_DPICHANGED: keep the same logical size.
                    InvalidateRect(h, std::ptr::null(), 0);
                }
                0x000F => {
                    paint(h);
                    return 0;
                }
                _ => {}
            }
            DefWindowProcW(h, m, w, l)
        }
    }

    unsafe fn font(h: Hwnd, size: i32, weight: i32) -> isize {
        unsafe { CreateFontW(-scale(h, size), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr()) }
    }

    unsafe fn fill(dc: isize, r: Rect, color: u32, radius: i32) {
        unsafe {
            let brush = CreateSolidBrush(color);
            if radius <= 0 {
                FillRect(dc, &r, brush);
            } else {
                let old_b = SelectObject(dc, brush);
                let old_p = SelectObject(dc, GetStockObject(8)); // NULL_PEN
                RoundRect(dc, r.l, r.t, r.r + 1, r.b + 1, radius, radius);
                SelectObject(dc, old_b);
                SelectObject(dc, old_p);
            }
            DeleteObject(brush);
        }
    }

    unsafe fn text(dc: isize, f: isize, s: &str, r: &mut Rect, color: u32, format: u32) -> i32 {
        unsafe {
            let old = SelectObject(dc, f);
            SetTextColor(dc, color);
            // Never an empty buffer: DrawTextW reads the first character even for a count of 0.
            if s.is_empty() {
                SelectObject(dc, old);
                return 0;
            }
            let w: Vec<u16> = s.encode_utf16().collect();
            let height = DrawTextW(dc, w.as_ptr(), w.len() as i32, r, format);
            SelectObject(dc, old);
            height
        }
    }

    fn paint(h: Hwnd) {
        unsafe {
            let mut ps: Paint = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut client = Rect::default();
            GetClientRect(h, &mut client);
            let (cw, ch) = (client.r, client.b);
            let mem = CreateCompatibleDC(dc);
            let bmp = CreateCompatibleBitmap(dc, cw.max(1), ch.max(1));
            let old_bmp = SelectObject(mem, bmp);
            SetBkMode(mem, 1);
            let px = |v: i32| scale(h, v);
            let title_f = font(h, 22, 700);
            let head_f = font(h, 17, 600);
            let body_f = font(h, 14, 400);
            let small_f = font(h, 13, 400);
            let btn_f = font(h, 14, 600);
            let tick_f = CreateFontW(-scale(h, 14), 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI Symbol").as_ptr());

            fill(mem, client, WHITE, 0);
            fill(mem, Rect { l: 0, t: 0, r: cw, b: px(64) }, BLUE, 0);
            let pad = px(28);
            draw_title(mem, pad, px(15), px(34));

            let mut s = guard(&state().0);
            let mut want_height = 250;
            s.hits.clear();
            s.check_hits.clear();
            if let Some((heading, body, buttons)) = s.message.clone() {
                let dpi = GetDpiForWindow(h).max(96) as i32;
                // Sizes first: the heading, the body, the tick boxes and the button rows. When it
                // all doesn't fit the screen (a small or high-DPI one), the body gives way.
                let mut r = Rect { l: pad, t: px(86), r: cw - pad, b: px(120) };
                text(mem, head_f, &heading, &mut r, INK, 0x10 | 0x400); // WORDBREAK | CALCRECT
                let head_h = r.b - r.t;
                let body_top = px(86) + head_h + px(10);
                let mut r = Rect { l: pad, t: body_top, r: cw - pad, b: body_top };
                text(mem, body_f, &body, &mut r, MUTED, 0x10 | 0x400);
                let full_body_h = r.b - r.t;
                let checks = s.checks.clone();
                let bh = px(38);
                let (gap, avail) = (px(10), cw - 2 * pad);
                let widths: Vec<i32> = buttons.iter().map(|label| {
                    let mut m = Rect { l: 0, t: 0, r: px(400), b: bh };
                    text(mem, btn_f, label, &mut m, INK, 0x20 | 0x400);
                    ((m.r - m.l) + px(32)).min(avail)
                }).collect();
                let rows = button_rows(&widths, avail, gap);
                let checks_h = if checks.is_empty() { px(24) } else { px(16) + px(32) * checks.len() as i32 + px(12) };
                let buttons_h = (bh + gap) * rows.len() as i32 - gap;
                let rest = body_top + checks_h + buttons_h + px(26);
                let max = max_height(h).saturating_mul(dpi) / 96;
                let body_h = body_fits(full_body_h, rest, max, px(42));
                // DrawText clips to the rectangle; a cut body ends with "..." (EDITCONTROL | END_ELLIPSIS).
                let mut r = Rect { l: pad, t: px(86), r: cw - pad, b: px(86) + head_h };
                text(mem, head_f, &heading, &mut r, INK, 0x10);
                let mut r = Rect { l: pad, t: body_top, r: cw - pad, b: body_top + body_h };
                text(mem, body_f, &body, &mut r, MUTED, 0x10 | if body_h < full_body_h { 0x2000 | 0x8000 } else { 0 });
                // Tick boxes, one per row, the whole row clickable; the keyboard's one ringed.
                let mut y = body_top + body_h + px(16);
                for (i, (label, on)) in checks.iter().enumerate() {
                    let size = px(20);
                    let row = Rect { l: pad, t: y, r: cw - pad, b: y + px(30) };
                    let bx = Rect { l: pad, t: y + px(5), r: pad + size, b: y + px(5) + size };
                    if s.focus == Some(i) {
                        fill(mem, Rect { l: bx.l - px(3), t: bx.t - px(3), r: bx.r + px(3), b: bx.b + px(3) }, INK, px(9));
                        fill(mem, Rect { l: bx.l - px(1), t: bx.t - px(1), r: bx.r + px(1), b: bx.b + px(1) }, WHITE, px(7));
                    }
                    if *on {
                        fill(mem, bx, BLUE, px(6));
                        let mut t = bx;
                        text(mem, tick_f, "✓", &mut t, WHITE, 0x1 | 0x20 | 0x4);
                    } else {
                        fill(mem, bx, MUTED, px(6));
                        fill(mem, Rect { l: bx.l + px(2), t: bx.t + px(2), r: bx.r - px(2), b: bx.b - px(2) }, WHITE, px(4));
                    }
                    let mut t = Rect { l: bx.r + px(10), ..row };
                    text(mem, body_f, label, &mut t, INK, 0x20 | 0x4);
                    s.check_hits.push((row.l, row.t, row.r, row.b));
                    y += px(32);
                }
                // Buttons, right-aligned rows (wrapping when they don't fit on one); the first is
                // the main one.
                let by = if checks.is_empty() { body_top + body_h + px(24) } else { y + px(12) };
                let mut rects = Vec::new();
                let mut y = by;
                for row in &rows {
                    let total: i32 = row.iter().map(|&i| widths[i]).sum::<i32>() + gap * (row.len() as i32 - 1);
                    let mut x = cw - pad - total;
                    for &i in row {
                        rects.push((i, Rect { l: x, t: y, r: x + widths[i], b: y + bh }));
                        x += widths[i] + gap;
                    }
                    y += bh + gap;
                }
                let by = y - gap - bh;
                for (i, b) in &rects {
                    let hover = s.hover == Some(*i);
                    let (bg, fg) = if *i == 0 { (if hover { BLUE_DARK } else { BLUE }, WHITE) } else { (if hover { TRACK } else { SOFT }, INK) };
                    if s.focus == Some(checks.len() + *i) {
                        fill(mem, Rect { l: b.l - px(3), t: b.t - px(3), r: b.r + px(3), b: b.b + px(3) }, INK, px(15));
                        fill(mem, Rect { l: b.l - px(1), t: b.t - px(1), r: b.r + px(1), b: b.b + px(1) }, WHITE, px(13));
                    }
                    fill(mem, *b, bg, px(12));
                    let mut t = *b;
                    text(mem, btn_f, &buttons[*i], &mut t, fg, 0x1 | 0x20 | 0x4 | 0x8000); // CENTER, END_ELLIPSIS
                    s.hits.push((b.l, b.t, b.r, b.b));
                }
                want_height = (by + bh + px(26)) * 96 / dpi;
            } else {
                let mut r = Rect { l: pad, t: px(88), r: cw - pad, b: px(116) };
                text(mem, head_f, &s.stage, &mut r, INK, 0x20 | 0x4 | 0x8000); // END_ELLIPSIS
                let bar = Rect { l: pad, t: px(126), r: cw - pad, b: px(140) };
                fill(mem, bar, TRACK, px(14));
                let width = bar.r - bar.l;
                match s.percent {
                    Some(p) => {
                        let f = ((width as f32) * p / 100.0) as i32;
                        if f > 0 {
                            fill(mem, Rect { r: bar.l + f.max(px(14)), ..bar }, BLUE, px(14));
                        }
                    }
                    None => {
                        let seg = width / 4;
                        let start = bar.l + ((s.sweep - 0.3) * width as f32) as i32;
                        let (a, b) = (start.max(bar.l), (start + seg).min(bar.r));
                        if b - a > px(7) {
                            fill(mem, Rect { l: a, r: b, ..bar }, BLUE, px(14));
                        }
                    }
                }
                let mut r = Rect { l: pad, t: px(148), r: cw - pad, b: px(170) };
                if let Some(p) = s.percent {
                    text(mem, body_f, &format!("{}%", p as i32), &mut r, MUTED, 0x20);
                }
                let mut r = Rect { l: pad, t: px(148), r: cw - pad, b: px(170) };
                text(mem, body_f, &s.eta, &mut r, MUTED, 0x2 | 0x20); // RIGHT
                let mut r = Rect { l: pad, t: px(184), r: cw - pad, b: px(206) };
                text(mem, small_f, TIPS[s.tip % TIPS.len()], &mut r, MUTED, 0x1 | 0x20);
                let mut r = Rect { l: pad, t: px(214), r: cw - pad, b: px(236) };
                text(mem, small_f, "You can minimise this window. Closing it pauses setup.", &mut r, 0x00B49A86, 0x1 | 0x20);
            }
            drop(s);
            BitBlt(dc, 0, 0, cw, ch, mem, 0, 0, 0x00CC0020);
            SelectObject(mem, old_bmp);
            DeleteObject(bmp);
            DeleteDC(mem);
            for f in [title_f, head_f, body_f, small_f, btn_f, tick_f] {
                DeleteObject(f);
            }
            EndPaint(h, &ps);
            // Grow or shrink to fit a message.
            let logical = ch * 96 / (GetDpiForWindow(h).max(96) as i32);
            if (logical - want_height).abs() > 2 {
                resize(h, want_height);
            }
        }
    }
}

/// The macOS / Linux window, drawn with macroquad like the game: the same screens as the Windows one.
#[cfg(not(windows))]
mod mq {
    use super::{body_fits, button_rows, guard, key, state, Key, KeyResult, TIPS};
    use macroquad::prelude::*;

    const BLUE: Color = Color::new(0.184, 0.502, 0.961, 1.0);
    const BLUE_DARK: Color = Color::new(0.106, 0.373, 0.800, 1.0);
    const TRACK: Color = Color::new(0.867, 0.906, 0.969, 1.0);
    const SOFT: Color = Color::new(0.918, 0.949, 1.0, 1.0);
    const INK: Color = Color::new(0.075, 0.188, 0.420, 1.0);
    const MUTED: Color = Color::new(0.290, 0.373, 0.525, 1.0);
    const WIDTH: f32 = 520.0;
    /// The tallest the window gets (in the units the screens are drawn in): fits a 1366x768
    /// screen at 150% with room for the title bar and a taskbar. A longer message is cut short.
    const MAX_HEIGHT: f32 = 440.0;

    /// A system font that reads well at small sizes (macroquad's own is a pixel font).
    fn system_font() -> Option<Font> {
        let paths = [
            "/System/Library/Fonts/Supplemental/Arial.ttf", "/Library/Fonts/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf", "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
        ];
        paths.iter().find_map(|p| std::fs::read(p).ok()).and_then(|b| load_ttf_font_from_bytes(&b).ok())
    }

    fn conf() -> Conf {
        // RustTD6's own icon, the game's (renderer/assets/icon). The installed launcher is a plain
        // program, not an app with an icon file, so without this a Mac's Dock shows a blank one.
        let icon = macroquad::miniquad::conf::Icon {
            small: *include_bytes!("../../renderer/assets/icon/icon16.rgba"),
            medium: *include_bytes!("../../renderer/assets/icon/icon32.rgba"),
            big: *include_bytes!("../../renderer/assets/icon/icon64.rgba"),
        };
        Conf { window_title: "RustTD6 Setup".into(), window_width: WIDTH as i32, window_height: 250, high_dpi: true,
               window_resizable: false, icon: Some(icon), ..Default::default() }
    }

    /// Makes the window `height` tall (in the units the screens are drawn in).
    fn resize(height: f32) {
        // macOS: the window takes its size in points and counts the title bar in it, where
        // request_new_screen_size sends pixels. On a Retina screen that made the window twice as
        // wide and tall as what's drawn in it, leaving the rest blank white.
        if cfg!(target_os = "macos") {
            const TITLE_BAR: f32 = 28.0;
            macroquad::miniquad::window::set_window_size(WIDTH as u32, (height + TITLE_BAR) as u32);
        } else {
            request_new_screen_size(WIDTH, height);
        }
    }

    pub fn run() {
        macroquad::Window::from_config(conf(), main_loop());
    }

    /// Lines of `text` that fit `width` at `size`.
    fn wrap(font: Option<&Font>, text: &str, size: u16, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for para in text.split('\n') {
            let mut line = String::new();
            for word in para.split(' ') {
                let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if measure_text(&trial, font, size, 1.0).width > width && !line.is_empty() {
                    lines.push(std::mem::replace(&mut line, word.to_string()));
                } else {
                    line = trial;
                }
            }
            lines.push(line);
        }
        lines
    }

    fn text(font: Option<&Font>, s: &str, x: f32, y: f32, size: u16, color: Color) {
        draw_text_ex(s, x, y, TextParams { font, font_size: size, color, ..Default::default() });
    }

    async fn main_loop() {
        prevent_quit();
        let font = system_font();
        let f = font.as_ref();
        // The "RustTD6" wordmark (assets/brand), flattened onto the header blue: raw RGBA 330 x 59.
        let title_tex = Texture2D::from_rgba8(330, 59, include_bytes!("../assets/title.rgba"));
        title_tex.set_filter(FilterMode::Linear);
        let (lock, cv) = state();
        {
            guard(lock).hwnd = 1;
            cv.notify_all();
        }
        let mut confirm_stop = false;
        // Resized on the first frame: the window is first made WIDTH x 250 pixels, which on a
        // scaled screen (Linux at 150% or 200%) is smaller than what's drawn at that scale.
        let mut height = -1.0;
        loop {
            let (mx, my) = mouse_position();
            let mouse = vec2(mx, my);
            let clicked = is_mouse_button_pressed(MouseButton::Left);
            let quit = is_quit_requested();
            let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
            let mut pressed_key = [
                (KeyCode::Tab, if shift { Key::BackTab } else { Key::Tab }),
                (KeyCode::Right, Key::Right), (KeyCode::Down, Key::Right),
                (KeyCode::Left, Key::Left), (KeyCode::Up, Key::Left),
                (KeyCode::Enter, Key::Enter), (KeyCode::KpEnter, Key::Enter),
                (KeyCode::Space, Key::Space), (KeyCode::Escape, Key::Escape),
            ].into_iter().find(|(c, _)| is_key_pressed(*c)).map(|(_, k)| k);
            // The state lock is held only while drawing this frame, never across next_frame().await, so
            // the download thread can update it between frames.
            let want = {
                let mut s = guard(lock);
                if s.done && s.message.is_none() {
                    break;
                }
                s.ticks += 1;
                s.sweep = (s.sweep + 0.012) % 1.3;
                if s.ticks.is_multiple_of(240) {
                    s.tip = (s.tip + 7) % TIPS.len();
                }
                clear_background(WHITE);
                draw_rectangle(0.0, 0.0, WIDTH, 64.0, BLUE);
                draw_texture_ex(&title_tex, 28.0, 15.0, WHITE, DrawTextureParams { dest_size: Some(vec2(165.0, 34.0)), ..Default::default() });
                let pad = 28.0;
                let mut want = 250.0;
                // Closing the window: during a message it's the last button; while working, ask first.
                if quit {
                    if let Some((_, _, buttons)) = &s.message {
                        s.choice = Some(buttons.len().saturating_sub(1));
                        cv.notify_all();
                    } else {
                        confirm_stop = true;
                        s.focus = None;
                    }
                }
                // Esc while working asks to stop, like closing the window.
                if pressed_key == Some(Key::Escape) && s.message.is_none() && !confirm_stop {
                    confirm_stop = true;
                    s.focus = None;
                    pressed_key = None;
                }
                let stopping = confirm_stop && s.message.is_none();
                let message = if stopping {
                    Some(("Stop setting up RustTD6?".to_string(),
                          "Everything finished so far is kept, so next time it carries on from here.".to_string(),
                          vec!["Keep going".to_string(), "Stop".to_string()]))
                } else {
                    s.message.clone()
                };
                if let Some((heading, body, buttons)) = message {
                    // Keyboard: Tab / Shift+Tab (or the arrows) move over the tick boxes, then the
                    // buttons; Space uses the focused one; Enter presses the focused button (else the
                    // first); Esc the last.
                    let mut pressed = None;
                    let mut toggled = None;
                    if stopping && pressed_key == Some(Key::Escape) {
                        pressed = Some(0); // Esc on "Stop setting up?" keeps going
                    } else if let Some(k) = pressed_key {
                        let mut focus = s.focus;
                        match key(&mut focus, s.checks.len(), buttons.len(), k) {
                            KeyResult::Nothing | KeyResult::Moved => {}
                            KeyResult::Toggle(i) => toggled = Some(i),
                            KeyResult::Choose(i) => pressed = Some(i),
                        }
                        s.focus = focus;
                    }
                    let focus = s.focus;
                    let heading_lines = wrap(f, &heading, 20, WIDTH - 2.0 * pad);
                    let mut body_lines = wrap(f, &body, 15, WIDTH - 2.0 * pad);
                    let widths: Vec<f32> = buttons.iter().map(|b| (measure_text(b, f, 16, 1.0).width + 36.0).min(WIDTH - 2.0 * pad)).collect();
                    let rows = button_rows(&widths, WIDTH - 2.0 * pad, 10.0);
                    // Everything but the body, then as much of the body as still fits (a "..." line
                    // marks the cut).
                    let rest = 100.0 + 26.0 * heading_lines.len() as f32 + 4.0 + 6.0 + 32.0 * s.checks.len() as f32
                        + 14.0 + 48.0 * rows.len() as f32 + 10.0;
                    let fit = body_fits((21.0 * body_lines.len() as f32) as i32, rest as i32, MAX_HEIGHT as i32, 42) / 21;
                    if (fit as usize) < body_lines.len() {
                        body_lines.truncate(fit.max(1) as usize);
                        if let Some(last) = body_lines.last_mut() {
                            last.push_str(" ...");
                        }
                    }
                    let mut y = 100.0;
                    for line in &heading_lines {
                        text(f, line, pad, y, 20, INK);
                        y += 26.0;
                    }
                    y += 4.0;
                    for line in &body_lines {
                        text(f, line, pad, y, 15, MUTED);
                        y += 21.0;
                    }
                    // Tick boxes, the whole row clickable.
                    y += 6.0;
                    for (i, (label, on)) in s.checks.iter().enumerate() {
                        let row = Rect::new(pad, y, WIDTH - 2.0 * pad, 28.0);
                        let b = Rect::new(pad, y + 4.0, 20.0, 20.0);
                        if *on {
                            draw_rectangle(b.x, b.y, b.w, b.h, BLUE);
                            draw_line(b.x + 5.0, b.y + 10.0, b.x + 9.0, b.y + 15.0, 2.5, WHITE);
                            draw_line(b.x + 9.0, b.y + 15.0, b.x + 16.0, b.y + 5.0, 2.5, WHITE);
                        } else {
                            draw_rectangle_lines(b.x, b.y, b.w, b.h, 2.0, MUTED);
                        }
                        text(f, label, b.x + 30.0, y + 20.0, 16, INK);
                        if focus == Some(i) {
                            draw_rectangle_lines(row.x - 4.0, row.y, measure_text(label, f, 16, 1.0).width + 42.0, row.h, 2.0, INK);
                        }
                        if clicked && row.contains(mouse) {
                            toggled = Some(i);
                        }
                        y += 32.0;
                    }
                    if let Some(c) = toggled.and_then(|i| s.checks.get_mut(i)) {
                        c.1 = !c.1;
                    }
                    // Buttons, right-aligned rows (wrapping when they don't fit); the first is the main one.
                    y += 14.0;
                    let checks = s.checks.len();
                    for row in &rows {
                        let total: f32 = row.iter().map(|&i| widths[i]).sum::<f32>() + 10.0 * (row.len() as f32 - 1.0);
                        let mut x = WIDTH - pad - total;
                        for &i in row {
                            let r = Rect::new(x, y, widths[i], 38.0);
                            let hover = r.contains(mouse);
                            let (bg, fg) = if i == 0 { (if hover { BLUE_DARK } else { BLUE }, WHITE) } else { (if hover { TRACK } else { SOFT }, INK) };
                            draw_rectangle(r.x, r.y, r.w, r.h, bg);
                            if focus == Some(checks + i) {
                                draw_rectangle_lines(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, 2.0, INK);
                            }
                            let tw = measure_text(&buttons[i], f, 16, 1.0).width;
                            text(f, &buttons[i], r.x + ((r.w - tw) / 2.0).max(6.0), r.y + 25.0, 16, fg);
                            if clicked && hover {
                                pressed = Some(i);
                            }
                            x += widths[i] + 10.0;
                        }
                        y += 48.0;
                    }
                    if let Some(i) = pressed {
                        if stopping {
                            if i == 1 {
                                drop(s);
                                crate::stop_children();
                                std::process::exit(0);
                            }
                            confirm_stop = false;
                            s.focus = None;
                        } else {
                            s.choice = Some(i);
                            cv.notify_all();
                        }
                    }
                    want = (y + 10.0).min(MAX_HEIGHT);
                } else {
                    let stage = s.stage.clone();
                    text(f, &stage, pad, 106.0, 19, INK);
                    let bar = Rect::new(pad, 126.0, WIDTH - 2.0 * pad, 14.0);
                    draw_rectangle(bar.x, bar.y, bar.w, bar.h, TRACK);
                    match s.percent {
                        Some(p) => draw_rectangle(bar.x, bar.y, (bar.w * p / 100.0).max(14.0), bar.h, BLUE),
                        None => {
                            let seg = bar.w / 4.0;
                            let start = bar.x + (s.sweep - 0.3) * bar.w;
                            let (a, b) = (start.max(bar.x), (start + seg).min(bar.x + bar.w));
                            if b > a {
                                draw_rectangle(a, bar.y, b - a, bar.h, BLUE);
                            }
                        }
                    }
                    if let Some(p) = s.percent {
                        text(f, &format!("{}%", p as i32), pad, 164.0, 15, MUTED);
                    }
                    let eta_w = measure_text(&s.eta, f, 15, 1.0).width;
                    text(f, &s.eta, WIDTH - pad - eta_w, 164.0, 15, MUTED);
                    let tip = TIPS[s.tip % TIPS.len()];
                    let tw = measure_text(tip, f, 14, 1.0).width;
                    text(f, tip, (WIDTH - tw) / 2.0, 198.0, 14, MUTED);
                    let note = "You can minimise this window. Closing it pauses setup.";
                    let nw = measure_text(note, f, 13, 1.0).width;
                    text(f, note, (WIDTH - nw) / 2.0, 226.0, 13, Color::new(0.53, 0.60, 0.71, 1.0));
                }
                want
            };
            if (want - height).abs() > 1.0 {
                height = want;
                resize(height);
            }
            next_frame().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Linux with no display: setup's error screen ends on Close, not on "Try again" or the log.
    #[cfg(not(windows))]
    #[test]
    fn with_no_window_and_nobody_to_ask_setup_closes_instead_of_retrying() {
        assert_eq!(fallback_ask("Couldn't find BTD6", "", &["Find BTD6 myself", "Try again", "Open setup log", "Close"]), 3);
        assert_eq!(fallback_ask("Setup stopped", "", &["Try again", "Open setup log", "Close"]), 2);
        assert_eq!(fallback_ask("RustTD6 closed unexpectedly", "", &["Open folder", "Report on GitHub", "Continue"]), 2);
    }

    #[test]
    fn the_state_stays_usable_after_a_panic_while_it_was_held() {
        let lock = Mutex::new(State { stage: "Extracting".into(), ..Default::default() });
        let _ = std::thread::scope(|scope| scope.spawn(|| {
            let _held = lock.lock().unwrap();
            panic!("a panic while drawing");
        }).join());
        assert!(lock.is_poisoned());
        let mut s = guard(&lock);
        assert_eq!(s.stage, "Extracting");
        s.stage = "Still going".into();
        drop(s);
        assert_eq!(guard(&lock).stage, "Still going");
    }

    #[test]
    fn a_download_shows_its_share_and_its_megabytes() {
        assert_eq!(download_text(0, 0), None);
        assert_eq!(download_text(0, 100 << 20), Some((0.0, "0.0 of 100.0 MB".into())));
        assert_eq!(download_text(25 << 20, 100 << 20), Some((25.0, "25.0 of 100.0 MB".into())));
        // Never past the end, whatever the server sends.
        assert_eq!(download_text(300 << 20, 100 << 20), Some((100.0, "100.0 of 100.0 MB".into())));
    }

    #[test]
    fn tab_and_shift_tab_go_round_every_control() {
        // Two tick boxes and three buttons: Tab order is box 0, box 1, button 0, 1, 2.
        let mut f = None;
        let seen: Vec<_> = (0..6).map(|_| { key(&mut f, 2, 3, Key::Tab); f.unwrap() }).collect();
        assert_eq!(seen, [0, 1, 2, 3, 4, 0]);
        let mut f = None;
        let seen: Vec<_> = (0..6).map(|_| { key(&mut f, 2, 3, Key::BackTab); f.unwrap() }).collect();
        assert_eq!(seen, [4, 3, 2, 1, 0, 4]);
        // The arrows move the same way.
        let mut f = Some(4);
        assert_eq!(key(&mut f, 2, 3, Key::Right), KeyResult::Moved);
        assert_eq!(f, Some(0));
        assert_eq!(key(&mut f, 2, 3, Key::Left), KeyResult::Moved);
        assert_eq!(f, Some(4));
    }

    #[test]
    fn enter_space_and_esc_use_the_controls() {
        // Nothing focused: Enter is the main (first) button, Esc the last, Space does nothing.
        let mut f = None;
        assert_eq!(key(&mut f, 1, 3, Key::Enter), KeyResult::Choose(0));
        assert_eq!(key(&mut f, 1, 3, Key::Escape), KeyResult::Choose(2));
        assert_eq!(key(&mut f, 1, 3, Key::Space), KeyResult::Nothing);
        // A focused tick box: Space ticks it, Enter still presses the main button.
        let mut f = Some(0);
        assert_eq!(key(&mut f, 1, 3, Key::Space), KeyResult::Toggle(0));
        assert_eq!(key(&mut f, 1, 3, Key::Enter), KeyResult::Choose(0));
        // A focused button: Space and Enter press it.
        let mut f = Some(2);
        assert_eq!(key(&mut f, 1, 3, Key::Space), KeyResult::Choose(1));
        assert_eq!(key(&mut f, 1, 3, Key::Enter), KeyResult::Choose(1));
        // Esc is the last button wherever the focus is.
        assert_eq!(key(&mut f, 1, 3, Key::Escape), KeyResult::Choose(2));
        // A focus left over from a bigger message starts again.
        let mut f = Some(9);
        assert_eq!(key(&mut f, 0, 2, Key::Tab), KeyResult::Moved);
        assert_eq!(f, Some(0));
        // No controls: keys do nothing.
        let mut f = None;
        assert_eq!(key(&mut f, 0, 0, Key::Enter), KeyResult::Nothing);
        assert_eq!(f, None);
    }

    #[test]
    fn buttons_wrap_into_rows_that_fit() {
        // One row when they fit; the next row when not; a too-wide button alone on its row.
        assert_eq!(button_rows(&[100.0, 100.0, 100.0], 464.0, 10.0), vec![vec![0, 1, 2]]);
        assert_eq!(button_rows(&[200.0, 200.0, 200.0], 464.0, 10.0), vec![vec![0, 1], vec![2]]);
        assert_eq!(button_rows(&[500.0, 100.0], 464.0, 10.0), vec![vec![0], vec![1]]);
        assert_eq!(button_rows::<f32>(&[], 464.0, 10.0), vec![Vec::<usize>::new()]);
        // The Windows window lays out in physical pixels: at 100%, 150% and 200% the same
        // buttons make the same rows, because the widths and the room scale together.
        for scale in [1, 3, 2] {
            let k = if scale == 3 { 1.5 } else { scale as f64 };
            let w: Vec<i32> = [180.0, 150.0, 140.0].iter().map(|x| (x * k) as i32).collect();
            assert_eq!(button_rows(&w, (464.0 * k) as i32, (10.0 * k) as i32), vec![vec![0, 1], vec![2]]);
        }
    }

    #[test]
    fn a_long_message_keeps_its_buttons_on_screen() {
        // Room for everything: the body is whole.
        assert_eq!(body_fits(100, 200, 460, 42), 100);
        // Too long: the body is cut to what's left.
        assert_eq!(body_fits(900, 200, 460, 42), 260);
        // Even when the rest alone is too tall, a little of the body stays.
        assert_eq!(body_fits(900, 450, 460, 42), 42);
        assert_eq!(body_fits(20, 450, 460, 42), 20);
    }

    #[test]
    fn the_window_fits_a_small_screen_at_any_scale() {
        // 1366x768 with a 40 pixel taskbar (at 100%) leaves 728 pixels; the window is 520
        // logical pixels wide and its frame about 40 pixels tall at 100%.
        for dpi in [96u32, 144, 192] {
            let k = dpi as i32;
            let work = 768 - 40 * k / 96;
            let frame = 40 * k / 96;
            let max = max_client_height(work, frame, dpi);
            // In physical pixels the tallest window fits the work area...
            assert!(max * k / 96 + frame <= work, "dpi {dpi}: {max}");
            // ...and still holds the 250-pixel progress screen up to 150%.
            if dpi <= 144 {
                assert!(max >= 250, "dpi {dpi}: {max}");
            }
            // The 520-wide window fits across.
            assert!(520 * k / 96 <= 1366);
        }
        // Never less than a usable 200.
        assert_eq!(max_client_height(100, 40, 192), 200);
    }
}
