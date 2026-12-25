//! Mod API 2 stage E (`docs/dev/research/mod-api-v2.md` section 4): what mods show on bloons,
//! towers and (a tint only) projectiles. Presentation only: nothing here is read by the simulation or hashed (`coop_digest`),
//! no random numbers are drawn, and a script call's result never depends on what is stored or on
//! this player's files, so peers can't diverge through it.
//!
//! A status's `visual` is declared in the manifest (`Visual`) and drawn while the status is on.
//! Scripts also `show` / `hide` a look of their own on an entity and put up floating text
//! (`Visuals`, in `Runtime`). Icons are the mod's own PNGs, listed in the manifest's `icons`
//! (`assets/<folder>/<file>.png`, which co-op sends with the mod's art) and checked when the mod
//! is loaded.
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};
#[cfg(test)]
use serde_json::Value;
use crate::game::Game;
use crate::mod_refs as m;

pub const MAX_ICONS: usize = 32;
const ICON_BYTES: u64 = 256 * 1024;
const ICON_SIDE: u32 = 256;
/// Script looks kept at once, floating texts at once; more are not drawn. Each mod gets an equal
/// share (`Visuals::share`), so one mod can't use up another's.
pub const MAX_SHOWN: usize = 4096;
pub const MAX_TEXTS: usize = 128;
const TEXT_CHARS: usize = 48;
/// A floating text's life in steps.
pub const TEXT_STEPS: u64 = 60;
pub const EFFECTS: [&str; 2] = ["ring", "sparkle"];
const BARS: [&str; 2] = ["stacks", "time"];

/// `#rrggbb`.
pub fn color(s: &str) -> Option<[u8; 3]> {
    let hex = s.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// A status declaration's `visual`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Visual {
    /// Colour the entity is multiplied by.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub tint: Option<String>,
    /// One of the manifest's `icons`, drawn above it.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub icon: Option<String>,
    /// "stacks" (of `max_stacks`) or "time" (left, of the declared `duration`).
    #[serde(default, skip_serializing_if = "Option::is_none")] pub bar: Option<String>,
    /// The bar's and effect's colour.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub color: Option<String>,
    /// "ring" or "sparkle".
    #[serde(default, skip_serializing_if = "Option::is_none")] pub effect: Option<String>,
}
impl Visual {
    pub fn validate(&self) -> Result<(), String> {
        for c in [&self.tint, &self.color].into_iter().flatten() {
            if color(c).is_none() { return Err(format!("visual: {c:?} is not a colour (#rrggbb)")); }
        }
        if self.bar.as_deref().is_some_and(|b| !BARS.contains(&b)) { return Err("visual: bar is \"stacks\" or \"time\"".into()); }
        if self.effect.as_deref().is_some_and(|e| !EFFECTS.contains(&e)) { return Err("visual: effect is \"ring\" or \"sparkle\"".into()); }
        Ok(())
    }
}

/// `<folder>/<file>.png` under `assets/`, a path a co-op room can carry.
fn icon_path_ok(rel: &str) -> bool {
    let mut parts = rel.split('/');
    let (Some(a), Some(b), None) = (parts.next(), parts.next(), parts.next()) else { return false };
    crate::mod_assets::valid_seg(a) && crate::mod_assets::valid_seg(b) && b.ends_with(".png") && rrbtd6_coop::mods::asset_path_ok(&format!("assets/{rel}"))
}

/// The manifest's `icons` and the statuses' use of them (names only; `check_files` reads them).
pub fn validate(icons: &[String], statuses: &[crate::mod_status::Decl], api: u32) -> Result<(), String> {
    if !icons.is_empty() && api < 2 { return Err("icons need api_version 2".into()); }
    if icons.len() > MAX_ICONS { return Err(format!("A mod lists at most {MAX_ICONS} icons")); }
    if let Some(bad) = icons.iter().find(|i| !icon_path_ok(i)) { return Err(format!("Icon {bad:?} must be <folder>/<file>.png under assets/")); }
    for d in statuses {
        if let Some(icon) = d.visual.as_ref().and_then(|v| v.icon.as_ref())
            && !icons.contains(icon) { return Err(format!("Status {}: icon {icon:?} is not in the mod's icons", d.id)); }
    }
    Ok(())
}

