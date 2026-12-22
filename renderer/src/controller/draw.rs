//! What the match's controls show: the tower wheel, the ring that fills while Y sells, and which
//! button each ability is on while RT is held. Plain shapes, text, and the shop's own icons.
use super::play::{LAYER, SELL_HOLD, SLOTS, TAP_SPECIAL};
use super::{STATE, pad::Button};
use crate::hud::Hud;
use macroquad::prelude::*;

const GROUPS: [&str; 4] = ["Primary", "Military", "Magic", "Support"];
const PANEL: Color = Color::new(0.05, 0.07, 0.1, 0.82);
const SLOT: Color = Color::new(1.0, 1.0, 1.0, 0.12);
const PICKED: Color = Color::new(1.0, 0.8, 0.2, 1.0);
const DIM: Color = Color::new(1.0, 1.0, 1.0, 0.45);

/// Over the whole match, under the cursor.
pub fn draw(hud: &mut Hud) {
    STATE.with_borrow(|s| {
        if !s.core.pads.connected() { return; }
        let (play, time, u) = (&s.core.match_play, get_time(), Hud::canvas_scale());
        if let Some(wheel) = play.wheel.as_ref().filter(|w| w.shown(time)) { draw_wheel(hud, wheel, &play.items, u); }
        if let Some((_, since)) = play.sell.filter(|(_, since)| time - since > TAP_SPECIAL) {
            let at: Vec2 = mouse_position().into();
            let part = ((time - since - TAP_SPECIAL) / (SELL_HOLD - TAP_SPECIAL)).clamp(0.0, 1.0) as f32;
            draw_circle_lines(at.x, at.y, 70.0 * u, 18.0 * u, PANEL);
            draw_arc(at.x, at.y, 48, 70.0 * u, -90.0, 18.0 * u, 360.0 * part, PICKED);
            let text = hud.menus.loc.get("Sell").cloned().unwrap_or_else(|| "Sell".into());
            hud.float_text(&text, at - vec2(0.0, 140.0 * u), 60.0, WHITE);
        }
        if s.core.pads.held.has(Button::R2) && play.wheel.is_none() {
            // (The first rect is the bar's own arrow.)
            for (rect, button) in hud.ability_rects.iter().skip(1).zip(LAYER) {
                let at = vec2(rect.center().x, rect.y - 12.0 * u);
                let r = 34.0 * u;
                draw_circle(at.x, at.y, r, PANEL);
                hud.float_text(button.label(), at, 40.0, WHITE);
            }
        }
    });
}

fn draw_wheel(hud: &mut Hud, wheel: &super::play::Wheel, items: &[super::Item], u: f32) {
    let c = Hud::layout().map.center();
    // (Never larger than the map: a narrow window shrinks it.)
    let u = u.min(Hud::layout().map.h.min(Hud::layout().map.w) / 1250.0);
    let (ring, slot_r) = (430.0 * u, 125.0 * u);
    draw_circle(c.x, c.y, ring + slot_r + 40.0 * u, PANEL);
    for slot in 0..SLOTS {
        let way = Vec2::from_angle(slot as f32 / SLOTS as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2);
        let at = c + way * ring;
        let item = wheel.slot(items, slot);
        draw_circle(at.x, at.y, slot_r, SLOT);
        let Some(item) = item else { continue };
        let tint = if item.can_buy { WHITE } else { DIM };
        let icon = [item.icon.clone().unwrap_or_default(), format!("{}Icon", item.id)].into_iter().find_map(|n| hud.sprites.get(&n).map(|s| s.tex.clone()));
        match icon {
            Some(tex) => {
                let k = slot_r * 1.6 / tex.width().max(tex.height()).max(1.0);
                let size = vec2(tex.width() * k, tex.height() * k);
                let params = DrawTextureParams { dest_size: Some(size), ..Default::default() };
                let (x, y) = (at.x - size.x / 2.0, at.y - size.y / 2.0);
                if item.can_buy { draw_texture_ex(&tex, x, y, tint, params); } else { crate::uitree::with_gray(|| draw_texture_ex(&tex, x, y, tint, params)); }
            }
            None => hud.float_text(&name(hud, &item.id), at, 36.0, tint),
        }
        if wheel.pick == Some(slot) { draw_circle_lines(at.x, at.y, slot_r, 12.0 * u, PICKED); }
        hud.float_text(&format!("${}", item.cost.round()), at + vec2(0.0, slot_r * 0.82), 46.0, tint);
    }
    // The middle: the four groups on the D-pad, the picked tower's name, the hero.
    for (i, group) in GROUPS.into_iter().enumerate() {
        let way = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_2 - std::f32::consts::FRAC_PI_2);
        let at = c + way * vec2(175.0, 150.0) * u;
        hud.float_text(&name(hud, group), at, 42.0, if wheel.group == i { PICKED } else { WHITE });
    }
    if let Some(item) = wheel.pick.and_then(|p| wheel.slot(items, p)) { hud.float_text(&name(hud, &item.id), c, 54.0, WHITE); }
    let pages = wheel.pages(items);
    if pages > 1 { hud.float_text(&format!("{}/{pages}", wheel.page + 1), c + vec2(0.0, 70.0 * u), 40.0, WHITE); }
    if let Some(hero) = items.iter().find(|i| i.hero) {
        let at = c + vec2(0.0, ring + slot_r + 85.0 * u);
        hud.float_text(&format!("{}: {} ${}", Button::L1.label(), name(hud, &hero.id), hero.cost.round()), at, 48.0, if hero.can_buy { WHITE } else { DIM });
    }
}

/// In the game's language where it has the word.
fn name(hud: &Hud, id: &str) -> String { hud.menus.loc.get(id).cloned().unwrap_or_else(|| crate::spaced(id)) }
