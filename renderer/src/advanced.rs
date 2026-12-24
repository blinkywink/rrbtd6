//! Settings > Accessibility: the original AccessibilitySettingsUI options (effects scale, ambient
//! map effects, stereoscopic, range circle style, tower snapping, numerical ability timers, cash
//! spent tracker; not memory optimization), then our own (not in BTD6, see DEVIATIONS.md): frame
//! rate, vsync, render scale and sharpening, anti-aliasing, window size and an FPS counter in
//! the window title. Stored in settings.json "advanced".

use serde::{Deserialize, Serialize};

/// FPS limit stops on its slider (0: unlimited, last).
pub const FPS_CAPS: [u32; 9] = [30, 60, 90, 120, 144, 165, 240, 360, 0];
/// MSAA sample count stops.
pub const MSAA: [i32; 4] = [1, 2, 4, 8];
/// Window Size presets (16:9); only those that fit the monitor are offered, plus its own size.
pub const WINDOW_SIZES: [[u32; 2]; 5] = [[1280, 720], [1600, 900], [1920, 1080], [2560, 1440], [3840, 2160]];
/// Render scale range (fraction of native); above native costs speed for little gain.
pub const SCALE_MIN: f32 = 0.2;
/// Rows left out at the top of the menu on this system (macOS: Show FPS, because a Mac window
/// shows no title for it to go in), so the menu's row numbers still map to the right settings.
const ROW_OFFSET: usize = if cfg!(target_os = "macos") { 1 } else { 0 };
/// The controller's rows come after ours, from this one (controller/rows.rs has them and saves them).
const CONTROLLER: usize = 27;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Advanced {
    // The original's (AccessibilitySettingsUI).
    /// EffectScaleControl: 0..=1.
    pub effects_scale: f32,
    pub ambient_fx: bool,
    /// StereoScaleControl: 0..=1.
    pub stereo: f32,
    /// AccessibleRangeCircles: 0 Default, 1 High Contrast, 2 Colour Blind, 3 both.
    pub range_circle: u8,
    pub tower_snapping: bool,
    pub numerical_timers: bool,
    pub cash_spent: bool,
    // Ours.
    /// The frame rate in the window's title bar.
    pub show_fps: bool,
    /// Frames per second limit, 0 for none.
    pub fps_cap: u32,
    /// Wait for the display's refresh (applies on the next launch).
    pub vsync: bool,
    /// The 3D view is drawn at this fraction of the window's resolution, then scaled to it.
    pub render_scale: f32,
    /// Contrast-adaptive sharpening when the 3D view is scaled (FSR's RCAS idea).
    pub sharpen: bool,
    /// Multisample anti-aliasing samples (applies on the next launch).
    pub msaa: i32,
    /// Main menu: hide the boss event button on the right.
    pub hide_boss: bool,
    /// Start at the main menu, skipping the splash, loading and title screens.
    pub skip_startup: bool,
    pub hide_double_cash:bool,
    pub hide_fast_track:bool,
    pub show_mods:bool,
    /// 58.0's all-mods switch (ModRegistry.AllModsOn, unticked): no mod applies, each mod's own
    /// enabled state is kept (`modding::enabled`).
    pub all_mods_off:bool,
    /// Main menu: hide the Mailbox button.
    pub hide_mailbox:bool,
    pub double_cash_enabled:bool,
    pub fast_track_enabled:bool,
    /// Fill the current monitor without changing its display mode (also toggled with F11).
    pub fullscreen: bool,
    /// The window's size (a Window Size preset), applied at start and when chosen; None leaves
    /// the window as it is.
    pub window_size: Option<[u32; 2]>,
    /// 30 FPS at most while the window is behind another one (always while minimized).
    pub background_cap: bool,
    /// In game: the performance stats panel under the lives and cash (perf_overlay.rs).
    pub perf_overlay: bool,
    /// In game: each shop tower shows its hotkey in the button's top-right corner (ours; DEVIATIONS.md).
    pub shop_hotkeys: bool,
    /// Download newer versions of installed mods in the background (ours; DEVIATIONS.md 7, mod_updates.rs).
    pub auto_update_mods: bool,
    // The game's Extras (ExtraSettingsUI; ProfileModel bigBloonsActive ... smallBossesActive,
    // saved per player like the game's profile). Display only: docs/dev/research/size-modes.md.
    pub big_bloons: bool,
    pub small_bloons: bool,
    pub big_towers: bool,
    pub small_towers: bool,
    pub small_bosses: bool,
    /// Ours (DEVIATIONS.md): the display scales the Extras set (GameModel.globalBloonScale,
    /// globalBossBloonScale, globalTowerScale), freely set from SIZE_MIN to SIZE_MAX.
    pub bloon_scale: f32,
    pub boss_scale: f32,
    pub tower_scale: f32,
    /// Map select: the mouse wheel turns the pages (not in BTD6; docs/DEVIATIONS.md).
    pub map_wheel: bool,
    /// Silence the game while its window is unfocused or minimized (saved volumes untouched).
    pub mute_background: bool,
    /// Single player: open the pause menu when the window loses focus or is minimized.
    pub pause_unfocused: bool,
    /// Co-op: show the other players' custom profile pictures (ours; DEVIATIONS.md). Off: the default art.
    pub other_pictures: bool,
    /// Map select: the Custom Match button (ours; DEVIATIONS.md). Off hides it.
    pub custom_match_button: bool,
    /// Map Decorations (ours; DEVIATIONS.md): a DECORATIONS index, the holiday event whose map
    /// and home island decorations show (Auto: by today's date). Display only, per player.
    pub decorations: u8,
    /// The first version's setting (2026-12-18, an index into None, Christmas, Halloween, Easter,
    /// Fireworks): read once into `decorations`, never written.
    #[serde(skip_serializing)]
    pub map_decorations: Option<u8>,
}