/// At load: each icon is there and is a PNG that decodes, within the size limits. Its key is
/// `mod:<id>/<rel>`, so the folder must be named after the mod (as co-op requires for art).
pub fn check_files(folder: &Path, id: &str, icons: &[String]) -> Result<(), String> {
    if icons.is_empty() { return Ok(()); }
    if folder.file_name().is_none_or(|n| n != id) { return Err(format!("Rename the mod's folder to \"{id}\" to use its icons")); }
    for rel in icons {
        let ok = crate::modding::mod_png(folder, &format!("assets/{rel}"), ICON_BYTES, ICON_SIDE)
            .and_then(|p| std::fs::read(p).ok())
            .is_some_and(|b| Image::from_file_with_format(&b, Some(ImageFormat::Png)).is_ok());
        if !ok { return Err(format!("Icon assets/{rel} is missing, not a PNG, or over 256 KiB / 256 px")); }
    }
    Ok(())
}

/// A script's look on an entity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub tint: Option<[u8; 3]>,
    /// `mod:<id>/<rel>`.
    pub icon: Option<String>,
    /// 0 to 1.
    pub bar: Option<f32>,
    pub color: Option<[u8; 3]>,
    /// `EFFECTS` index.
    pub effect: Option<usize>,
    /// The entity's texel in this mod's shader data (0-4095), drawn as `rtd6_slot` by the mod's
    /// `sprites` hook (`mod_shaders`). Presentation only.
    pub slot: Option<u16>,
    /// Towers: how far off the ground, and how tall (1: as it is). A hop's two halves.
    pub hop: Option<(f32, f32)>,
}
impl Look {
    /// `show`'s map and its `seconds` (0 or none: until `hide`); None if malformed. `icons` are
    /// the compiled keys (`Game::mod_icons`), `owner` the calling mod.
    /// A `Spec::Look` checked: the look and its seconds (0: until hidden), or None if any field is bad.
    pub fn of(spec: crate::mod_commands::Spec, owner: &str, icons: &[String]) -> Option<(Look, f64)> {
        let crate::mod_commands::Spec::Look { tint, color: c, icon, bar, effect, seconds, slot, lift, squash } = spec else { return None };
        let mut look = Look::default();
        if let Some(t) = tint { look.tint = Some(color(&t)?); }
        if let Some(c) = c { look.color = Some(color(&c)?); }
        if let Some(i) = icon {
            let key = format!("mod:{owner}/{i}");
            if !icons.contains(&key) { return None; }
            look.icon = Some(key);
        }
        if let Some(b) = bar { look.bar = Some(Some(b).filter(|b| (0.0..=1.0).contains(b))? as f32); }
        if let Some(e) = effect { look.effect = Some(EFFECTS.iter().position(|x| *x == e)?); }
        let secs = match seconds { Some(s) => Some(s).filter(|s| (0.0..=3600.0).contains(s))?, None => 0.0 };
        if let Some(n) = slot { look.slot = Some(Some(n).filter(|n| *n < 4096)? as u16); }
        if lift.is_some() || squash.is_some() {
            let (l, s) = (lift.unwrap_or(0.0), squash.unwrap_or(1.0));
            look.hop = Some(Some((l as f32, s as f32)).filter(|_| (0.0..=60.0).contains(&l) && (0.4..=1.6).contains(&s))?);
        }
        Some((look, secs))
    }
}

/// A floating text: where it was put, and at which step.
#[derive(Clone, Debug, PartialEq)]
pub struct Text { pub at: u64, pub pos: [f32; 2], pub height: f32, pub text: String, pub color: [u8; 3], pub owner: String }
impl Text {
    pub fn clean(s: &str) -> Option<String> {
        (!s.is_empty() && s.chars().count() <= TEXT_CHARS && !s.chars().any(char::is_control)).then(|| s.to_owned())
    }
}

/// What a hook asked to show, applied when it returns.
#[derive(Clone, Debug)]
pub enum Op {
    /// A mod's look on an entity until a step (None: hide it).
    Show(i64, String, Option<(Look, u64)>),
    Text(Text),
}

