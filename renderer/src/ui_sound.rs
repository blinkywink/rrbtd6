//! The menus' and HUD's click sounds, as BTD6 plays them.
//!
//! BTD6's Buttons have no click sound of their own: the persistent onClick calls its prefabs
//! carry (PlayClickSound, PlayClick2Sound, PlayReturnSound...) have no target and do nothing.
//! A click is heard when its handler plays one of its component's AudioClip fields through
//! AudioFactory.PlaySoundFromUnity (FX: the SFX slider's volume), VERIFIED-DECOMP:
//! - MenuManager.OpenMenu (@0x18180d0a0), unless muted: buttonClick2Sound (UIClick02), volume 1.
//!   Every screen a button opens (and the pause menu: OpenPauseMenu) goes through it.
//! - MenuManager.Back (@0x18180ad40), the foreground's Back button: return2Sound (UIReturn02),
//!   volume 0.5. Escape (ProcessEscape @0x18180d860) closes the menu without it.
//! - Popup.OKClickedAsync / CancelClickedAsync -> Popup.PlayClickSound (@0x180f14dc0): the
//!   popup's clickSound (CommonPopup: UIClick01), volume 1, one at a time.
//! - InGame.PlayFastForwardClicked (@0x180dd34d0): clickSound (UIClick02), volume 1, unless a
//!   popup or menu shows or the play button is disabled.
//! - RightMenu.TogglePowersMenu / ToggleAbilityMenu: clickSound (UIClick01), volume 1.
//! - TowerSelectionMenu.SelectTower (@0x180ed4bc0): returnSound (UIReturn01), volume 1.
//! - TSMButton.OnButtonPressed (@0x180edbd80): one of the button's sounds at random (targeting
//!   UIReturn01, Close UIReturn02, Info / camo / bank deposit UIClick01, collect UIGetGold...),
//!   volume 1, 0.2 s later.
//! The clips are the game's own references (ui/runtime/ui_sounds.json, export_ui_sounds.py);
//! FALLBACK holds the same names for setups from before it.

use std::collections::HashMap;
use std::sync::OnceLock;

/// What clicking a prefab node plays (uitree::Node::click), resolved by `annotate`.
#[derive(Clone, Debug, PartialEq)]
pub enum Click {
    /// A TSMButton's buttonId (not skinnable), until its theme is known.
    Tsm(String),
    /// The node holds a Popup: its Confirm / Cancel buttons play its clickSound.
    Popup,
    /// Clips (one at random), volume, delay in seconds.
    Play(Vec<String>, f32, f32),
}

/// The game's clips for setups without ui_sounds.json (the values it exports).
const FALLBACK: [(&str, &str); 10] = [
    ("MenuManager.buttonClick2Sound", "UIClick02"), ("MenuManager.return2Sound", "UIReturn02"),
    ("Popup.clickSound", "UIClick01"), ("InGame.clickSound", "UIClick02"), ("RightMenu.clickSound", "UIClick01"),
    ("TowerSelectionMenu.returnSound", "UIReturn01"), ("MenuManager.buttonClickSound", "UIClick01"),
    ("CoopPlayerSliderPanel.cashReceivedSound", "UIGetGold"), ("CoopPlayerSliderPanel.alertSound", "UIAlert"),
    ("UiCoopManager.disconnectedSound", "UIDisconnected"),
];
/// TSMThemeDefault's buttons, the same way.
const TSM_FALLBACK: [(&str, &str); 5] = [("TargetTypeForwards", "UIReturn01"), ("TargetTypeBackwards", "UIReturn01"),
    ("CloseButton", "UIReturn02"), ("InfoButton", "UIClick01"), ("UpgradesButton", "UIClick01")];

#[derive(Default)]
struct Table {
    fields: HashMap<String, String>,
    tsm: HashMap<String, HashMap<String, Vec<String>>>,
}

static TABLE: OnceLock<Table> = OnceLock::new();

fn parse(v: &serde_json::Value) -> Table {
    let fields = v["fields"].as_object().into_iter().flatten()
        .filter_map(|(k, c)| Some((k.clone(), c.as_str().filter(|c| !c.is_empty())?.to_owned()))).collect();
    let tsm = v["tsm_buttons"].as_object().into_iter().flatten().map(|(theme, ids)| {
        (theme.clone(), ids.as_object().into_iter().flatten().map(|(id, clips)| (id.clone(),
            clips.as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_owned)).collect())).collect())
    }).collect();
    Table { fields, tsm }
}

