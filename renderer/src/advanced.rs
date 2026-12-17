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
}

impl Default for Advanced {
    fn default() -> Self {
        Self {
            effects_scale: 1.0,
            ambient_fx: true,
            stereo: 1.0,
            range_circle: 0,
            tower_snapping: true,
            numerical_timers: false,
            cash_spent: false,
            // (A new install: 60 FPS, the Mods button shown.)
            show_fps: false, fps_cap: 60, vsync: true, render_scale: 1.0, sharpen: true, msaa: 4,
            hide_boss: false, skip_startup: false,hide_double_cash:false,hide_fast_track:false,
            show_mods:true,hide_mailbox:false,double_cash_enabled:false,fast_track_enabled:false,
            fullscreen:false, window_size: None, background_cap: true, perf_overlay: false, shop_hotkeys: false, auto_update_mods: true }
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
        // Migrate the old three-way setting, respecting an explicitly saved toggle.
        if settings["advanced"]["fullscreen"].is_null() {
            a.fullscreen = matches!(settings["advanced"]["window_mode"].as_u64(), Some(1 | 2));
        }
        a.disable_hidden_features();
        // `--bench`: no frame cap, no vsync (as the real game's perf mode).
        if crate::bench::args().is_some() {
            a.fps_cap = 0;
            a.vsync = false;
        }
        a
    }

    pub fn disable_hidden_features(&mut self){
        if self.hide_double_cash{self.double_cash_enabled=false;}
        if self.hide_fast_track{self.fast_track_enabled=false;}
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
        ];
        // A Mac window shows no title, so there's nowhere for Show FPS to show it.
        rows.drain(..ROW_OFFSET);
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
            8 => self.hide_double_cash=!self.hide_double_cash,
            9 => self.hide_fast_track=!self.hide_fast_track,
            10 => self.fullscreen = !self.fullscreen,
            11 => self.show_mods = !self.show_mods,
            12 => self.hide_mailbox = !self.hide_mailbox,
            14 => self.background_cap = !self.background_cap,
            15 => self.perf_overlay = !self.perf_overlay,
            16 => self.shop_hotkeys = !self.shop_hotkeys,
            17 => self.auto_update_mods = !self.auto_update_mods,
            _ => {}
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
            _ => {}
        }
    }

    /// Dropdown row `i`: option `k` picked.
    pub fn pick(&mut self, i: usize, k: usize) {
        if i + ROW_OFFSET == 13 {
            if let Some(c) = window_choices(monitor_size()).get(k) {
                self.window_size = *c;
            }
        }
    }
}

/// The primary monitor's resolution (Windows: GetSystemMetrics SM_CXSCREEN / SM_CYSCREEN;
/// macOS: primary display size in logical points, matching `set_window_size`).
/// Elsewhere unknown: every preset is offered then.
pub fn monitor_size() -> Option<[u32; 2]> {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetSystemMetrics(index: i32) -> i32;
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
        assert!(!Advanced::load(&serde_json::json!({"advanced":settings})).auto_update_mods);
        assert!(matches!(settings.rows().last(),Some(Row::Toggle("Auto-update Mods",false,_))));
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