/// render3d::set_decorations: the event comes from today's date (`calendar_event`).
pub const AUTO_EVENT: u8 = u8::MAX;
/// Map Decorations options: label, BTD6 EventName (None 0, Halloween 1, Christmas 2, Easter 4,
/// Fireworks 5, FourthOfJuly 6, BastilleDay 7; MapLoader.CheckAndLoadHolidaySkins,
/// export_model.py EVENT_SETTINGS) or AUTO_EVENT.
pub const DECORATIONS: [(&str, u8); 8] = [("Auto (calendar)", AUTO_EVENT), ("Off", 0), ("Halloween", 1), ("Christmas", 2),
    ("Easter", 4), ("Fireworks / New Year", 5), ("4th of July", 6), ("Bastille Day", 7)];

/// Easter Sunday of `year` (Gregorian; the anonymous Meeus/Jones/Butcher computus): (month, day).
pub fn easter(year: i32) -> (u32, u32) {
    let (a, b, c) = (year % 19, year / 100, year % 100);
    let (d, e) = (b / 4, b % 4);
    let g = (8 * b + 13) / 25;
    let h = (19 * a + b - d - g + 15) % 30;
    let (i, k) = (c / 4, c % 4);
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 19 * l) / 433;
    let month = (h + l - 7 * m + 90) / 25;
    let day = (h + l - 7 * m + 33 * month + 19) % 32;
    (month as u32, day as u32)
}

/// Day of the year (1 = 1 January) of a date.
fn day_of_year(year: i32, month: u32, day: u32) -> u32 {
    const BEFORE: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    BEFORE[(month.clamp(1, 12) - 1) as usize] + day + u32::from(leap && month > 2)
}

/// The BTD6 EventName Map Decorations' Auto picks for a date (ours, DEVIATIONS.md). NinjaKiwi
/// turns these on from its servers; these windows follow its past events, not its schedule:
/// - Halloween 19 Oct - 2 Nov (the 2025 Halloween Collection Event, 19 Oct - 2 Nov 2025:
///   https://www.bloonswiki.com/Collection_Event_(BTD6)).
/// - Christmas 15 Dec - 5 Jan (the 2026 holiday Collection Event runs 23 Dec - 12 Jan:
///   https://bloon.games/btd6-events/btd6-collection-event/; the skin covers the New Year, as
///   BTD6 has no New Year skin: its Fireworks skin is the July one).
/// - Easter: from 13 days before Easter Sunday to the day after (Easter 2025 ran 7 - 21 April
///   for Easter Sunday 20 April 2025: bloonswiki.com, above).
/// - Fourth of July 1 - 7 July, Bastille Day 8 - 15 July (the Fireworks Collection Event runs
///   "early-mid July", for the national holidays celebrated with fireworks: bloonswiki.com, above;
///   the July 2025 fireworks Odyssey ran 3 - 9 July).
pub fn calendar_event(year: i32, month: u32, day: u32) -> u8 {
    let (em, ed) = easter(year);
    let (today, sunday) = (day_of_year(year, month, day), day_of_year(year, em, ed));
    match (month, day) {
        (10, 19..) | (11, ..=2) => 1,
        (12, 15..) | (1, ..=5) => 2,
        (7, 1..=7) => 6,
        (7, 8..=15) => 7,
        _ if today + 13 >= sunday && today <= sunday + 1 => 4,
        _ => 0,
    }
}

/// The computer's local date (DateTime.Now): year, month, day.
pub fn local_date() -> (i32, u32, u32) {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime { year: u16, month: u16, dow: u16, day: u16, hour: u16, minute: u16, second: u16, ms: u16 }
        unsafe extern "system" { fn GetLocalTime(t: *mut SystemTime); }
        let mut t = SystemTime { year: 0, month: 0, dow: 0, day: 0, hour: 0, minute: 0, second: 0, ms: 0 };
        unsafe { GetLocalTime(&mut t) };
        (t.year as i32, t.month as u32, t.day as u32)
    }
    #[cfg(unix)]
    {
        #[repr(C)]
        struct Tm { sec: i32, min: i32, hour: i32, mday: i32, mon: i32, year: i32, wday: i32, yday: i32, isdst: i32, gmtoff: i64, zone: *const i8 }
        unsafe extern "C" { fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm; }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let mut tm = Tm { sec: 0, min: 0, hour: 0, mday: 0, mon: 0, year: 0, wday: 0, yday: 0, isdst: 0, gmtoff: 0, zone: std::ptr::null() };
        unsafe { localtime_r(&now, &mut tm) };
        (tm.year + 1900, tm.mon as u32 + 1, tm.mday as u32)
    }
    #[cfg(not(any(windows, unix)))]
    {
        // (UTC: days since 1970-01-01 to a civil date, Howard Hinnant's algorithm.)
        let z = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400) as i64 + 719468;
        let (era, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let (d, m) = ((doy - (153 * mp + 2) / 5 + 1) as u32, if mp < 10 { mp + 3 } else { mp - 9 } as u32);
        ((yoe + era * 400 + i64::from(m <= 2)) as i32, m, d)
    }
}