/// Reads ui/runtime/ui_sounds.json under the data root (once; Audio::new).
pub fn init(root: &std::path::Path) {
    let v = std::fs::read(root.join("ui/runtime/ui_sounds.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let _ = TABLE.set(v.as_ref().map(parse).unwrap_or_default());
}

fn table() -> &'static Table {
    TABLE.get_or_init(Table::default)
}

/// A component's AudioClip field ("MenuManager.return2Sound"): its clip.
pub fn clip(field: &str) -> Option<String> {
    table().fields.get(field).cloned().or_else(|| FALLBACK.iter().find(|(f, _)| *f == field).map(|(_, c)| c.to_string()))
}

/// A TSMButton's sounds: its theme's, else the default theme's.
pub fn tsm_clips(theme: &str, id: &str) -> Vec<String> {
    let t = table();
    let own = t.tsm.get(theme).and_then(|m| m.get(id)).or_else(|| t.tsm.get("TSMThemeDefault").and_then(|m| m.get(id)));
    match own {
        Some(clips) => clips.clone(),
        None if t.tsm.is_empty() => TSM_FALLBACK.iter().filter(|(b, _)| *b == id).map(|(_, c)| c.to_string()).collect(),
        None => Vec::new(),
    }
}

/// Plays a component's clip field at a volume (the SFX slider's share); `why` names the handler
/// for the test log.
pub fn play(field: &str, volume: f32, why: &str) {
    if let Some(c) = clip(field) {
        queue(&c, volume, 0.0, why);
    }
}

fn queue(clip: &str, volume: f32, delay: f32, why: &str) {
    if std::env::var_os("RRBTD6_AUTOTEST").is_some() {
        eprintln!("ui sound: {clip} volume {volume} delay {delay} ({why})");
    }
    crate::audio::queue_ui_sound(clip, volume, delay);
}

/// A clicked node's sound (uitree::Node::clicked).
pub fn clicked(click: &Click, path: &str) {
    if let Click::Play(clips, volume, delay) = click {
        if clips.is_empty() { return; }
        // (Random.Range over the list: display only, not the game's RNG.)
        let i = if clips.len() > 1 { (macroquad::time::get_time() * 1000.0) as usize % clips.len() } else { 0 };
        queue(&clips[i], *volume, *delay, path);
    }
}

/// Resolves a loaded prefab's clicks: TSMButtons by their theme (the nearest node named
/// TSMTheme* / ControlPadTSMTheme*, else the default theme), and a Popup's ConfirmButton /
/// CancelButton to its clickSound.
pub fn annotate(root: &mut crate::uitree::Node) {
    fn walk(n: &mut crate::uitree::Node, theme: &str, popup: bool) {
        let theme = if n.name.starts_with("TSMTheme") || n.name.starts_with("ControlPadTSMTheme") { n.name.clone() } else { theme.to_owned() };
        let popup = popup || n.click == Some(Click::Popup);
        match &n.click {
            Some(Click::Tsm(id)) => {
                let clips = tsm_clips(&theme, id);
                n.click = (!clips.is_empty()).then_some(Click::Play(clips, 1.0, 0.2));
            }
            Some(Click::Popup) => n.click = None,
            _ => {}
        }
        if popup && n.button && matches!(n.name.as_str(), "ConfirmButton" | "CancelButton") {
            n.click = clip("Popup.clickSound").map(|c| Click::Play(vec![c], 1.0, 0.0));
        }
        for c in &mut n.children {
            walk(c, &theme, popup);
        }
    }
    walk(root, "TSMThemeDefault", false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exported_fields_and_tsm_buttons_parse_with_the_games_fallbacks() {
        let t = parse(&json!({"fields": {"MenuManager.return2Sound": "UIReturn02", "Popup.closeSound": ""},
            "tsm_buttons": {"TSMThemeRosalia": {"CloseButton": ["UIReturn01"]}, "TSMThemeDefault": {"CloseButton": ["UIReturn02"]}}}));
        assert_eq!(t.fields.get("MenuManager.return2Sound").map(String::as_str), Some("UIReturn02"));
        assert!(!t.fields.contains_key("Popup.closeSound"));
        assert_eq!(t.tsm["TSMThemeRosalia"]["CloseButton"], vec!["UIReturn01".to_string()]);
        // Without the export (TABLE unset in tests): the same clips the game references.
        assert_eq!(clip("MenuManager.buttonClick2Sound").as_deref(), Some("UIClick02"));
        assert_eq!(clip("InGame.clickSound").as_deref(), Some("UIClick02"));
        assert_eq!(tsm_clips("TSMThemeCamo", "TargetTypeForwards"), vec!["UIReturn01".to_string()]);
        assert!(tsm_clips("TSMThemeDefault", "NameMonkey").is_empty());
    }

    #[test]
    fn tsm_buttons_and_popup_buttons_get_their_sounds() {
        let mut tsm = crate::uitree::Node::from_json(&json!({"name": "TSMThemeDefault", "active": true, "children": [
            {"name": "CloseButton", "active": true, "comps": [{"type": "Button", "enabled": true},
                {"type": "TSMButton", "enabled": true, "buttonId": "CloseButton", "isSkinnable": 0}]},
            {"name": "Skinned", "active": true, "comps": [{"type": "TSMButton", "enabled": true, "buttonId": "CloseButton", "isSkinnable": 1}]},
            {"name": "EditButton", "active": true, "comps": [{"type": "TSMButton", "enabled": true, "buttonId": "NameMonkey"}]}]}));
        annotate(&mut tsm);
        assert_eq!(tsm.children[0].click, Some(Click::Play(vec!["UIReturn02".into()], 1.0, 0.2)));
        assert_eq!(tsm.children[1].click, None);
        assert_eq!(tsm.children[2].click, None);
        let mut popup = crate::uitree::Node::from_json(&json!({"name": "CommonPopup", "active": true,
            "comps": [{"type": "Popup", "enabled": true}], "children": [{"name": "Buttons", "active": true, "children": [
                {"name": "ConfirmButton", "active": true, "comps": [{"type": "Button", "enabled": true}]},
                {"name": "CancelButton", "active": true, "comps": [{"type": "Button", "enabled": true}]}]}]}));
        annotate(&mut popup);
        assert_eq!(popup.click, None);
        let ok = Some(Click::Play(vec!["UIClick01".into()], 1.0, 0.0));
        assert_eq!(popup.children[0].children[0].click, ok);
        assert_eq!(popup.children[0].children[1].click, ok);
        // Outside a Popup the same names stay silent.
        let mut plain = crate::uitree::Node::from_json(&json!({"name": "Screen", "active": true, "children": [
            {"name": "ConfirmButton", "active": true, "comps": [{"type": "Button", "enabled": true}]}]}));
        annotate(&mut plain);
        assert_eq!(plain.children[0].click, None);
    }
}