/// Script looks and texts (`Runtime::visuals`). Never hashed.
#[derive(Clone, Default)]
pub struct Visuals {
    /// By (entity reference, mod): the look and the step it ends.
    pub shown: BTreeMap<(i64, String), (Look, u64)>,
    pub texts: VecDeque<Text>,
    /// Looks kept per mod, and how many mods share the limits (`Runtime::new`; at least 1).
    pub shown_by: BTreeMap<String, usize>,
    pub mods: usize,
}
impl Visuals {
    pub fn is_empty(&self) -> bool { self.shown.is_empty() && self.texts.is_empty() }
    /// One mod's share of a limit.
    pub fn share(&self, limit: usize) -> usize { (limit / self.mods.max(1)).max(1) }
    pub fn apply(&mut self, ops: Vec<Op>) {
        for op in ops {
            match op {
                Op::Show(r, owner, Some(look)) => {
                    let key = (r, owner);
                    if let Some(old) = self.shown.get_mut(&key) { *old = look; continue; }
                    let n = self.shown_by.get(&key.1).copied().unwrap_or(0);
                    // (Past its share, a mod's new look is not kept; its others stay.)
                    if n < self.share(MAX_SHOWN) && self.shown.len() < MAX_SHOWN {
                        *self.shown_by.entry(key.1.clone()).or_default() += 1;
                        self.shown.insert(key, look);
                    }
                }
                Op::Show(r, owner, None) => {
                    if self.shown.remove(&(r, owner.clone())).is_some() { self.uncount(&owner, 1); }
                }
                Op::Text(t) => {
                    // (Past its share, a mod's oldest text makes room; other mods' stay.)
                    if self.texts.iter().filter(|x| x.owner == t.owner).count() >= self.share(MAX_TEXTS)
                        && let Some(k) = self.texts.iter().position(|x| x.owner == t.owner) { self.texts.remove(k); }
                    if self.texts.len() >= MAX_TEXTS { self.texts.pop_front(); }
                    self.texts.push_back(t);
                }
            }
        }
    }
    fn uncount(&mut self, owner: &str, k: usize) {
        if let Some(n) = self.shown_by.get_mut(owner) {
            *n = n.saturating_sub(k);
            if *n == 0 { self.shown_by.remove(owner); }
        }
    }
}

impl Game {
    /// Drops script looks that ran out or whose entity is gone, and old texts.
    pub(crate) fn mod_visual_prune(&mut self) {
        let now = self.sim_elapsed;
        let v = &mut self.mod_runtime.visuals;
        v.texts.retain(|t| now < t.at + TEXT_STEPS);
        if v.shown.is_empty() { return; }
        let bloons: std::collections::HashSet<u64> = self.bloons.iter().filter(|b| b.hp > 0).map(|b| b.id).collect();
        let towers: std::collections::HashSet<u64> = self.towers.iter().map(|t| t.id).collect();
        // (Projectile references sort last; their uids are only listed if one has a look.)
        let projectiles: std::collections::HashSet<u64> = if v.shown.range((m::make(m::PROJECTILE, 1), String::new())..).next().is_some() {
            self.projectiles.iter().map(|p| p.uid).collect()
        } else { Default::default() };
        let mut dropped: BTreeMap<String, usize> = BTreeMap::new();
        v.shown.retain(|(r, owner), (_, until)| {
            let keep = now < *until && match m::split(*r) {
                Some((m::BLOON, id)) => bloons.contains(&id),
                Some((m::TOWER, id)) => towers.contains(&id),
                Some((m::PROJECTILE, id)) => projectiles.contains(&id),
                _ => false,
            };
            if !keep { *dropped.entry(owner.clone()).or_default() += 1; }
            keep
        });
        for (owner, k) in dropped { v.uncount(&owner, k); }
    }
}

/// Whether anything of a mod's can be on screen; without it the renderer does nothing more.
pub fn active(g: &Game) -> bool {
    !g.mod_runtime.visuals.is_empty() || g.mod_statuses.iter().any(|d| d.visual.is_some()) || crate::fusion_look::active(g)
}