/// UI.LoadGameEnumerator (VERIFIED-DECOMP @0x180841fd0, Constants big/small...Scale): Big x2.0,
/// Small x0.5 (both on: x1.0), Small Bosses x0.4.
pub const BIG_SCALE: f32 = 2.0;
pub const SMALL_SCALE: f32 = 0.5;
pub const SMALL_BOSSES_SCALE: f32 = 0.4;
/// Our size sliders' range.
pub const SIZE_MIN: f32 = 0.25;
pub const SIZE_MAX: f32 = 3.0;

impl Default for Advanced {
    fn default() -> Self {
        Self {
            effects_scale: 1.0,
            ambient_fx: true,
            stereo: 1.0,
            range_circle: 0,
            tower_snapping: false, // AccessibilitySettings ctor sets only ambientMapEffectsEnabled; snapping starts off
            numerical_timers: false,
            cash_spent: false,
            // (A new install: 60 FPS, the Mods button shown.)
            show_fps: false, fps_cap: 60, vsync: true, render_scale: 1.0, sharpen: true, msaa: 4,
            hide_boss: false, skip_startup: false,hide_double_cash:false,hide_fast_track:false,
            show_mods:true,all_mods_off:false,hide_mailbox:false,double_cash_enabled:false,fast_track_enabled:false,
            fullscreen:false, window_size: None, background_cap: true, perf_overlay: false, shop_hotkeys: false, auto_update_mods: true,
            big_bloons: false, small_bloons: false, big_towers: false, small_towers: false, small_bosses: false,
            bloon_scale: 1.0, boss_scale: 1.0, tower_scale: 1.0, map_wheel: false, mute_background: false, pause_unfocused: false, other_pictures: true, custom_match_button: true, decorations: 0, map_decorations: None }
    }
}

/// One of our settings rows: an on/off toggle, a slider (position 0..=1, value text, stop
/// count: 0 for continuous), or a dropdown (selected option, the options); each with a
/// description.
pub enum Row {
    Toggle(&'static str, bool, &'static str),
    Slider(&'static str, f32, String, #[allow(dead_code)] usize, &'static str),
    Dropdown(&'static str, usize, Vec<String>, &'static str),
}

fn stop_t(i: usize, n: usize) -> f32 {
    i as f32 / (n - 1).max(1) as f32
}

fn size_t(v: f32) -> f32 {
    ((v - SIZE_MIN) / (SIZE_MAX - SIZE_MIN)).clamp(0.0, 1.0)
}

/// A size slider's value at `t`, in 0.05 steps (1.0, 0.5, 2.0 and 0.4 all on a step).
fn size_of(t: f32) -> f32 {
    ((SIZE_MIN + t.clamp(0.0, 1.0) * (SIZE_MAX - SIZE_MIN)) * 20.0).round() / 20.0
}

fn size_label(v: f32) -> String {
    format!("{v:.2}x")
}

