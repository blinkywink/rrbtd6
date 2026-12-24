//! Reading controllers (gilrs) on a thread of its own: looking for pads, waiting for them and the
//! time gilrs takes to start cost the game nothing. The game's frame only empties `INBOX`.
use super::pad::Event;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

static INBOX: Mutex<Vec<Event>> = Mutex::new(Vec::new());
static WAITING: AtomicBool = AtomicBool::new(false);

fn push(event: Event) {
    let mut inbox = INBOX.lock().unwrap_or_else(|e| e.into_inner());
    add(&mut inbox, event);
    WAITING.store(true, Ordering::Release);
}

/// Adds an event. A stick that moves while the game is busy (a map loading) keeps only a few places, so the list
/// stays short: each time it was pushed out how far it went and where it is by now, and each time it came back.
pub(super) fn add(inbox: &mut Vec<Event>, event: Event) {
    if let Event::Axis { pad, axis, value } = event {
        let moves = inbox.iter().rposition(|e| !matches!(e, Event::Axis { .. })).map_or(0, |i| i + 1);
        let mut old = (moves..inbox.len()).rev().filter_map(|i| match inbox[i] { Event::Axis { pad: p, axis: a, value } if p == pad && a == axis => Some((i, value)), _ => None });
        let (last, before) = (old.next(), old.next());
        let furthest = last.zip(before).filter(|((_, l), (_, b))| axis.same(*l, *b) && b.abs() > l.abs()).map(|(_, b)| b);
        if let Some((i, was)) = last {
            if !axis.same(was, value) {
                // (Back again: how far it went is enough.)
                if furthest.is_some() { inbox.remove(i); }
            } else if let Some((far, most)) = furthest {
                if value.abs() >= most.abs() { inbox[far] = event; inbox.remove(i); } else { inbox[i] = event; }
                return;
            } else if value.abs() >= was.abs() || axis.side(value).is_none_or(|s| s == 0) {
                inbox[i] = event;
                return;
            }
        }
    }
    inbox.push(event);
}

/// The events since the last call; without any, one look at a flag.
pub fn take() -> Vec<Event> {
    if !WAITING.swap(false, Ordering::Acquire) { return Vec::new(); }
    std::mem::take(&mut *INBOX.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Starts the thread, once. RRBTD6_NO_GAMEPAD=1: never.
pub fn start() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        if std::env::var_os("RRBTD6_NO_GAMEPAD").is_some() { return; }
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        if let Err(error) = std::thread::Builder::new().name("controllers".into()).spawn(backend::run) {
            eprintln!("controllers: {error}");
        }
    });
}

/// The pads SDL is told to leave alone, as "0xVVVV/0xPPPP,..." or "@file" holding that. Steam sets
/// it for the real pads it already passes on as a virtual one.
fn parse_ids(value: &str) -> Vec<(u16, u16)> {
    let text = match value.strip_prefix('@') { Some(path) => std::fs::read_to_string(path).unwrap_or_default(), None => value.to_owned() };
    let hex = |s: &str| { let s = s.trim(); u16::from_str_radix(s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s), 16).ok() };
    text.split([',', '\n']).filter_map(|pair| { let (v, p) = pair.split_once('/')?; Some((hex(v)?, hex(p)?)) }).collect()
}

/// Whether SDL_GAMECONTROLLER_IGNORE_DEVICES / _EXCEPT leave out the pad with these USB ids.
#[cfg_attr(not(any(windows, target_os = "macos", target_os = "linux")), allow(dead_code))]
fn ignored(ids: Option<(u16, u16)>, ignore: Option<&str>, except: Option<&str>) -> bool {
    let Some(ids) = ids else { return false };
    ignore.is_some_and(|v| parse_ids(v).contains(&ids))
        || except.map(parse_ids).is_some_and(|keep| !keep.is_empty() && !keep.contains(&ids))
}