/// Everything shown on one entity: its statuses' declared visuals, then scripts' looks.
#[derive(Default, Debug, PartialEq)]
pub struct Drawn {
    /// The tints' average.
    pub tint: Option<[u8; 3]>,
    pub icons: Vec<String>,
    pub bars: Vec<(f32, [u8; 3])>,
    pub effects: Vec<(usize, [u8; 3])>,
}
const MAX_DRAWN_ICONS: usize = 4;
const MAX_DRAWN_BARS: usize = 3;

/// What is on entity `r` with slots `slots`, or None.
pub fn drawn(g: &Game, r: i64, slots: &m::ModSlots) -> Option<Drawn> {
    let mut out = Drawn::default();
    let (mut sum, mut tints) = ([0u32; 3], 0u32);
    let mut add = |out: &mut Drawn, tint: Option<[u8; 3]>, icon: Option<String>, bar: Option<f32>, color: Option<[u8; 3]>, effect: Option<usize>| {
        if let Some(t) = tint { for k in 0..3 { sum[k] += t[k] as u32; } tints += 1; }
        if let Some(i) = icon && out.icons.len() < MAX_DRAWN_ICONS && !out.icons.contains(&i) { out.icons.push(i); }
        if let Some(b) = bar && out.bars.len() < MAX_DRAWN_BARS { out.bars.push((b, color.or(tint).unwrap_or([255, 220, 60]))); }
        if let Some(e) = effect && !out.effects.iter().any(|x| x.0 == e) { out.effects.push((e, color.or(tint).unwrap_or([255; 3]))); }
    };
    for s in slots.as_deref().into_iter().flatten().flat_map(|s| s.statuses.iter()) {
        let Some(d) = g.mod_statuses.get(s.key as usize) else { continue };
        let Some(v) = &d.visual else { continue };
        let bar = v.bar.as_deref().map(|b| if b == "stacks" {
            s.stacks as f32 / d.max_stacks.max(1) as f32
        } else {
            s.end.saturating_sub(g.sim_elapsed) as f32 / crate::mod_status::steps(d.duration) as f32
        }.clamp(0.0, 1.0));
        add(&mut out, v.tint.as_deref().and_then(color), v.icon.as_ref().map(|i| format!("mod:{}/{i}", d.owner)), bar,
            v.color.as_deref().and_then(color), v.effect.as_deref().and_then(|e| EFFECTS.iter().position(|x| *x == e)));
    }
    if !g.mod_runtime.visuals.shown.is_empty() {
        for ((_, _), (l, until)) in g.mod_runtime.visuals.shown.range((r, String::new())..).take_while(|((x, _), _)| *x == r) {
            if g.sim_elapsed < *until { add(&mut out, l.tint, l.icon.clone(), l.bar, l.color, l.effect); }
        }
    }
    if tints > 0 { out.tint = Some(std::array::from_fn(|k| (sum[k] / tints) as u8)); }
    (out != Drawn::default()).then_some(out)
}
/// An entity's tint alone, for the model and sprite passes.
pub fn tint(g: &Game, kind: u8, id: u64, slots: &m::ModSlots) -> Option<[u8; 3]> {
    if slots.is_none() && g.mod_runtime.visuals.shown.is_empty() { return None; }
    drawn(g, m::make(kind, id), slots).and_then(|d| d.tint)
}

/// A tower's hop while it lasts: the mods' lifts added up, and the last one's squash.
pub fn hop(g: &Game, id: u64) -> (f32, f32) {
    let r = m::make(m::TOWER, id);
    g.mod_runtime.visuals.shown.range((r, String::new())..).take_while(|((x, _), _)| *x == r).filter(|(_, (_, until))| g.sim_elapsed < *until)
        .filter_map(|(_, (l, _))| l.hop).fold((0.0, 1.0), |a, h| (a.0 + h.0, h.1))
}

/// The `slot` of mod `owner`'s look on an entity (a mod shader's texel), while it lasts.
pub fn slot(g: &Game, kind: u8, id: u64, owner: &str) -> Option<u16> {
    let (look, until) = g.mod_runtime.visuals.shown.get(&(m::make(kind, id), owner.to_owned()))?;
    look.slot.filter(|_| g.sim_elapsed < *until)
}