fn stop_of(t: f32, n: usize) -> usize {
    (t.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize
}

impl Advanced {
    pub fn load(settings: &serde_json::Value) -> Self {
        let mut a: Self = serde_json::from_value(settings["advanced"].clone()).unwrap_or_default();
        a.render_scale = a.render_scale.clamp(SCALE_MIN, 1.0);
        a.effects_scale = a.effects_scale.clamp(0.0, 1.0);
        a.stereo = a.stereo.clamp(0.0, 1.0);
        a.range_circle = a.range_circle.min(3);
        for v in [&mut a.bloon_scale, &mut a.boss_scale, &mut a.tower_scale] {
            *v = if v.is_finite() { v.clamp(SIZE_MIN, SIZE_MAX) } else { 1.0 };
        }
        // Migrate the old three-way setting, respecting an explicitly saved toggle.
        if settings["advanced"]["fullscreen"].is_null() {
            a.fullscreen = matches!(settings["advanced"]["window_mode"].as_u64(), Some(1 | 2));
        }
        // The first Map Decorations setting (None, Christmas, Halloween, Easter, Fireworks; its
        // None was the default, so it becomes Auto) when the new one isn't saved yet.
        if let Some(old) = a.map_decorations.take()
            && settings["advanced"]["decorations"].is_null() {
                a.decorations = [0, 3, 2, 4, 5].get(old as usize).copied().unwrap_or(0);
            }
        // (Screenshots: RRBTD6_DECORATIONS=<DECORATIONS index> under RRBTD6_AUTOTEST.)
        if std::env::var_os("RRBTD6_AUTOTEST").is_some()
            && let Some(k) = std::env::var("RRBTD6_DECORATIONS").ok().and_then(|v| v.parse::<u8>().ok()) {
                a.decorations = k;
            }
        a.disable_hidden_features();
        // `--bench`: no frame cap, no vsync (as the real game's perf mode).
        if crate::bench::args().is_some() {
            a.fps_cap = 0;
            a.vsync = false;
        }
        a
    }

    /// Whether losing focus pauses the match: never in co-op, nor under a test or recording harness.
    pub fn pauses_unfocused(&self, coop: bool, harness: bool) -> bool {
        self.pause_unfocused && !coop && !harness
    }

    pub fn disable_hidden_features(&mut self){
        if self.hide_double_cash{self.double_cash_enabled=false;}
        if self.hide_fast_track{self.fast_track_enabled=false;}
        crate::custom_picture::set_show_others(self.other_pictures);
        if self.decorations as usize >= DECORATIONS.len() { self.decorations = 0; }
        crate::render3d::set_decorations(DECORATIONS[self.decorations as usize].1);
    }

    /// The main menu event kinds turned off.
    pub fn hidden_events(&self) -> Vec<crate::frontend::home_events::EventKind> {
        use crate::frontend::home_events::EventKind as K;
        [(self.hide_boss, K::Boss)]
            .into_iter().filter(|(on, _)| *on).map(|(_, k)| k).collect()
    }

    pub fn rows(&self) -> Vec<Row> {
        let fps_i = FPS_CAPS.iter().position(|&c| c == self.fps_cap).unwrap_or(FPS_CAPS.len() - 1);
        let msaa_i = MSAA.iter().position(|&c| c == self.msaa).unwrap_or(2);
        let mut rows = vec![
            Row::Toggle("Show FPS", self.show_fps, "Show the frame rate in the window's title bar."),
            Row::Slider("FPS Limit", stop_t(fps_i, FPS_CAPS.len()),
                if self.fps_cap == 0 { "Unlimited".into() } else { self.fps_cap.to_string() }, FPS_CAPS.len(),
                "Caps how many frames are drawn each second. Lower limits save power and keep fans quiet."),
            Row::Toggle("VSync", self.vsync, "Wait for the display's refresh to avoid tearing. Applies after a restart."),
            Row::Slider("Render Scale", (self.render_scale - SCALE_MIN) / (1.0 - SCALE_MIN),
                format!("{}%", (self.render_scale * 100.0).round()), 0,
                "Draws the 3D view at a fraction of the window's resolution, then scales it up. Lower is faster."),
            Row::Toggle("Sharpening", self.sharpen, "Sharpens the 3D view when Render Scale is below 100%."),
            Row::Slider("Anti-aliasing", stop_t(msaa_i, MSAA.len()),
                if self.msaa <= 1 { "Off".into() } else { format!("{}x", self.msaa) }, MSAA.len(),
                "Smooths jagged edges. Higher costs more. Applies after a restart."),
            Row::Toggle("Hide Boss Button", self.hide_boss, "Hides the boss event button on the right of the main menu."),
            Row::Toggle("Skip Startup Screen", self.skip_startup, "Skip the splash, loading and opening animation: go straight to the title screen with the Start button."),
            Row::Toggle("Hide Double Cash Button",self.hide_double_cash,"Turns Double Cash off, then hides its control."),
            Row::Toggle("Hide Fast Track Button",self.hide_fast_track,"Turns Fast Track off, then hides its control."),
            Row::Toggle("Fullscreen", self.fullscreen,
                "Fill the screen. You can also press F11 to switch fullscreen on or off."),
            Row::Toggle("Show Mods Button",self.show_mods,"Shows the Mods button on the main menu and the Mod Manager button on the map select screen. Hiding the button does not disable installed mods."),
            Row::Toggle("Hide Mailbox Button",self.hide_mailbox,"Hides the Mailbox button on the main menu."),
            {
                // A dropdown, not a slider: a resize mid-drag moved the slider under the cursor.
                let monitor = monitor_size();
                let choices = window_choices(monitor);
                let i = choices.iter().position(|c| *c == self.window_size).unwrap_or(0);
                Row::Dropdown("Window Size", i, choices.iter().map(|c| window_label(*c, monitor)).collect(),
                    "Resizes the window. Only sizes up to your monitor's resolution are offered. Default leaves the window as it is.")
            },
            Row::Toggle("Limit FPS In Background", self.background_cap,
                "Draws at most 30 frames a second while another window is in front. Minimized, the game always does."),
            Row::Toggle("Show Performance Stats", self.perf_overlay,
                "In game, shows frame rate, lows, frame times, CPU and memory use and a frame time graph under your lives and cash."),
            Row::Toggle("Show Hotkeys On Shop", self.shop_hotkeys,
                "In game, shows each tower's hotkey on its shop button. Change the keys in Settings > Hotkeys."),
            Row::Toggle("Auto-update Mods", self.auto_update_mods,
                "Downloads newer versions of mods you added (Content Browser and RustTD6 catalogue mods) in the background. Never during a match or co-op. Mods you made are not touched."),
            Row::Slider("Bloon Size", size_t(self.bloon_scale), size_label(self.bloon_scale), 0,
                "How big bloons and MOAB-class bloons look. Display only. Big Bloons and Small Bloons in Settings > Extras set it."),
            Row::Slider("Boss Size", size_t(self.boss_scale), size_label(self.boss_scale), 0,
                "How big boss bloons look. Display only. Small Bosses in Settings > Extras sets it."),
            Row::Slider("Monkey Size", size_t(self.tower_scale), size_label(self.tower_scale), 0,
                "How big monkeys and heroes look. Display only. Big Monkeys and Small Monkeys in Settings > Extras set it."),
            Row::Toggle("Scroll Maps with Mouse Wheel",self.map_wheel,"On the map select screen, the mouse wheel turns the pages. Off, the wheel does nothing there, as in BTD6."),
            Row::Toggle("Mute in Background",self.mute_background,"Silences the game while its window is unfocused or minimized. Your volume settings are not changed."),
            Row::Toggle("Pause When Unfocused",self.pause_unfocused,"In a single-player match, opens the pause menu when the window loses focus or is minimized. Not in co-op."),
            Row::Toggle("Show Other Players' Custom Pictures",self.other_pictures,"In co-op, shows the custom profile pictures and banners other players chose. Off, you see the default art instead. Yours is always shown to you."),
            Row::Toggle("Custom Match Button",self.custom_match_button,"Shows the Custom Match button on the map select screen: a single-player match with your own rules, map and mods. Off hides it."),
            Row::Dropdown("Map Decorations", self.decorations as usize, DECORATIONS.iter().map(|(l, _)| l.to_string()).collect(),
                "Shows a holiday event's decorations on the maps and the home island, as BTD6 does during that event. Auto follows today's date. Display only: other players see their own choice."),
        ];
        // A Mac window shows no title, so there's nowhere for Show FPS to show it.
        rows.drain(..ROW_OFFSET);
        rows.extend(crate::controller::rows::rows());
        rows
    }

    /// Toggle row `i` clicked.
    pub fn toggle(&mut self, i: usize) {
        match i + ROW_OFFSET {
            0 => self.show_fps = !self.show_fps,
            2 => self.vsync = !self.vsync,
            4 => self.sharpen = !self.sharpen,
            6 => self.hide_boss = !self.hide_boss,
            7 => self.skip_startup = !self.skip_startup,
            8 => self.hide_double_cash= !self.hide_double_cash,
            9 => self.hide_fast_track= !self.hide_fast_track,
            10 => self.fullscreen = !self.fullscreen,
            11 => self.show_mods = !self.show_mods,
            12 => self.hide_mailbox = !self.hide_mailbox,
            14 => self.background_cap = !self.background_cap,
            15 => self.perf_overlay = !self.perf_overlay,
            16 => self.shop_hotkeys = !self.shop_hotkeys,
            17 => self.auto_update_mods = !self.auto_update_mods,
            21 => self.map_wheel = !self.map_wheel,
            22 => self.mute_background = !self.mute_background,
            23 => self.pause_unfocused = !self.pause_unfocused,
            24 => self.other_pictures = !self.other_pictures,
            25 => self.custom_match_button = !self.custom_match_button,
            i => if let Some(i) = i.checked_sub(CONTROLLER) { crate::controller::rows::toggle(i) },
        }
        self.disable_hidden_features();
    }

    /// Slider row `i` moved to `t` (0..=1).
    pub fn slide(&mut self, i: usize, t: f32) {
        match i + ROW_OFFSET {
            1 => self.fps_cap = FPS_CAPS[stop_of(t, FPS_CAPS.len())],
            // 5% steps.
            3 => self.render_scale = ((SCALE_MIN + t.clamp(0.0, 1.0) * (1.0 - SCALE_MIN)) * 20.0).round() / 20.0,
            5 => self.msaa = MSAA[stop_of(t, MSAA.len())],
            18 => self.bloon_scale = size_of(t),
            19 => self.boss_scale = size_of(t),
            20 => self.tower_scale = size_of(t),
            i => if let Some(i) = i.checked_sub(CONTROLLER) { crate::controller::rows::slide(i, t) },
        }
    }

    /// An Extras toggle switched (0 Big Bloons, 1 Small Bloons, 2 Big Monkeys, 3 Small Monkeys,
    /// 4 Small Bosses): sets it and puts that size slider at the game's value for the toggles.
    pub fn toggle_extra(&mut self, k: usize) {
        match k {
            0 => self.big_bloons = !self.big_bloons,
            1 => self.small_bloons = !self.small_bloons,
            2 => self.big_towers = !self.big_towers,
            3 => self.small_towers = !self.small_towers,
            4 => self.small_bosses = !self.small_bosses,
            _ => return,
        }
        let pair = |big: bool, small: bool| (if small { SMALL_SCALE } else { 1.0 }) * (if big { BIG_SCALE } else { 1.0 });
        match k {
            0 | 1 => self.bloon_scale = pair(self.big_bloons, self.small_bloons),
            2 | 3 => self.tower_scale = pair(self.big_towers, self.small_towers),
            _ => self.boss_scale = if self.small_bosses { SMALL_BOSSES_SCALE } else { 1.0 },
        }
    }

    /// The Extras toggles' states, in toggle_extra's order.
    pub fn extras(&self) -> [bool; 5] {
        [self.big_bloons, self.small_bloons, self.big_towers, self.small_towers, self.small_bosses]
    }

    /// Dropdown row `i`: option `k` picked.
    pub fn pick(&mut self, i: usize, k: usize) {
        if let Some(i) = (i + ROW_OFFSET).checked_sub(CONTROLLER) { crate::controller::rows::pick(i, k); }
        if i + ROW_OFFSET == 13
            && let Some(c) = window_choices(monitor_size()).get(k) {
                self.window_size = *c;
            }
        if i + ROW_OFFSET == 26 && k < DECORATIONS.len() {
            self.decorations = k as u8;
            self.disable_hidden_features();
        }
    }
}

/// The primary monitor's resolution (Windows: its display mode in physical pixels, whatever the
/// display scaling and whether the process is DPI aware yet: GetSystemMetrics gave 2048 x 1152 for
/// a 2560 x 1440 monitor at 125% before miniquad's SetProcessDPIAware; macOS: primary display size
/// in logical points, matching `set_window_size`). Elsewhere unknown: every preset is offered then.
pub fn monitor_size() -> Option<[u32; 2]> {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetSystemMetrics(index: i32) -> i32;
            fn EnumDisplaySettingsW(device: *const u16, mode: u32, devmode: *mut u8) -> i32;
        }
        // DEVMODEW: 220 bytes; dmSize (u16) at 68, dmPelsWidth / dmPelsHeight (u32) at 172 / 176.
        let mut mode = [0u8; 220];
        mode[68..70].copy_from_slice(&220u16.to_le_bytes());
        const ENUM_CURRENT_SETTINGS: u32 = u32::MAX;
        if unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, mode.as_mut_ptr()) } != 0 {
            let w = u32::from_le_bytes(mode[172..176].try_into().unwrap());
            let h = u32::from_le_bytes(mode[176..180].try_into().unwrap());
            if w > 0 && h > 0 {
                return Some([w, h]);
            }
        }
        let (w, h) = unsafe { (GetSystemMetrics(0), GetSystemMetrics(1)) };
        if w > 0 && h > 0 {
            return Some([w as u32, h as u32]);
        }
    }
    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreGraphics", kind = "framework")]
        unsafe extern "C" {
            fn CGMainDisplayID() -> u32;
            fn CGDisplayPixelsWide(display: u32) -> usize;
            fn CGDisplayPixelsHigh(display: u32) -> usize;
        }
        let (w, h) = unsafe {
            let id = CGMainDisplayID();
            (CGDisplayPixelsWide(id), CGDisplayPixelsHigh(id))
        };
        if w > 0 && h > 0 {
            return Some([w as u32, h as u32]);
        }
    }
    None
}

