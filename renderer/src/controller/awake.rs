//! Playing with a controller keeps the screen on. Systems count only the mouse and the keyboard as
//! someone being there, so without this the display goes dark in the middle of a match. It's told
//! now and then while buttons and sticks are used; put the controller down and it sleeps as ever.

/// Seconds between two times (the shortest a display is set to is a minute).
const EVERY: f64 = 30.0;

#[derive(Default)]
pub struct Awake { told: Option<f64> }

impl Awake {
    /// Whether it's time to say so. `used`: a button or a stick was, this frame.
    pub fn due(&mut self, used: bool, now: f64) -> bool {
        let due = used && self.told.is_none_or(|t| now - t >= EVERY);
        if due { self.told = Some(now); }
        due
    }
}

#[cfg(windows)]
pub fn tell() {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn SetThreadExecutionState(flags: u32) -> u32; }
    // ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED, once: the idle timers start again.
    unsafe { SetThreadExecutionState(1 | 2); }
}

#[cfg(target_os = "macos")]
pub fn tell() {
    use objc::{class, msg_send, runtime::Object, sel, sel_impl};
    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" { fn IOPMAssertionDeclareUserActivity(name: *mut Object, kind: u32, id: *mut u32) -> i32; }
    // (The same assertion each time, or each call would add one.)
    static ID: std::sync::Mutex<u32> = std::sync::Mutex::new(0);
    let mut id = ID.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let name: *mut Object = msg_send![class!(NSString), stringWithUTF8String: c"Playing with a controller".as_ptr()];
        // (kIOPMUserActiveLocal)
        IOPMAssertionDeclareUserActivity(name, 0, &mut *id);
    }
}

/// Desktops differ here; xdg-screensaver knows them. Without it nothing happens. (In Steam's
/// Gaming Mode Steam sees the controller itself.)
#[cfg(target_os = "linux")]
pub fn tell() {
    std::thread::spawn(|| {
        let _ = std::process::Command::new("xdg-screensaver").arg("reset").env_remove("LD_PRELOAD")
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    });
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn tell() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_while_the_controller_is_used_and_not_every_frame() {
        let mut a = Awake::default();
        let mut told = |used: bool, from: usize, seconds: usize| (from * 60..(from + seconds) * 60).filter(|f| a.due(used, *f as f64 / 60.0)).count();
        assert_eq!(told(false, 0, 100), 0);
        assert_eq!(told(true, 100, 100), 4);
        assert_eq!(told(false, 200, 1000), 0, "put down");
        assert_eq!(told(true, 1200, 1), 1, "and at once when it's picked up again");
    }
}