/// The tinted projectiles by uid (scripts' looks only: projectiles have no status visuals), the
/// mods' tints averaged. Empty, without allocating, when there are none.
pub fn projectile_tints(g: &Game) -> HashMap<u64, [u8; 3]> {
    let mut sums: HashMap<u64, ([u32; 3], u32)> = HashMap::new();
    for ((r, _), (l, until)) in g.mod_runtime.visuals.shown.range((m::make(m::PROJECTILE, 1), String::new())..) {
        let (Some(t), Some((_, uid))) = (l.tint.filter(|_| g.sim_elapsed < *until), m::split(*r)) else { continue };
        let s = sums.entry(uid).or_default();
        for k in 0..3 { s.0[k] += t[k] as u32; }
        s.1 += 1;
    }
    let mut out: HashMap<u64, [u8; 3]> = sums.into_iter().map(|(uid, (s, n))| (uid, std::array::from_fn(|k| (s[k] / n) as u8))).collect();
    // (A fused tower's shots, in the colours of what it absorbed.)
    let fused = crate::fusion_look::shot_colors(g);
    if !fused.is_empty() {
        for p in &g.projectiles {
            if let Some((_, c)) = fused.iter().find(|(id, _)| *id == p.owner) { out.entry(p.uid).or_insert_with(|| crate::fusion_look::shot_color(c, p.uid)); }
        }
    }
    out
}
/// A vertex colour multiplied by a tint (alpha kept).
pub fn multiply(c: [u8; 4], tint: Option<[u8; 3]>) -> [u8; 4] {
    tint.map_or(c, |t| std::array::from_fn(|k| if k < 3 { (c[k] as u16 * t[k] as u16 / 255) as u8 } else { c[k] }))
}

/// Icon textures by key, read from the mod's folder on first use.
#[derive(Default)]
pub struct Icons { session: u64, loaded: HashMap<String, Option<Texture2D>> }
impl Icons {
    fn get(&mut self, root: &Path, key: &str) -> Option<&Texture2D> {
        self.loaded.entry(key.to_owned()).or_insert_with(|| {
            let (owner, rel) = key.strip_prefix("mod:")?.split_once('/')?;
            if !crate::mod_assets::sprite_key_ok(key) { return None; }
            let path = crate::modding::directory(root).join(owner).join("assets").join(rel);
            let bytes = std::fs::read(path).ok().filter(|b| b.len() as u64 <= ICON_BYTES)?;
            let (w, h) = crate::modding::png_size(&bytes)?;
            if w > ICON_SIDE || h > ICON_SIDE { return None; }
            let tex = Texture2D::from_image(&Image::from_file_with_format(&bytes, Some(ImageFormat::Png)).ok()?);
            tex.set_filter(FilterMode::Linear);
            Some(tex)
        }).as_ref()
    }
}