/// The Window Size dropdown's options: Default, the presets that fit `monitor`, then the monitor's
/// own size when it isn't one of them.
pub fn window_choices(monitor: Option<[u32; 2]>) -> Vec<Option<[u32; 2]>> {
    let mut v = vec![None];
    v.extend(WINDOW_SIZES.iter().filter(|s| monitor.is_none_or(|m| s[0] <= m[0] && s[1] <= m[1])).map(|s| Some(*s)));
    if let Some(m) = monitor.filter(|m| !WINDOW_SIZES.contains(m)) {
        v.push(Some(m));
    }
    v
}

fn window_label(size: Option<[u32; 2]>, monitor: Option<[u32; 2]>) -> String {
    match size {
        None => "Default".into(),
        Some(s) if Some(s) == monitor => format!("{} x {} (Native)", s[0], s[1]),
        Some(s) => format!("{} x {}", s[0], s[1]),
    }
}

#[cfg(test)]
mod hidden_features_tests{
    use super::*;
    #[test]
    fn the_controllers_rows_come_last(){
        let first=|a:&Advanced|a.rows()[CONTROLLER-ROW_OFFSET..].iter().map(|r|match r{Row::Slider(_,t,..)=>(t*100.0).round() as i32,Row::Toggle(_,on,_)=> -(*on as i32),Row::Dropdown(..)=>7}).take(7).collect::<Vec<_>>();
        let mut a=Advanced::default();
        assert_eq!(a.rows().len(),CONTROLLER-ROW_OFFSET+crate::controller::rows::TITLES.len());
        assert_eq!(first(&a),[50,0,30,40,0,0,7]);
        a.slide(CONTROLLER-ROW_OFFSET,1.0);a.toggle(CONTROLLER+1-ROW_OFFSET);a.pick(CONTROLLER+6-ROW_OFFSET,0);
        assert_eq!(first(&a),[100,-1,30,40,0,0,7]);
        // (Kept with the controller's own settings, not these.)
        assert_eq!(a,Advanced::default());
    }

