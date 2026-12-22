//! The controller's settings: settings.json "controller". Anything missing or damaged takes its
//! default, one value at a time, so a bad number costs only itself.
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The Cursor Speed slider, 0 to 1; the middle is 100%.
    pub cursor_speed: f32,
    pub left_dead: f32,
    pub right_dead: f32,
    /// The right stick moves the hand and the left one jumps.
    pub swap_sticks: bool,
    pub buttons: super::binds::Binds,
}

impl Default for Settings {
    fn default() -> Self { Self { cursor_speed: 0.5, left_dead: 0.15, right_dead: 0.2, swap_sticks: false, buttons: Default::default() } }
}

fn number(v: &Value, key: &str, low: f32, high: f32, default: f32) -> f32 {
    v[key].as_f64().map(|n| n as f32).filter(|n| n.is_finite()).map_or(default, |n| n.clamp(low, high))
}

impl Settings {
    /// From the whole settings.json object.
    pub fn load(all: &Value) -> Self {
        let (v, d) = (&all["controller"], Self::default());
        Self {
            cursor_speed: number(v, "cursor_speed", 0.0, 1.0, d.cursor_speed),
            left_dead: number(v, "left_dead", 0.0, 0.5, d.left_dead),
            right_dead: number(v, "right_dead", 0.0, 0.5, d.right_dead),
            swap_sticks: v["swap_sticks"].as_bool().unwrap_or(false),
            buttons: super::binds::Binds::load(&v["buttons"]),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({ "cursor_speed": self.cursor_speed, "left_dead": self.left_dead, "right_dead": self.right_dead, "swap_sticks": self.swap_sticks, "buttons": self.buttons.to_json() })
    }

    /// The slider as a factor: a quarter to four times the default speed, each half of the slider
    /// doubling twice.
    pub fn speed(&self) -> f32 { 4f32.powf(self.cursor_speed * 2.0 - 1.0) }
}