/// Icons, bars, effects and floating texts over the world, in screen space.
pub fn draw_overlay(g: &Game, cam: &Camera3D, vw: f32, vh: f32, hud: Option<&crate::hud::Hud>, icons: &mut Icons, root: &Path) {
    use crate::render3d::to_screen;
    if icons.session != g.mod_runtime.session { icons.session = g.mod_runtime.session; icons.loaded.clear(); }
    let rgb = |c: [u8; 3], a: u8| Color::from_rgba(c[0], c[1], c[2], a);
    let clock = g.sim_elapsed as f32 / crate::game::FPS;
    let tilt = 1.0 / 60f32.to_radians().tan();
    // `at`: the entity's place on screen, `u` pixels per world unit, `r` its radius, `top` how
    // far above it the bars and icons start (world units).
    let mut one = |d: Drawn, at: Vec2, u: f32, r: f32, top: f32| {
        for &(effect, c) in &d.effects {
            if effect == 0 {
                let pulse = 1.0 + 0.12 * (clock * 6.0).sin();
                draw_circle_lines(at.x, at.y, r * u * pulse, (0.8 * u).max(1.0), rgb(c, 200));
            } else {
                for k in 0..4 {
                    let a = clock * 3.0 + k as f32 * std::f32::consts::FRAC_PI_2;
                    draw_circle(at.x + a.cos() * r * u, at.y + a.sin() * r * u * 0.6, (1.1 * u).max(1.0), rgb(c, 230));
                }
            }
        }
        let (w, h) = (14.0 * u, (2.2 * u).max(2.0));
        let mut y = at.y - top * u;
        for &(fill, c) in &d.bars {
            draw_rectangle(at.x - w / 2.0 - 1.0, y - h - 1.0, w + 2.0, h + 2.0, Color::new(0.0, 0.0, 0.0, 0.75));
            draw_rectangle(at.x - w / 2.0, y - h, w * fill, h, rgb(c, 255));
            y -= h + 2.0;
        }
        let side = 8.0 * u;
        let mut x = at.x - side * d.icons.len() as f32 / 2.0;
        for key in &d.icons {
            if let Some(t) = icons.get(root, key) {
                draw_texture_ex(t, x, y - side, WHITE, DrawTextureParams { dest_size: Some(vec2(side, side)), ..Default::default() });
            }
            x += side;
        }
    };
    let screen = |x: f32, height: f32, z: f32| {
        let at = to_screen(cam, [x, height, z], vw, vh);
        (at, (to_screen(cam, [x + 10.0, height, z], vw, vh).x - at.x).abs() / 10.0)
    };
    for t in &g.towers {
        if t.mod_data.is_none() && g.mod_runtime.visuals.shown.is_empty() { continue; }
        let Some(d) = drawn(g, m::make(m::TOWER, t.id), &t.mod_data) else { continue };
        let (at, u) = screen(t.pos[0], 0.0, t.pos[1]);
        one(d, at, u, 9.0, 16.0);
    }
    for b in &g.bloons {
        if b.hp <= 0 || b.mod_data.is_none() && g.mod_runtime.visuals.shown.is_empty() { continue; }
        let Some(d) = drawn(g, m::make(m::BLOON, b.id), &b.mod_data) else { continue };
        let def = &g.defs[b.kind];
        let p = g.bloon_pos(b);
        let height = if def.model.is_some() { 120.0 } else { 20.0 };
        let (at, u) = screen(p[0], height, p[1] - height * tilt);
        let r = def.radius.max(5.0);
        one(d, at, u, r, r + 1.0);
    }
    let Some(h) = hud else { return };
    for t in &g.mod_runtime.visuals.texts {
        let age = g.sim_elapsed.saturating_sub(t.at) as f32 / TEXT_STEPS as f32;
        if age >= 1.0 { continue; }
        let (at, u) = screen(t.pos[0], t.height, t.pos[1] - t.height * tilt);
        let a = if age > 0.7 { (1.0 - age) / 0.3 } else { 1.0 };
        let color = Color::new(t.color[0] as f32 / 255.0, t.color[1] as f32 / 255.0, t.color[2] as f32 / 255.0, a);
        h.float_text(&t.text, vec2(at.x, at.y - (10.0 + 14.0 * age) * u), 110.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    /// A look as Rhai's map gives it (through `Spec::Look`).
    fn parse(v: &serde_json::Value, owner: &str, icons: &[String]) -> Option<(Look, f64)> {
        Look::of(crate::mod_commands::spec_from_json(crate::mod_commands::LOOK, v).ok()?, owner, icons)
    }
    #[test] fn mod_visual_specs_are_strict() {
        let icons = ["mod:m/icons/a.png".to_string()];
        let (look, secs) = parse(&json!({"tint":"#80ff00","icon":"icons/a.png","bar":0.5,"effect":"ring","seconds":2}), "m", &icons).unwrap();
        assert_eq!((look.tint, look.bar, look.effect, secs), (Some([128, 255, 0]), Some(0.5), Some(0), 2.0));
        for bad in [json!({"tint":"red"}), json!({"icon":"icons/b.png"}), json!({"icon":"../a.png"}), json!({"bar":2}), json!({"effect":"fire"}), json!({"size":1}), json!(1)] {
            assert!(parse(&bad, "m", &icons).is_none(), "{bad}");
        }
        assert!(parse(&json!({"icon":"icons/a.png"}), "n", &icons).is_none(), "another mod's icon");
        assert!(validate(&["icons/a.png".into()], &[], 2).is_ok());
        for bad in ["a.png", "icons/a.jpg", "../a.png", "icons/x/a.png", "mod:m/icons/a.png"] {
            assert!(validate(&[bad.into()], &[], 2).is_err(), "{bad}");
        }
        assert!(validate(&["icons/a.png".into()], &[], 1).is_err(), "api 2 only");
    }
    #[test] fn mod_icons_are_checked_at_load() {
        let tmp = std::env::temp_dir().join(format!("rtd6-icons-{}", std::process::id()));
        let folder = tmp.join("m");
        std::fs::create_dir_all(folder.join("assets/icons")).unwrap();
        let png = Image::gen_image_color(8, 8, RED);
        png.export_png(folder.join("assets/icons/a.png").to_str().unwrap());
        std::fs::write(folder.join("assets/icons/bad.png"), b"not a picture").unwrap();
        assert!(check_files(&folder, "m", &["icons/a.png".into()]).is_ok());
        assert!(check_files(&folder, "m", &["icons/bad.png".into()]).is_err());
        assert!(check_files(&folder, "m", &["icons/none.png".into()]).is_err());
        assert!(check_files(&folder, "other", &["icons/a.png".into()]).is_err(), "folder named after the mod");
        let manifest = |icons: Value| serde_json::to_vec(&json!({"id":"m","name":"m","version":"1","api_version":2,"icons":icons})).unwrap();
        std::fs::write(folder.join("mod.json"), manifest(json!(["icons/bad.png"]))).unwrap();
        assert!(crate::modding::Catalog::scan(&tmp).entries[0].manifest.is_err());
        std::fs::write(folder.join("mod.json"), manifest(json!(["icons/a.png"]))).unwrap();
        let entry = crate::modding::Catalog::scan(&tmp).entries.remove(0).manifest;
        assert!(entry.is_ok(), "{:?}", entry.err());
        let _ = std::fs::remove_dir_all(&tmp);
    }
    #[test] fn mod_visual_limits_are_shared_per_mod() {
        let mut v = Visuals { mods: 2, ..Visuals::default() };
        let text = |owner: &str, at: u64| Op::Text(Text { at, pos: [0.0; 2], height: 0.0, text: "x".into(), color: [0; 3], owner: owner.into() });
        // One mod's flood keeps its own newest 64 texts and never pushes out the other's.
        v.apply(vec![text("b", 0)]);
        v.apply((1..=500).map(|k| text("a", k)).collect());
        assert_eq!(v.texts.iter().filter(|t| t.owner == "a").count(), MAX_TEXTS / 2);
        assert_eq!(v.texts.iter().filter(|t| t.owner == "a").map(|t| t.at).min(), Some(500 - MAX_TEXTS as u64 / 2 + 1));
        assert!(v.texts.iter().any(|t| t.owner == "b"));
        // Looks: a mod past its 2048 keeps what it has (and may replace those); the other still gets its own.
        let show = |owner: &str, r: i64| Op::Show(r, owner.into(), Some((Look::default(), 10)));
        v.apply((1..=3000).map(|r| show("a", r)).collect());
        assert_eq!((v.shown.len(), v.shown_by["a"]), (MAX_SHOWN / 2, MAX_SHOWN / 2));
        v.apply(vec![show("a", 5), show("b", 5), Op::Show(7, "a".into(), None)]);
        assert_eq!((v.shown_by["a"], v.shown_by["b"]), (MAX_SHOWN / 2 - 1, 1));
        v.apply(vec![show("a", 4000)]);
        assert_eq!(v.shown_by["a"], MAX_SHOWN / 2);
        // A single mod has the whole limit.
        let mut one = Visuals { mods: 1, ..Visuals::default() };
        one.apply((1..=200).map(|k| text("a", k)).collect());
        assert_eq!(one.texts.len(), MAX_TEXTS);
    }
}