    #[test]
    fn mailbox_button_shows_by_default_and_hiding_roundtrips(){
        let mut settings=Advanced::default();assert!(!settings.hide_mailbox);
        settings.toggle(12 - ROW_OFFSET);assert!(settings.hide_mailbox);
        assert!(Advanced::load(&serde_json::json!({"advanced":settings})).hide_mailbox);
        assert!(!Advanced::load(&serde_json::json!({"advanced":{}})).hide_mailbox);
    }
    #[test]
    fn mod_auto_update_is_on_by_default_and_roundtrips(){
        let mut settings=Advanced::default();assert!(settings.auto_update_mods);
        assert!(Advanced::load(&serde_json::json!({"advanced":{}})).auto_update_mods);
        settings.toggle(17 - ROW_OFFSET);assert!(!settings.auto_update_mods);
        assert!(!settings.map_wheel);settings.toggle(21 - ROW_OFFSET);assert!(settings.map_wheel);
        assert!(!settings.mute_background&&!settings.pause_unfocused);
        settings.toggle(22 - ROW_OFFSET);settings.toggle(23 - ROW_OFFSET);
        assert!(settings.mute_background&&settings.pause_unfocused);
        // Others' custom pictures: on by default, saved when off.
        assert!(Advanced::default().other_pictures&&Advanced::load(&serde_json::json!({"advanced":{}})).other_pictures);
        settings.toggle(24 - ROW_OFFSET);assert!(!settings.other_pictures);
        assert!(matches!(settings.rows().get(24 - ROW_OFFSET),Some(Row::Toggle("Show Other Players' Custom Pictures",false,_))));
        assert!(!Advanced::load(&serde_json::json!({"advanced":settings})).other_pictures);
        settings.toggle(24 - ROW_OFFSET);assert!(settings.other_pictures);
        // The Custom Match button: on by default, off hides it, and it is in the Main Menu section.
        assert!(Advanced::default().custom_match_button&&Advanced::load(&serde_json::json!({"advanced":{}})).custom_match_button);
        settings.toggle(25 - ROW_OFFSET);assert!(!settings.custom_match_button);
        assert!(!Advanced::load(&serde_json::json!({"advanced":settings})).custom_match_button);
        assert!(matches!(settings.rows().get(25 - ROW_OFFSET),Some(Row::Toggle("Custom Match Button",false,_))));
        settings.toggle(25 - ROW_OFFSET);assert!(settings.custom_match_button);
        assert!(settings.pauses_unfocused(false,false)&&!settings.pauses_unfocused(true,false)&&!settings.pauses_unfocused(false,true));
        assert!(!Advanced::default().pauses_unfocused(false,false));
        assert!(!Advanced::load(&serde_json::json!({"advanced":settings})).auto_update_mods);
        assert!(matches!(settings.rows().get(17 - ROW_OFFSET),Some(Row::Toggle("Auto-update Mods",false,_))));
    }
    #[test]
    fn extras_toggles_set_the_game_size_and_sliders_roundtrip(){
        let mut a=Advanced::default();
        assert_eq!((a.bloon_scale,a.boss_scale,a.tower_scale),(1.0,1.0,1.0));
        a.toggle_extra(0);assert_eq!(a.bloon_scale,2.0);
        a.toggle_extra(1);assert_eq!(a.bloon_scale,1.0);
        a.toggle_extra(0);assert_eq!(a.bloon_scale,0.5);
        a.toggle_extra(3);assert_eq!(a.tower_scale,0.5);
        a.toggle_extra(2);assert_eq!(a.tower_scale,1.0);
        a.toggle_extra(4);assert_eq!(a.boss_scale,0.4);
        assert_eq!(a.extras(),[false,true,true,true,true]);
        // The sliders reach the game's values and their ends.
        a.slide(18 - ROW_OFFSET,0.0);assert_eq!(a.bloon_scale,SIZE_MIN);
        a.slide(20 - ROW_OFFSET,1.0);assert_eq!(a.tower_scale,SIZE_MAX);
        a.slide(19 - ROW_OFFSET,(0.4-SIZE_MIN)/(SIZE_MAX-SIZE_MIN));assert_eq!(a.boss_scale,0.4);
        let b=Advanced::load(&serde_json::json!({"advanced":a}));
        assert_eq!((b.bloon_scale,b.boss_scale,b.tower_scale,b.extras()),(SIZE_MIN,0.4,SIZE_MAX,a.extras()));
        assert_eq!(Advanced::load(&serde_json::json!({"advanced":{"bloon_scale":99.0}})).bloon_scale,SIZE_MAX);
    }
    #[test]
    fn map_decorations_calendar_and_old_settings(){
        assert_eq!([easter(2024),easter(2025),easter(2026),easter(2027)],[(3,31),(4,20),(4,5),(3,28)]);
        assert_eq!([calendar_event(2025,10,31),calendar_event(2025,12,25),calendar_event(2026,1,1),calendar_event(2025,7,4),
            calendar_event(2025,7,14),calendar_event(2025,4,7),calendar_event(2025,4,21),calendar_event(2025,4,22),calendar_event(2025,6,1)],[1,2,2,6,7,4,4,0,0]);
        assert_eq!(Advanced::default().decorations,0);assert_eq!(DECORATIONS[0].1,AUTO_EVENT);
        let load=|v:serde_json::Value|Advanced::load(&serde_json::json!({"advanced":v})).decorations;
        assert_eq!([0,1,2,3,4].map(|k|load(serde_json::json!({"map_decorations":k}))),[0,3,2,4,5]);
        assert_eq!(load(serde_json::json!({"map_decorations":1,"decorations":6})),6);
        let mut a=Advanced::default();a.pick(26 - ROW_OFFSET,7);
        let saved=serde_json::to_value(&a).unwrap();assert!(saved["map_decorations"].is_null());
        assert_eq!(load(saved),7);
    }
    #[test]
    fn mods_button_is_opt_in_and_visibility_roundtrips(){
        let mut settings=Advanced::default();assert!(settings.show_mods);assert_eq!(settings.fps_cap,60);
        settings.toggle(11 - ROW_OFFSET);assert!(!settings.show_mods);
        assert!(!Advanced::load(&serde_json::json!({"advanced":settings})).show_mods);
        settings.toggle(11 - ROW_OFFSET);assert!(settings.show_mods);
    }
    #[test]
    fn fullscreen_toggle_migrates_old_preferences_and_roundtrips() {
        let mut a = Advanced::default();
        a.toggle(10 - ROW_OFFSET);
        assert!(a.fullscreen);
        let b = Advanced::load(&serde_json::json!({"advanced": a}));
        assert!(b.fullscreen);
        a.toggle(10 - ROW_OFFSET);
        assert!(!a.fullscreen);
        for mode in [1, 2] {
            assert!(Advanced::load(&serde_json::json!({"advanced": {"window_mode": mode}})).fullscreen);
        }
        assert!(!Advanced::load(&serde_json::json!({"advanced": {"window_mode": 2, "fullscreen": false}})).fullscreen);
        assert!(!Advanced::load(&serde_json::json!({})).fullscreen);
    }
    #[test]
    fn hiding_double_cash_and_fast_track_switches_them_off_without_reenabling(){
        let mut a=Advanced::default();
        a.double_cash_enabled=true;a.fast_track_enabled=true;
        for i in 8..=9{a.toggle(i-ROW_OFFSET);}
        assert!(!a.double_cash_enabled && !a.fast_track_enabled);
        for i in 8..=9{a.toggle(i-ROW_OFFSET);}
        assert!(!a.double_cash_enabled && !a.fast_track_enabled);
    }
    #[test]
    fn window_sizes_fit_the_monitor_and_add_its_own(){
        let c=window_choices(Some([1920,1080]));
        assert_eq!(c,vec![None,Some([1280,720]),Some([1600,900]),Some([1920,1080])]);
        let c=window_choices(Some([2560,1600]));
        assert_eq!(c.last(),Some(&Some([2560,1600])));assert!(c.contains(&Some([2560,1440])));assert!(!c.contains(&Some([3840,2160])));
        assert_eq!(window_choices(None).len(),WINDOW_SIZES.len()+1);
        assert_eq!(window_label(Some([2560,1600]),Some([2560,1600])),"2560 x 1600 (Native)");
        assert_eq!(window_label(None,None),"Default");
    }
    #[test]
    fn window_size_dropdown_picks_an_option_and_roundtrips(){
        let mut a=Advanced::default();assert_eq!(a.window_size,None);
        let choices=window_choices(monitor_size());
        let rows=a.rows();
        let Row::Dropdown("Window Size",0,options,_)=&rows[13 - ROW_OFFSET] else{panic!("Window Size is a dropdown on Default")};
        assert_eq!(options.len(),choices.len());assert_eq!(options[0],"Default");
        a.pick(13 - ROW_OFFSET,choices.len()-1);assert_eq!(a.window_size,*choices.last().unwrap());
        assert!(matches!(&a.rows()[13 - ROW_OFFSET],Row::Dropdown(_,k,..) if *k==choices.len()-1));
        // Out of range leaves it; a slide never touches it.
        a.pick(13 - ROW_OFFSET,choices.len());a.slide(13 - ROW_OFFSET,0.0);assert_eq!(a.window_size,*choices.last().unwrap());
        let b=Advanced::load(&serde_json::json!({"advanced":a}));assert_eq!(b.window_size,a.window_size);
        a.pick(13 - ROW_OFFSET,0);assert_eq!(a.window_size,None);
    }
    #[test]
    fn background_cap_is_on_by_default_and_roundtrips(){
        let mut a=Advanced::default();assert!(a.background_cap);
        assert!(Advanced::load(&serde_json::json!({"advanced":{}})).background_cap);
        a.toggle(14 - ROW_OFFSET);assert!(!a.background_cap);
        assert!(!Advanced::load(&serde_json::json!({"advanced":a})).background_cap);
        assert!(matches!(a.rows()[14 - ROW_OFFSET],Row::Toggle("Limit FPS In Background",false,_)));
    }
    #[test]
    fn perf_overlay_is_off_by_default_and_roundtrips(){
        let mut a=Advanced::default();assert!(!a.perf_overlay);
        assert!(!Advanced::load(&serde_json::json!({"advanced":{}})).perf_overlay);
        a.toggle(15 - ROW_OFFSET);assert!(a.perf_overlay);
        assert!(Advanced::load(&serde_json::json!({"advanced":a})).perf_overlay);
        assert!(matches!(a.rows()[15 - ROW_OFFSET],Row::Toggle("Show Performance Stats",true,_)));
    }
    #[test]
    fn shop_hotkeys_is_off_by_default_and_roundtrips(){
        let mut a=Advanced::default();assert!(!a.shop_hotkeys);
        assert!(!Advanced::load(&serde_json::json!({"advanced":{}})).shop_hotkeys);
        a.toggle(16 - ROW_OFFSET);assert!(a.shop_hotkeys);
        assert!(Advanced::load(&serde_json::json!({"advanced":a})).shop_hotkeys);
        assert!(matches!(a.rows()[16 - ROW_OFFSET],Row::Toggle("Show Hotkeys On Shop",true,_)));
    }
    #[test]
    fn removed_settings_keys_still_load(){
        let a=Advanced::load(&serde_json::json!({"advanced":{"full_textures":true,"memory_opt":true,"hide_mailbox":true}}));
        assert!(a.hide_mailbox);
        let saved=serde_json::to_value(&a).unwrap();
        assert!(saved.get("full_textures").is_none()&&saved.get("memory_opt").is_none());
        assert!(!a.rows().iter().any(|r|matches!(r,Row::Toggle("Full Resolution Textures",..))));
    }
    #[test]
    fn loading_old_or_inconsistent_preferences_cannot_enable_hidden_features(){
        let a=Advanced::load(&serde_json::json!({"advanced":{"hide_double_cash":true,"double_cash_enabled":true}}));
        assert!(a.hide_double_cash);assert!(!a.double_cash_enabled);
    }
}
