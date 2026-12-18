//! macOS: a room link (rrbtd6://join/<code>) clicked in a browser opens the app with an Apple
//! Event ("GURL"), not a command-line argument. Before anything else, on the main thread, the
//! launcher takes that event: it sets up the application, listens for the link (or for the plain
//! "open the app" event, so a normal start doesn't wait), and hands the link on to the game.
use std::ffi::{c_char, c_void, CStr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

type Id = *mut c_void;
type Sel = *mut c_void;

// Two frameworks need two #[link] attributes; clippy reads them as one repeated attribute.
#[allow(clippy::duplicated_attributes)]
#[link(name = "AppKit", kind = "framework")]
#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_allocateClassPair(superclass: Id, name: *const c_char, extra: usize) -> Id;
    fn objc_registerClassPair(class: Id);
    fn class_addMethod(class: Id, sel: Sel, imp: *const c_void, types: *const c_char) -> bool;
    fn objc_msgSend();
    static NSDefaultRunLoopMode: Id;
}

/// What the Apple Events said: the link, and whether the app's start event has come.
static LINK: Mutex<(Option<String>, bool)> = Mutex::new((None, false));

const fn four(code: &[u8; 4]) -> u32 { u32::from_be_bytes(*code) }

unsafe fn class(name: &CStr) -> Id { unsafe { objc_getClass(name.as_ptr()) } }
unsafe fn sel(name: &CStr) -> Sel { unsafe { sel_registerName(name.as_ptr()) } }
unsafe fn send0(target: Id, s: Sel) -> Id {
    unsafe {
        let f: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        f(target, s)
    }
}

/// -handleURL:withReplyEvent: ("GURL"): the link is the event's direct object, a string.
extern "C" fn handle_url(_this: Id, _cmd: Sel, event: Id, _reply: Id) {
    unsafe {
        let param: unsafe extern "C" fn(Id, Sel, u32) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        let descriptor = param(event, sel(c"paramDescriptorForKeyword:"), four(b"----"));
        if descriptor.is_null() { return; }
        let string = send0(descriptor, sel(c"stringValue"));
        if string.is_null() { return; }
        let utf8 = send0(string, sel(c"UTF8String")) as *const c_char;
        if utf8.is_null() { return; }
        let link = CStr::from_ptr(utf8).to_string_lossy().into_owned();
        if let Ok(mut l) = LINK.lock() { l.0 = Some(link); l.1 = true; }
    }
}
/// -handleOpen:withReplyEvent: ("oapp"): started normally, no link coming.
extern "C" fn handle_open(_this: Id, _cmd: Sel, _event: Id, _reply: Id) {
    if let Ok(mut l) = LINK.lock() { l.1 = true; }
}

/// The room link the app was opened with, if any (waits at most `wait` for the start events).
pub fn launch_link(wait: Duration) -> Option<String> {
    unsafe {
        let app = send0(class(c"NSApplication"), sel(c"sharedApplication"));
        let handler_class = objc_allocateClassPair(class(c"NSObject"), c"RRBTD6LinkHandler".as_ptr(), 0);
        if handler_class.is_null() { return None; }
        class_addMethod(handler_class, sel(c"handleURL:withReplyEvent:"), handle_url as *const c_void, c"v@:@@".as_ptr());
        class_addMethod(handler_class, sel(c"handleOpen:withReplyEvent:"), handle_open as *const c_void, c"v@:@@".as_ptr());
        objc_registerClassPair(handler_class);
        let handler = send0(send0(handler_class, sel(c"alloc")), sel(c"init"));
        let manager = send0(class(c"NSAppleEventManager"), sel(c"sharedAppleEventManager"));
        let set: unsafe extern "C" fn(Id, Sel, Id, Sel, u32, u32) = std::mem::transmute(objc_msgSend as *const c_void);
        let set_handler = sel(c"setEventHandler:andSelector:forEventClass:andEventID:");
        set(manager, set_handler, handler, sel(c"handleURL:withReplyEvent:"), four(b"GURL"), four(b"GURL"));
        send0(app, sel(c"finishLaunching"));
        // (After finishLaunching: AppKit sets its own handler for the start event there.)
        set(manager, set_handler, handler, sel(c"handleOpen:withReplyEvent:"), four(b"aevt"), four(b"oapp"));
        let next: unsafe extern "C" fn(Id, Sel, u64, Id, Id, i8) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        let date: unsafe extern "C" fn(Id, Sel, f64) -> Id = std::mem::transmute(objc_msgSend as *const c_void);
        let send_event: unsafe extern "C" fn(Id, Sel, Id) = std::mem::transmute(objc_msgSend as *const c_void);
        let began = Instant::now();
        while began.elapsed() < wait && !LINK.lock().map_or(true, |l| l.1) {
            let until = date(class(c"NSDate"), sel(c"dateWithTimeIntervalSinceNow:"), 0.05);
            let event = next(app, sel(c"nextEventMatchingMask:untilDate:inMode:dequeue:"), u64::MAX, until, NSDefaultRunLoopMode, 1);
            if !event.is_null() { send_event(app, sel(c"sendEvent:"), event); }
        }
        LINK.lock().ok().and_then(|l| l.0.clone())
    }
}
