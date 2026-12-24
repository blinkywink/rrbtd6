//! Matches for the pretend player: the determinism fixture's game with a pond, more kinds of towers and the
//! game's own rules for what fits where and which tower a click means, seen through the game's camera. The shop,
//! the tower panel, the ability bar and the Powers menu are made up, at about the places the real ones have.
use super::{Pace, Player, Setting, Try, World};
use crate::controller::pad::Button;
use crate::controller::tests::{Desk, Did};
use crate::controller::{Ability, Can, Field as Ask, Item, MatchView, Place, Slot, Tile, Tower, curtain, drawn, turn};
use crate::controller_field::Field;
use crate::game::Game;
use macroquad::prelude::*;
use serde_json::json;

/// The pond's corners, and the kinds of towers: 20 for the land and two for the water.
const POND: [[f32; 2]; 4] = [[-140.0, 10.0], [-70.0, 10.0], [-70.0, 95.0], [-140.0, 95.0]];
const LAND: usize = 20;

fn game(cash: f64) -> Game {
    let mut v: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/determinism/game.json")).unwrap();
    let (tower, tiers) = (v["towers"]["Dart"].clone(), v["tower_tiers"]["Dart"].clone());
    let mut shop = Vec::new();
    for i in 0..LAND + 2 {
        let id = format!("{}{i:02}", if i < LAND { "Land" } else { "Water" });
        v["towers"][&id] = tower.clone();
        v["towers"][&id]["radius"] = json!([6.0, 7.0, 8.0, 9.5][i % 4]);
        if i >= LAND { v["towers"][&id]["areas"] = json!([1]); }
        v["tower_tiers"][&id] = tiers.clone();
        shop.push(json!({ "id": id, "cost": 200 + 50 * i, "set": 1, "hero": false, "icon": null }));
    }
    v["shop"] = json!(shop);
    v["map"]["areas"] = json!([{ "type": 1, "points": POND }]);
    let mut g = Game::new(serde_json::from_value(v).expect("the fixture with a pond"));
    g.cash = cash;
    g
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Power { id: u32, ready: bool, aimed: bool }

pub struct Round {
    pub game: Game,
    cam: Camera3D,
    flat: crate::View,
    size: Vec2,
    pub selected: Option<usize>,
    pub placing: Option<usize>,
    /// Being aimed: an ability's id, or a Power (1000 and up).
    pub aiming: Option<u32>,
    pub bar: Vec<Power>,
    scrolled: f32,
    marked: usize,
    menu: bool,
    /// A question over the match, and its answer.
    pub ask: bool,
    /// The menu has this many buttons (Powers 9, the sandbox's bloons more than fit), and is scrolled this far.
    slots: usize,
    rolled: f32,
    wheel: f32,
    /// An obstacle on the map, and whether its button is up.
    pub rock: Option<([f32; 2], bool)>,
    pub cleared: bool,
    pub answer: Option<bool>,
    /// A tower that walks about: which, and its way.
    pub walker: Option<(usize, Vec2)>,
    pressed: Option<Vec2>,
    /// What happened: abilities used, points aimed at, upgrades (tower, path), sold, small buttons, tried to place where it doesn't fit.
    pub used: Vec<u32>,
    pub aimed: Vec<(u32, [f32; 2])>,
    pub upgraded: Vec<(u64, usize)>,
    pub sold: Vec<u64>,
    pub small: Vec<usize>,
    pub lying: usize,
    pub other: usize,
}

impl Round {
    pub fn new(size: Vec2) -> Self {
        Self { game: game(1e7), cam: crate::render3d::camera([0.0, 0.0], size.x, size.y), flat: crate::View { s: 1.0, ox: 0.0, oy: 0.0, zmax: 0.0, xmin: 0.0 }, size,
            selected: None, placing: None, aiming: None, bar: Vec::new(), scrolled: 0.0, marked: 0, menu: false, slots: 9, rolled: 0.0, wheel: 0.0, rock: None, cleared: false, ask: false, answer: None, walker: None, pressed: None,
            used: vec![], aimed: vec![], upgraded: vec![], sold: vec![], small: vec![], lying: 0, other: 0 }
    }
    fn field(&self) -> Field<'_> { Field { game: &self.game, hud: None, coop: None, cam: Some(&self.cam), flat: &self.flat, size: self.size, selected: self.selected, placing: self.placing, aiming: self.aiming.is_some(), popup: false } }
    pub fn screen(&self, p: [f32; 2]) -> Vec2 { crate::render3d::to_screen(&self.cam, [p[0], 0.0, p[1]], self.size.x, self.size.y) }
    pub fn ground(&self, at: Vec2) -> Option<[f32; 2]> { crate::render3d::pick_ground(&self.cam, at, self.size.x, self.size.y) }
    /// Pixels a map unit is wide.
    pub fn unit(&self) -> f32 { (self.screen([10.0, 0.0]) - self.screen([0.0, 0.0])).length() / 10.0 }
    fn scale(&self) -> f32 { crate::render3d::layout(self.size.x, self.size.y).scale }

    fn tile(&self, i: usize) -> Rect {
        let (l, s) = (crate::render3d::layout(self.size.x, self.size.y), self.scale());
        Rect::new(l.shop.x + (60.0 + 250.0 * (i % 2) as f32) * s, l.shop.y + (190.0 + 230.0 * (i / 2) as f32) * s - self.scrolled, 230.0 * s, 210.0 * s)
    }
    fn window(&self) -> Rect { let (l, s) = (crate::render3d::layout(self.size.x, self.size.y), self.scale()); Rect::new(l.shop.x, l.shop.y + 180.0 * s, l.shop.w, 1000.0 * s) }
    fn powers(&self) -> Rect { let (l, s) = (crate::render3d::layout(self.size.x, self.size.y), self.scale()); Rect::new(l.shop.x + 60.0 * s, l.shop.bottom() - 220.0 * s, 200.0 * s, 180.0 * s) }
    /// The tower panel, on the side the tower isn't, and its small buttons.
    pub fn panel(&self) -> Option<Rect> {
        let t = self.game.towers.get(self.selected?)?;
        let (l, s) = (crate::render3d::layout(self.size.x, self.size.y), self.scale());
        Some(Rect::new(if t.pos[0] < 0.0 { l.map.right() - 560.0 * s } else { l.map.x }, l.map.y, 560.0 * s, l.map.h * 0.85))
    }
    pub fn little(&self, i: usize) -> Option<Rect> { let (p, s) = (self.panel()?, self.scale()); Some(Rect::new(p.x + 40.0 * s + 130.0 * s * i as f32, p.y + 420.0 * s, 90.0 * s, 90.0 * s)) }
    fn icon(&self, i: usize) -> Vec2 { let (l, s) = (crate::render3d::layout(self.size.x, self.size.y), self.scale()); vec2(l.map.x + (120.0 + 130.0 * i as f32) * s, l.map.bottom() - 90.0 * s) }
    fn on_bar(&self, at: Vec2) -> Option<usize> { (0..self.bar.len()).find(|i| self.icon(*i).distance(at) < 55.0 * self.scale()) }
    /// The Powers menu over the shop.
    pub fn slot(&self, i: usize) -> Rect { let w = self.window(); let s = self.scale(); Rect::new(w.x + (50.0 + 170.0 * (i % 3) as f32) * s, w.y + (30.0 + 190.0 * (i / 3) as f32) * s - self.rolled, 150.0 * s, 170.0 * s) }
    fn slot_at(&self, at: Vec2) -> Option<usize> { if self.window().contains(at) { (0..self.slots).find(|i| self.slot(*i).contains(at)) } else { None } }
    /// The obstacle's button, over it.
    fn clear(&self) -> Option<Rect> { let (at, up) = self.rock?; let (c, s) = (self.screen(at), self.scale()); up.then(|| Rect::new(c.x - 90.0 * s, c.y - 190.0 * s, 180.0 * s, 110.0 * s)) }

    /// The question's yes and no.
    fn reply(&self, yes: bool) -> Rect { let (l, s) = (crate::render3d::layout(self.size.x, self.size.y), self.scale()); let c = l.ui.center(); Rect::new(c.x + (if yes { 80.0 } else { -380.0 }) * s, c.y + 145.0 * s, 300.0 * s, 110.0 * s) }

    pub fn put(&mut self, kind: usize, at: [f32; 2]) -> bool { let ok = self.game.can_place(self.def(kind), at) && self.game.place(self.def(kind), at); self.selected = None; ok }
    /// The shop's nth tower among the game's.
    pub fn def(&self, kind: usize) -> usize { let id = &self.game.shop[kind].id; self.game.tower_defs.iter().position(|(n, _)| n == id).unwrap() }
    pub fn id(&self, i: usize) -> u64 { self.game.towers[i].id }
    pub fn chosen(&self) -> Option<u64> { self.selected.map(|t| self.id(t)) }
    /// A base of this many towers.
    pub fn build(&mut self, p: &mut Player, count: usize) {
        let mut tries = 0;
        while self.game.towers.len() < count && tries < 60_000 { tries += 1; let kind = p.dice.below(LAND); let at = [p.dice.between(-140.0, 140.0), p.dice.between(-108.0, 108.0)]; self.put(kind, at); }
    }

    fn click(&mut self, at: Vec2) {
        if self.ask { if let Some(yes) = [true, false].into_iter().find(|y| self.reply(*y).contains(at)) { (self.ask, self.answer) = (false, Some(yes)); } else { self.other += 1; } return; }
        let hud = self.state(at).over_hud;
        if hud {
            if self.clear().is_some_and(|r| r.contains(at)) { (self.rock, self.cleared) = (None, true); return; }
            if self.menu { if let Some(i) = self.slot_at(at) { (self.menu, self.aiming) = (false, Some(1000 + i as u32)); return; } }
            if self.powers().contains(at) { self.menu = !self.menu; self.selected = None; return; }
            if let Some(i) = (0..4).find(|i| self.little(*i).is_some_and(|r| r.contains(at))) { self.small.push(i); if i == 3 { self.aiming = Some(500); } return; }
            // (A tower let go over the shop goes back.)
            if self.placing.take().is_none() { self.other += 1; }
            return;
        }
        let Some(p) = self.ground(at) else { return };
        if let Some(id) = self.aiming.take() { self.aimed.push((id, p)); }
        else if let Some(def) = self.placing { if self.game.can_place(def, p) && self.game.place(def, p) { (self.placing, self.selected) = (None, Some(self.game.towers.len() - 1)); } else { self.lying += 1; } }
        else if self.rock.is_some_and(|(q, _)| (q[0] - p[0]).hypot(q[1] - p[1]) < 8.0) { self.rock.as_mut().unwrap().1 = true; }
        else { if let Some(r) = self.rock.as_mut() { r.1 = false; } self.selected = self.game.tower_at(p).filter(|t| Some(*t) != self.selected); }
    }
}

impl Ask for Round {
    fn state(&self, at: Vec2) -> MatchView {
        let v = self.field().state(at);
        let over = v.over_hud || self.panel().is_some_and(|r| r.contains(at)) || self.on_bar(at).is_some() || self.clear().is_some_and(|r| r.contains(at));
        let l = crate::render3d::layout(self.size.x, self.size.y);
        MatchView {
            modal: self.ask, over_hud: over, on_tower: v.on_tower && !over, can_cancel: v.can_cancel || self.menu, in_menu: self.menu && (self.selected.is_none() || over), over_list: l.shop.contains(at),
            sell: self.panel().map(|p| vec2(p.center().x, p.bottom() - 60.0 * self.scale())), powers: Some(self.powers().center()), ..v
        }
    }
    fn towers(&self) -> Vec<Tower> {
        let panel = self.panel();
        self.field().towers().into_iter().map(|t| Tower { covered: t.covered || panel.is_some_and(|p| p.contains(t.at)) || self.on_bar(t.at).is_some(), ..t }).collect()
    }
    fn shop(&self) -> Vec<Item> { self.field().shop() }
    fn tile_at(&self, at: Vec2) -> Option<usize> { if self.menu || !self.window().contains(at) { return None; } (0..self.game.shop.len()).find(|i| self.tile(*i).contains(at)) }
    fn tiles(&self) -> Vec<Tile> { let w = self.window(); (0..self.game.shop.len()).map(|i| self.tile(i)).map(|rect| Tile { rect, shows: rect.y >= w.y - 1.0 && rect.bottom() <= w.bottom() + 1.0 }).collect() }
    fn marked(&self) -> usize { self.marked }
    fn panel_slots(&self) -> [Slot; 4] {
        let (Some(p), s) = (self.panel(), self.scale()) else { return Default::default() };
        std::array::from_fn(|i| Slot { there: true, at: Some(vec2(p.x + 420.0 * s, p.y + if i == 3 { 300.0 } else { 590.0 + 130.0 * i as f32 } * s)), can: Can::Yes })
    }
    fn abilities(&self) -> Vec<Ability> { self.bar.iter().enumerate().map(|(i, b)| Ability { id: b.id as u64, at: self.icon(i), ready: b.ready }).collect() }
    fn around(&self, tower: u64, off: Vec2) -> Option<Vec2> { self.field().around(tower, off) }
    fn fits(&self, at: Vec2) -> bool { self.placing.is_some() && !self.state(at).over_hud && self.field().fits(at) }
}

impl World for Round {
    fn frame(&mut self, d: &mut Desk) {
        d.show(Place::Match);
        let (mut a, mut b) = (Vec::new(), Vec::new());
        turn(true, self.size, &mut a, &mut b);
        if self.menu {
            // (The menu's own wheel: 150 units a notch, as the shop's.)
            let (view, last) = (self.window(), self.slot(self.slots - 1).bottom() + self.rolled);
            if view.contains(d.pointer) { self.rolled = (self.rolled - (d.wheel - self.wheel) * 150.0 * self.scale()).clamp(0.0, (last + 20.0 * self.scale() - view.bottom()).max(0.0)); }
            for i in 0..self.slots { let r = self.slot(i); drawn(r.intersect(view).unwrap_or(Rect::new(r.x, view.y, 0.0, 0.0)), r, Some(view), "Power"); }
        }
        self.wheel = d.wheel;
        if let Some(r) = self.clear() { drawn(r, r, None, "Clear"); }
        for r in (0..4).filter_map(|i| self.little(i)).chain([self.powers()]) { drawn(r, r, None, "Small"); }
        // (As the popups do: what they lie over is still drawn, and takes no click.)
        if self.ask { curtain(); for y in [true, false] { let r = self.reply(y); drawn(r, r, None, if y { "Yes" } else { "No" }); } }
        turn(true, self.size, &mut d.core.targets, &mut d.core.away);
        if let Some((i, way)) = self.walker.as_mut() {
            let t = &mut self.game.towers[*i];
            for (k, w) in [way.x, way.y].into_iter().enumerate() { t.pos[k] += w * d.dt; }
            if t.pos[0].abs() > 135.0 { way.x = -way.x.abs() * t.pos[0].signum(); }
            if t.pos[1].abs() > 100.0 { way.y = -way.y.abs() * t.pos[1].signum(); }
        }
        let did = d.play(self);
        if let Some(i) = d.marked.take() { self.mark(i); }
        for what in did {
            match what {
                Did::Down => self.pressed = Some(d.pointer),
                Did::Dropped => self.pressed = None,
                Did::Up => if self.pressed.take().is_some() { self.click(d.pointer); },
                Did::KeyDown(KeyCode::Escape) => if self.placing.take().is_none() && self.aiming.take().is_none() { if self.menu { self.menu = false; } else { self.selected = None; } },
                Did::Take(id) => { let i = self.game.shop.iter().position(|s| s.id == id).unwrap(); self.mark(i); (self.placing, self.selected, self.menu) = (Some(self.def(i)), None, false); }
                Did::Ask(what) => {
                    if let Some(n) = what.strip_prefix("ability") {
                        let i = n.parse::<usize>().unwrap() - 1;
                        if let Some(b) = self.bar.get_mut(i).filter(|b| b.ready) { b.ready = false; self.used.push(b.id); if b.aimed { self.aiming = Some(b.id); } }
                    } else if let Some(t) = self.selected {
                        match what.as_str() {
                            "upgrade1" | "upgrade2" | "upgrade3" => self.upgraded.push((self.id(t), what.as_bytes()[7] as usize - b'1' as usize)),
                            "sell" => { self.sold.push(self.id(t)); self.game.sell_ui(t); self.selected = None; }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
impl Round {
    fn mark(&mut self, i: usize) {
        self.marked = i;
        let (r, w) = (self.tile(i), self.window());
        if r.y < w.y { self.scrolled -= w.y - r.y; } else if r.bottom() > w.bottom() { self.scrolled += r.bottom() - w.bottom(); }
    }
}

struct Hands { p: Player, w: Round, pace: Pace, t: Try }

impl Hands {
    fn new(set: Setting) -> Self {
        let mut me = Self { p: Player::new(set, Place::Match), w: Round::new(set.size), pace: Pace::learn(set, |_| {}), t: Try::default() };
        me.p.desk.pointer = me.w.screen([0.0, 0.0]);
        me
    }
    fn press(&mut self, b: Button) { self.p.press(&mut self.w, b); }
    fn steer(&mut self, to: [f32; 2], near: f32) -> bool { let (at, near) = (self.w.screen(to), near * self.w.unit()); self.p.steer(&mut self.w, &self.pace, at, near) }

    /// So many tiers of one path of the selected tower, as fast as it goes: the D-pad once, then A for each.
    fn tiers(&mut self, path: Button, count: usize, at: f64) -> f64 {
        let mut at = self.p.press_at(path, at) + 0.07;
        for _ in 0..count { at = self.p.press_at(Button::South, at) + 0.07; }
        at
    }

    /// A tower from the shop: a few along with the bumpers, further with the D-pad.
    fn take(&mut self, kind: usize) -> bool {
        for _ in 0..40 {
            if self.w.placing == Some(self.w.def(kind)) { return true; }
            let on = self.w.marked;
            if let Some(now) = self.w.placing {
                let now = (0..self.w.game.shop.len()).find(|i| self.w.def(*i) == now).unwrap() as isize;
                if (kind as isize - now).abs() <= 2 { self.press(if kind as isize > now { Button::R1 } else { Button::L1 }); } else { self.press(Button::East); }
            } else if self.w.tile_at(self.p.desk.pointer).is_none() { self.press(Button::Down); }
            else if on == kind { self.press(Button::South); }
            else {
                let (rows, across) = (kind as isize / 2 - on as isize / 2, kind % 2 != on % 2);
                let b = if rows > 0 { Button::Down } else if rows < 0 { Button::Up } else if across && kind % 2 == 1 { Button::Right } else { Button::Left };
                // (As many as it sees rows, one after the other.)
                let mut at = self.p.now();
                for _ in 0..rows.unsigned_abs().clamp(1, 5) { at = self.p.press_at(b, at) + 0.07; }
                self.p.look(&mut self.w);
            }
        }
        self.t.stuck += 1;
        false
    }
    /// The tower in hand goes there, give or take `near` map units: the hand, then tiny steps, then A once the ring says it fits.
    fn place(&mut self, to: [f32; 2], near: f32) -> bool {
        let count = self.w.game.towers.len();
        for _ in 0..3 {
            if !self.steer(to, near) { self.t.stuck += 1; return false; }
            for _ in 0..12 {
                let here = self.w.ground(self.p.desk.pointer).unwrap_or(to);
                let (dx, dy) = (to[0] - here[0], to[1] - here[1]);
                if self.w.fits(self.p.desk.pointer) && dx.hypot(dy) <= near { break; }
                let (b, n) = if dx.abs() > dy.abs() { (if dx > 0.0 { Button::Right } else { Button::Left }, dx.abs()) } else { (if dy > 0.0 { Button::Up } else { Button::Down }, dy.abs()) };
                let mut at = self.p.now();
                for _ in 0..(n.round() as usize).clamp(1, 4) { at = self.p.press_at(b, at) + 0.06; }
                self.p.look(&mut self.w);
            }
            self.press(Button::South);
            if self.w.game.towers.len() > count {
                let at = self.w.game.towers[count].pos;
                if (at[0] - to[0]).hypot(at[1] - to[1]) > near + 3.0 { self.t.wrong += 1; return false; }
                return true;
            }
            if self.w.placing.is_none() { self.t.wrong += 1; return false; }
        }
        self.t.stuck += 1;
        false
    }
    /// The tower in hand beside this one: hops of the right stick, and A. The left stick when that goes nowhere.
    fn beside(&mut self, i: usize, near: f32) -> bool {
        let (to, count) = (self.w.game.towers[i].pos, self.w.game.towers.len());
        let mut been: Vec<Vec2> = Vec::new();
        for _ in 0..if HOPS { 12 } else { 0 } {
            let hand = self.p.desk.pointer;
            if self.w.ground(hand).is_some_and(|p| (p[0] - to[0]).hypot(p[1] - to[1]) <= near) { self.press(Button::South); break; }
            // (Round in circles: with the left stick.)
            if been.iter().any(|b| b.distance(hand) < 2.0) { break; }
            been.push(hand);
            let way = (self.w.screen(to) - hand).normalize_or_zero();
            self.p.push(1, vec2(way.x, -way.y), self.p.now(), 0.06);
            self.p.look(&mut self.w);
        }
        if self.w.game.towers.len() == count {
            if HOPS { self.t.stuck += 1; }
            let hand = self.w.ground(self.p.desk.pointer).unwrap_or(to);
            let Some(at) = self.room(to, hand) else { return false };
            if !self.place(at, 2.0) { return false; }
        }
        let at = self.w.game.towers[count].pos;
        let ok = (at[0] - to[0]).hypot(at[1] - to[1]) <= near;
        if !ok { self.t.wrong += 1; }
        ok
    }
    /// The open spot for the tower in hand nearest to this point, on the hand's side.
    fn room(&self, to: [f32; 2], hand: [f32; 2]) -> Option<[f32; 2]> {
        let def = self.w.placing?;
        (0..80).find_map(|r| (0..32).map(|k| Vec2::from_angle(k as f32 * 0.19635) * r as f32 * 0.5).map(|v| [to[0] + v.x, to[1] + v.y])
            .filter(|p| self.w.game.can_place(def, *p) && !self.w.state(self.w.screen(*p)).over_hud)
            .min_by(|a, b| (a[0] - hand[0]).hypot(a[1] - hand[1]).total_cmp(&(b[0] - hand[0]).hypot(b[1] - hand[1]))))
    }
    /// Selects this tower: pushes of the right stick its way, the hand when that goes nowhere.
    fn choose(&mut self, id: u64) -> bool {
        let mut been = Vec::new();
        for n in 0..14 {
            if self.w.chosen() == Some(id) { return true; }
            let Some(i) = self.w.game.towers.iter().position(|t| t.id == id) else { return false };
            let to = self.w.screen(self.w.game.towers[i].pos);
            let from = self.w.selected.map_or(self.p.desk.pointer, |t| self.w.screen(self.w.game.towers[t].pos));
            let was = self.w.chosen();
            if n > 0 && (been.contains(&was) || n > 9) {
                // (Round in circles: with the hand, and A.)
                self.t.stuck += 1;
                let near = 5.0 * self.w.unit();
                self.p.steer(&mut self.w, &self.pace, to, near);
                self.press(Button::South);
                if self.w.chosen() != Some(id) { self.t.wrong += 1; }
                been.clear();
                continue;
            }
            been.push(was);
            let way = (to - from).normalize_or_zero();
            self.p.push(1, vec2(way.x, -way.y), self.p.now(), 0.06);
            self.p.look(&mut self.w);
        }
        self.w.chosen() == Some(id)
    }
    /// Somewhere this kind fits with `free` units to spare.
    fn spot(&mut self, kind: usize, free: f32, within: [f32; 4]) -> [f32; 2] {
        let def = self.w.def(kind);
        for _ in 0..200_000 {
            let p = [self.p.dice.between(within[0], within[1]), self.p.dice.between(within[2], within[3])];
            if (0..8).map(|k| Vec2::from_angle(k as f32 * 0.785) * free).all(|v| self.w.game.can_place(def, [p[0] + v.x, p[1] + v.y])) && self.w.game.can_place(def, p) && !self.w.state(self.w.screen(p)).over_hud { return p; }
        }
        panic!("no room for {kind} in {within:?}")
    }
}

const MAP: [f32; 4] = [-140.0, 140.0, -105.0, 105.0];

pub struct Job { pub name: &'static str, run: fn(&mut Hands) -> bool }

pub const JOBS: [Job; 26] = [
    Job { name: "First game: two towers, upgrades, a round, back to the first", run: |h| {
        h.w.bar = vec![Power { id: 1, ready: true, aimed: false }];
        let (a, b) = (h.spot(0, 5.0, MAP), h.spot(3, 5.0, MAP));
        h.press(Button::R1);
        if h.w.placing.is_none() || !h.place(a, 5.0) { return false; }
        let at = h.p.now(); h.tiers(Button::Up, 2, at); h.p.look(&mut h.w);
        h.press(Button::West);
        h.press(Button::R1); h.press(Button::R1);
        if (a[0] - b[0]).hypot(a[1] - b[1]) < 25.0 || !h.place(b, 5.0) { return h.w.game.towers.len() == 1 && h.t == Try::default(); }
        let first = h.w.id(0);
        if !h.choose(first) { return false; }
        let at = h.p.now(); h.tiers(Button::Down, 1, at); h.p.look(&mut h.w);
        h.press(Button::R2); h.press(Button::South);
        h.w.upgraded == [(first, 0), (first, 0), (first, 2)] && h.w.used == [1]
    } },
    Job { name: "Take any tower from the shop, place it in the open", run: |h| { let k = h.p.dice.below(LAND); let at = h.spot(k, 6.0, MAP); h.take(k) && h.place(at, 6.0) } },
    Job { name: "Place in a gap that just fits", run: |h| {
        // Between two towers, 0.8 units to spare on each side.
        let at = loop { let at = h.spot(0, 0.0, MAP); let r = 6.0 + 6.0 + 0.8; if h.w.put(0, [at[0] - r, at[1]]) { if h.w.put(0, [at[0] + r, at[1]]) && h.w.game.can_place(h.w.def(0), at) { break at; } h.w.game.towers.clear(); } };
        h.take(0) && h.place(at, 2.0)
    } },
    Job { name: "Place right beside a tower, in a base of 10", run: |h| next_to(h, 10) },
    Job { name: "Place right beside a tower, in a base of 40", run: |h| next_to(h, 40) },
    Job { name: "Place on the water", run: |h| { let at = h.spot(LAND, 3.0, [-135.0, -75.0, 15.0, 90.0]); h.take(LAND) && h.place(at, 4.0) } },
    Job { name: "Place at the map's edge", run: |h| { let k = h.p.dice.below(LAND); let at = if h.p.dice.below(2) == 0 { h.spot(k, 0.0, [-148.0, 148.0, 100.0, 114.0]) } else { h.spot(k, 0.0, [130.0, 148.0, -100.0, 100.0]) }; h.take(k) && h.place(at, 5.0) } },
    Job { name: "Select a tower in a base of 10", run: |h| base(h, 10) },
    Job { name: "Select a tower in a base of 40", run: |h| base(h, 40) },
    Job { name: "Select a tower in a base of 100", run: |h| base(h, 100) },
    Job { name: "Upgrade five towers, two each", run: |h| {
        h.w.build(&mut h.p, 12);
        let mut want = Vec::new();
        for _ in 0..5 {
            let (id, path) = (h.w.id(h.p.dice.below(12)), h.p.dice.below(3));
            if !h.choose(id) { return false; }
            let b = [Button::Up, Button::Right, Button::Down][path];
            let at = h.p.now();
            h.tiers(b, 2, at);
            h.p.look(&mut h.w);
            want.extend([(id, path); 2]);
        }
        h.w.upgraded == want
    } },
    Job { name: "Three abilities, as fast as it goes", run: |h| {
        h.w.bar = (0..6).map(|i| Power { id: i, ready: i != 1, aimed: false }).collect();
        // (Learned: RT, then A A A without looking.)
        let mut at = h.p.press_at(Button::R2, h.p.now()) + 0.08;
        for _ in 0..3 { at = h.p.press_at(Button::South, at) + 0.07; }
        h.p.look(&mut h.w);
        h.w.used == [0, 2, 3]
    } },
    Job { name: "One ability, while the bar changes under the hand", run: |h| {
        h.w.bar = (0..5).map(|i| Power { id: i, ready: true, aimed: false }).collect();
        let n = 1 + h.p.dice.below(3);
        for _ in 0..n { h.press(Button::R2); }
        let want = n as u32 - 1;
        // As A goes down an ability before it goes (its tower is sold), or a new one comes in front.
        let when = h.p.now() + h.p.dice.between(-0.03, 0.1) as f64;
        h.p.press_at(Button::South, h.p.now() + 0.05);
        while h.p.now() < when { h.p.frame(&mut h.w); }
        if h.p.dice.below(2) == 0 && want > 0 { h.w.bar.remove(0); } else { h.w.bar.insert(0, Power { id: 9, ready: true, aimed: false }); }
        h.p.look(&mut h.w);
        if !h.w.used.iter().all(|u| *u == want) { h.t.wrong += 1; }
        h.w.used == [want]
    } },
    Job { name: "An ability aimed at a tower", run: |h| {
        h.w.build(&mut h.p, 12);
        h.w.bar = vec![Power { id: 7, ready: true, aimed: true }];
        h.press(Button::R2); h.press(Button::South);
        let i = h.p.dice.below(12);
        let (at, r) = (h.w.game.towers[i].pos, 6.0);
        // (Jump near it, the rest with the hand.)
        for _ in 0..4 {
            let to = h.w.screen(at);
            if h.p.desk.pointer.distance(to) < r * h.w.unit() { break; }
            let way = (to - h.p.desk.pointer).normalize();
            h.p.push(1, vec2(way.x, -way.y), h.p.now(), 0.06);
            h.p.look(&mut h.w);
        }
        if !h.steer(at, r) { return false; }
        h.press(Button::South);
        h.w.aimed.len() == 1 && h.w.aimed[0].0 == 7 && (h.w.aimed[0].1[0] - at[0]).hypot(h.w.aimed[0].1[1] - at[1]) < 10.0
    } },
    Job { name: "A small button in the tower panel, then a target point", run: |h| {
        h.w.build(&mut h.p, 8);
        let id = h.w.id(h.p.dice.below(8));
        if !h.choose(id) { return false; }
        let r = h.w.little(3).unwrap();
        if !h.p.steer(&mut h.w, &h.pace, r.center(), r.w * 0.45) { return false; }
        h.press(Button::South);
        if h.w.small != [3] { h.t.wrong += 1; return false; }
        let to = h.spot(0, 0.0, MAP);
        if !h.steer(to, 5.0) { return false; }
        h.press(Button::South);
        h.w.aimed.len() == 1 && (h.w.aimed[0].1[0] - to[0]).hypot(h.w.aimed[0].1[1] - to[1]) <= 6.0
    } },
    Job { name: "A Power from its menu, onto the map", run: |h| {
        h.press(Button::Select);
        let n = h.p.dice.below(9);
        for _ in 0..12 {
            let at = (0..9).find(|i| h.w.slot(*i).contains(h.p.desk.pointer));
            if at == Some(n) { break; }
            let b = match at { None => Button::Up, Some(a) if a / 3 < n / 3 => Button::Down, Some(a) if a / 3 > n / 3 => Button::Up, Some(a) if a < n => Button::Right, _ => Button::Left };
            h.press(b);
        }
        h.press(Button::South);
        if h.w.aiming != Some(1000 + n as u32) { h.t.wrong += 1; return false; }
        let to = h.spot(0, 0.0, MAP);
        if !h.steer(to, 5.0) { return false; }
        h.press(Button::South);
        h.w.aimed.len() == 1
    } },
    Job { name: "Sandbox: a bloon far down its menu", run: |h| {
        h.w.slots = 45;
        h.press(Button::Select);
        let n = 15 + h.p.dice.below(30);
        for _ in 0..40 {
            let at = h.w.slot_at(h.p.desk.pointer);
            if at == Some(n) { break; }
            let b = match at { None => Button::Up, Some(a) if a / 3 < n / 3 => Button::Down, Some(a) if a / 3 > n / 3 => Button::Up, Some(a) if a < n => Button::Right, _ => Button::Left };
            h.press(b);
        }
        h.press(Button::South);
        h.w.aiming == Some(1000 + n as u32) || { h.t.wrong += 1; false }
    } },
    Job { name: "An obstacle on the map, and its button", run: |h| {
        let at = h.spot(0, 0.0, [-120.0, 120.0, -90.0, 70.0]);
        h.w.rock = Some((at, false));
        if !h.steer(at, 6.0) { return false; }
        h.press(Button::South);
        let Some(r) = h.w.clear() else { h.t.wrong += 1; return false };
        if !h.p.steer(&mut h.w, &h.pace, r.center(), r.h * 0.45) { return false; }
        h.press(Button::South);
        h.w.cleared
    } },
    Job { name: "A Power with the stick, as the sheet says", run: |h| {
        h.press(Button::Select);
        let n = h.p.dice.below(9);
        for _ in 0..12 {
            let at = (0..9).find(|i| h.w.slot(*i).contains(h.p.desk.pointer));
            if at == Some(n) { break; }
            let to = h.w.slot(n).center() - h.p.desk.pointer;
            let way = if to.y.abs() > h.w.slot(n).h * 0.6 { vec2(0.0, -to.y.signum()) } else { vec2(to.x.signum(), 0.0) };
            h.p.push(0, way, h.p.now(), 0.05);
            h.p.look(&mut h.w);
        }
        h.press(Button::South);
        if h.w.aiming != Some(1000 + n as u32) { h.t.wrong += 1; return false; }
        true
    } },
    Job { name: "A question over the match (temple, Paragon): yes or no", run: |h| {
        h.w.ask = true;
        let yes = h.p.dice.below(2) == 0;
        h.p.look(&mut h.w);
        for _ in 0..8 {
            if h.w.reply(yes).contains(h.p.desk.pointer) { break; }
            let x = (h.w.reply(yes).center().x - h.p.desk.pointer.x).signum();
            h.p.push(0, vec2(x, 0.0), h.p.now(), 0.05);
            h.p.look(&mut h.w);
        }
        h.press(Button::South);
        h.w.answer == Some(yes)
    } },
    Job { name: "Select a hero that walks about", run: |h| {
        h.w.build(&mut h.p, 25);
        let way = Vec2::from_angle(h.p.dice.between(0.0, 6.28)) * 18.0;
        h.w.walker = Some((h.p.dice.below(25), way));
        let id = h.w.id(h.w.walker.unwrap().0);
        h.choose(id)
    } },
    Job { name: "Ten quick presses, ten upgrades", run: |h| {
        h.w.build(&mut h.p, 5);
        let id = h.w.id(0);
        if !h.choose(id) { return false; }
        let mut at = h.p.now();
        at = h.p.press_at(Button::Up, at) + 0.055;
        for _ in 0..10 { let up = at + 0.055; h.p.hold(Button::South, at, up); at = up + 0.055; }
        h.p.look(&mut h.w);
        let n = h.w.upgraded.len();
        if n != 10 { h.t.wrong += n.abs_diff(10); }
        n == 10
    } },
    Job { name: "Both paths of one tower: two tiers, then two of another", run: |h| {
        h.w.build(&mut h.p, 12);
        let (id, a) = (h.w.id(h.p.dice.below(12)), h.p.dice.below(3));
        if !h.choose(id) { return false; }
        let b = (a + 1 + h.p.dice.below(2)) % 3;
        let mut at = h.p.now();
        for p in [a, b] { at = h.tiers([Button::Up, Button::Right, Button::Down][p], 2, at); }
        h.p.look(&mut h.w);
        h.w.upgraded == [(id, a), (id, a), (id, b), (id, b)]
    } },
    Job { name: "To the shop, having forgotten that a tower is selected", run: |h| {
        h.w.build(&mut h.p, 6);
        let id = h.w.id(h.p.dice.below(6));
        if !h.choose(id) { return false; }
        // The D-pad, twice down as in the shop. Then it sees where the hand is, and B.
        let at = h.p.press_at(Button::Down, h.p.now()) + 0.07;
        h.p.press_at(Button::Down, at);
        h.p.look(&mut h.w);
        h.press(Button::East);
        let k = h.p.dice.below(6);
        let ok = h.take(k);
        h.t.wrong += h.w.upgraded.len();
        ok && h.w.upgraded.is_empty()
    } },
    Job { name: "Sell a tower, and only that one", run: |h| {
        h.w.build(&mut h.p, 10);
        let id = h.w.id(h.p.dice.below(10));
        if !h.choose(id) { return false; }
        let at = h.p.now();
        h.p.hold(Button::North, at, at + 0.75);
        h.p.look(&mut h.w);
        h.w.sold == [id]
    } },
    Job { name: "The same tower three times over", run: |h| {
        let k = h.p.dice.below(6);
        for n in 0..3 { let at = h.spot(k, 5.0, MAP); if n == 0 { if !h.take(k) { return false; } } else { h.press(Button::R1); } if h.w.placing != Some(h.w.def(k)) { h.t.wrong += 1; return false; } if !h.place(at, 5.0) { return false; } }
        true
    } },
];

/// The right stick hops with a tower in hand.
const HOPS: bool = true;

/// As near to one tower as it fits, give or take 3 map units.
fn next_to(h: &mut Hands, count: usize) -> bool {
    h.w.build(&mut h.p, count);
    if !h.take(0) { return false; }
    for _ in 0..200 {
        let i = h.p.dice.below(count.min(h.w.game.towers.len()));
        let to = h.w.game.towers[i].pos;
        let Some(at) = h.room(to, [0.0, 0.0]) else { continue };
        let near = (at[0] - to[0]).hypot(at[1] - to[1]);
        // (One with room right beside it.)
        if near < 20.0 { return h.beside(i, near + 3.0); }
    }
    false
}

fn base(h: &mut Hands, count: usize) -> bool {
    h.w.build(&mut h.p, count);
    let n = h.w.game.towers.len();
    let (a, b) = (h.p.dice.below(n), h.p.dice.below(n));
    h.w.selected = Some(a);
    h.p.desk.pointer = h.w.screen(h.w.game.towers[a].pos);
    h.p.wait(&mut h.w, 0.1);
    let id = h.w.id(b);
    h.choose(id)
}

pub fn play(job: &Job, set: Setting) -> (Try, usize, f64) {
    let mut h = Hands::new(set);
    h.p.wait(&mut h.w, 0.3);
    let (start, presses) = (h.p.now(), h.p.presses);
    h.t.done = (job.run)(&mut h);
    h.t.wrong += h.w.lying + h.w.other;
    (h.t, h.p.presses - presses, h.p.now() - start)
}