/// Whether this is something held in two hands and not a flight stick, a throttle, pedals or a wheel:
/// those count as controllers too, and one that rests off its centre would drag the cursor along.
/// `known`: SDL's list has it (or the player gave it a mapping in SDL_GAMECONTROLLERCONFIG).
/// `parts`: the system calls it a gamepad itself: it says which of its buttons are A and B, and which stick is the left one.
#[cfg_attr(not(any(windows, target_os = "macos", target_os = "linux")), allow(dead_code))]
fn playable(known: bool, parts: bool) -> bool {
    // (macOS only numbers a device's buttons, so any joystick seems to have an A.)
    known || parts && !cfg!(target_os = "macos")
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
mod backend {
    use super::super::pad::{Axis, Button, Event};
    use gilrs::ev::filter::{Filter, axis_dpad_to_button};
    use gilrs::{EventType, GamepadId, Gilrs, GilrsBuilder};

    fn button(b: gilrs::Button) -> Option<Button> {
        use gilrs::Button as G;
        Some(match b {
            G::South => Button::South, G::East => Button::East, G::West => Button::West, G::North => Button::North,
            G::LeftTrigger => Button::L1, G::RightTrigger => Button::R1, G::LeftTrigger2 => Button::L2, G::RightTrigger2 => Button::R2,
            G::Select => Button::Select, G::Start => Button::Start, G::LeftThumb => Button::L3, G::RightThumb => Button::R3,
            G::DPadUp => Button::Up, G::DPadRight => Button::Right, G::DPadDown => Button::Down, G::DPadLeft => Button::Left,
            _ => return None,
        })
    }

    fn axis(a: gilrs::Axis) -> Option<Axis> {
        use gilrs::Axis as G;
        Some(match a {
            G::LeftStickX => Axis::LeftX, G::LeftStickY => Axis::LeftY, G::RightStickX => Axis::RightX, G::RightStickY => Axis::RightY,
            _ => return None,
        })
    }

    fn skip(gilrs: &Gilrs, id: GamepadId) -> bool {
        let env = |name: &str| std::env::var(name).ok();
        let pad = gilrs.gamepad(id);
        super::ignored(pad.vendor_id().zip(pad.product_id()),
            env("SDL_GAMECONTROLLER_IGNORE_DEVICES").as_deref(), env("SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT").as_deref())
    }

    fn connected(gilrs: &Gilrs, id: GamepadId) {
        if skip(gilrs, id) { return; }
        let pad = gilrs.gamepad(id);
        // (On Windows gilrs gives any joystick's second button the name South. What Windows itself
        // calls a gamepad has no id of its own there.)
        let parts = if cfg!(windows) { pad.uuid() == [0; 16] } else { pad.button_code(gilrs::Button::South).is_some() && pad.button_code(gilrs::Button::East).is_some() && pad.axis_code(gilrs::Axis::LeftStickX).is_some() };
        if !super::playable(pad.mapping_source() == gilrs::MappingSource::SdlMappings, parts) {
            eprintln!("controllers: {} isn't a gamepad we know, left alone (SDL_GAMECONTROLLERCONFIG can hold a mapping for it)", pad.name());
            return;
        }
        eprintln!("controllers: {} connected", pad.name());
        super::push(Event::Connected { pad: id.into() });
    }

    /// However this thread ends (a bug in a driver's numbers must not take the game with it), its
    /// pads are gone, so nothing stays held.
    struct Unplug;
    impl Drop for Unplug {
        fn drop(&mut self) { for pad in 0..64 { super::push(Event::Disconnected { pad }); } }
    }

    pub fn run() {
        let _unplug = Unplug;
        // (Our own dead zone, per stick and adjustable, in place of gilrs's filters; only the one
        // that turns a D-pad reported as axes into buttons is kept.)
        let mut gilrs = match GilrsBuilder::new().with_default_filters(false).set_update_state(false).with_force_feedback(false).build() {
            Ok(g) => g,
            Err(error) => { eprintln!("controllers: not available: {error}"); return; }
        };
        for id in gilrs.gamepads().map(|(id, _)| id).collect::<Vec<_>>() { connected(&gilrs, id); }
        loop {
            let event = gilrs.next_event_blocking(Some(std::time::Duration::from_millis(500)));
            let Some(event) = event.filter_ev(&axis_dpad_to_button, &mut gilrs) else { continue };
            gilrs.update(&event);
            let pad = usize::from(event.id);
            // (Events of a pad that was left out go nowhere: `Pads` doesn't know it.)
            match event.event {
                EventType::Connected => connected(&gilrs, event.id),
                EventType::Disconnected => super::push(Event::Disconnected { pad }),
                EventType::ButtonPressed(b, _) => if let Some(button) = button(b) { super::push(Event::Button { pad, button, down: true }); },
                EventType::ButtonReleased(b, _) => if let Some(button) = button(b) { super::push(Event::Button { pad, button, down: false }); },
                EventType::ButtonChanged(gilrs::Button::LeftTrigger2, value, _) => super::push(Event::Axis { pad, axis: Axis::L2, value }),
                EventType::ButtonChanged(gilrs::Button::RightTrigger2, value, _) => super::push(Event::Axis { pad, axis: Axis::R2, value }),
                EventType::AxisChanged(a, value, _) => if let Some(axis) = axis(a) { super::push(Event::Axis { pad, axis, value }); },
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::pad::Axis;
    use super::*;

    #[test]
    fn pads_that_steam_passes_on_are_left_out() {
        let list = Some("0x28de/0x1205,0x054C/0x0ce6, 0x2dc8/0x3106,");
        assert!(ignored(Some((0x28de, 0x1205)), list, None));
        assert!(ignored(Some((0x054c, 0x0ce6)), list, None));
        assert!(!ignored(Some((0x28de, 0x11ff)), list, None), "Steam's own pad stays");
        assert!(!ignored(None, list, None), "a pad without ids stays");
        assert!(ignored(Some((1, 2)), None, Some("0x28de/0x11ff")));
        assert!(!ignored(Some((0x28de, 0x11ff)), None, Some("0x28de/0x11ff")));
        for junk in ["", "nonsense", "0x12", "/", "0xZZZZ/0x1", "@/no/such/file", "99999/1"] {
            assert!(!ignored(Some((1, 1)), Some(junk), Some(junk)), "{junk}");
        }
    }

    #[test]
    fn flight_sticks_and_wheels_are_left_alone() {
        assert!(playable(true, false) && playable(true, true));
        assert!(!playable(false, false));
        assert_eq!(playable(false, true), !cfg!(target_os = "macos"));
        // One that isn't announced moves nothing, wherever its axes rest.
        let mut pads = super::super::pad::Pads::default();
        for axis in [Axis::LeftX, Axis::LeftY, Axis::RightY] { pads.apply(Event::Axis { pad: 3, axis, value: -1.0 }); }
        assert!(!pads.connected() && !pads.used && pads.left() == macroquad::math::Vec2::ZERO);
    }

    #[test]
    fn a_stick_moving_while_the_game_is_busy_keeps_only_its_last_place() {
        let mut inbox = Vec::new();
        let press = Event::Button { pad: 0, button: super::super::pad::Button::South, down: true };
        let at = |pad, value| Event::Axis { pad, axis: Axis::LeftX, value };
        for i in 0..1000 { add(&mut inbox, at(0, 0.501 + i as f32 / 2100.0)); add(&mut inbox, at(1, 0.4)); }
        add(&mut inbox, press);
        add(&mut inbox, at(0, 0.0));
        assert_eq!(inbox, vec![at(0, 0.501 + 999.0 / 2100.0), at(1, 0.4), press, at(0, 0.0)], "and the order around a press is kept");
        // Pushed and let go again: both are kept, or the push would never have been.
        for axis in [Axis::LeftY, Axis::R2] {
            let mut inbox = Vec::new();
            for _ in 0..3 { for i in (0..=50).chain((0..50).rev()) { add(&mut inbox, Event::Axis { pad: 0, axis, value: i as f32 / 50.0 }); } }
            let pushes = inbox.windows(2).filter(|w| matches!(w, [Event::Axis { value: a, .. }, Event::Axis { value: b, .. }] if !axis.same(*b, 0.0) && axis.same(*b, 1.0) && !axis.same(*a, 1.0))).count();
            let far = inbox.iter().filter(|e| matches!(e, Event::Axis { value: 1.0, .. })).count();
            assert_eq!((pushes, far, inbox.len() < 20), (3, 3, true), "{axis:?} {inbox:?}");
        }
    }
}
