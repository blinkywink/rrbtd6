//! What the controller may know about the match (`controller::Field`): the game and the HUD, to
//! look at only. Built on the frames a controller is connected.
use crate::controller::{Ability, Can, Field as Ask, Item, MatchView, Slot, Tile, Tower};
use crate::game::Game;
use crate::hud::Hud;
use macroquad::prelude::*;
use std::hash::{Hash, Hasher};

pub struct Field<'a> {
    pub game: &'a Game,
    pub hud: Option<&'a Hud>,
    pub coop: Option<&'a crate::coop_game::Runtime>,
    /// The 3D view's camera, or none in the 2D view (`flat`).
    pub cam: Option<&'a Camera3D>,
    pub flat: &'a crate::View,
    /// The window.
    pub size: Vec2,
    pub selected: Option<usize>,
    /// The tower in hand (tower_defs index).
    pub placing: Option<usize>,
    /// The next click on the map aims an ability, a point, a Power, an item.
    pub aiming: bool,
    /// An obstacle's or a map machine's button is up.
    pub popup: bool,
}

fn id_of(name: &str) -> u64 { let mut h = std::hash::DefaultHasher::new(); name.hash(&mut h); h.finish() }

impl Field<'_> {
    fn layout(&self) -> crate::render3d::Layout { crate::render3d::layout(self.size.x, self.size.y) }

    fn to_screen(&self, p: [f32; 2]) -> Vec2 {
        match self.cam {
            Some(cam) => crate::render3d::to_screen(cam, [p[0], 0.0, p[1]], self.size.x, self.size.y),
            None => self.flat.to_screen(p),
        }
    }

    /// The map point under a point of the screen, as main.rs finds the mouse's.
    fn to_map(&self, at: Vec2) -> Option<[f32; 2]> {
        let p = match self.cam {
            Some(cam) => crate::render3d::pick_ground(cam, at, self.size.x, self.size.y)?,
            None => self.flat.to_world(at),
        };
        p.iter().all(|v| v.is_finite() && v.abs() <= 4096.0).then_some(p)
    }

    fn over_hud(&self, at: Vec2) -> bool {
        !self.layout().map.contains(at) || self.hud.is_some_and(|h| h.blocks(at))
    }
}

impl Ask for Field<'_> {
    fn stick_keys(&self) -> Option<[KeyCode; 4]> {
        let k = self.game.mod_input_claims.stick()?.map(crate::mod_input::to_keycode);
        Some([k[0]?, k[1]?, k[2]?, k[3]?])
    }
    fn state(&self, pointer: Vec2) -> MatchView {
        let (game, hud) = (self.game, self.hud);
        let aiming = self.aiming || game.mod_runtime.pick_for(game.mod_view_slot()).is_some();
        MatchView {
            can_cancel: aiming || self.placing.is_some() || self.selected.is_some() || self.popup || hud.is_some_and(|h| h.geraldo.open || h.powers.open),
            modal: hud.is_some_and(|h| h.mod_ui.modal() || h.sandbox.typing() || h.named.editing() || h.temple_blocks() || h.mode_popup.is_open()),
            coop: self.coop.is_some(),
            selected: self.selected.and_then(|t| game.towers.get(t)).map(|t| t.id),
            placing: self.placing.and_then(|d| game.tower_defs.get(d)).map(|d| d.0.clone()),
            aiming,
            on_tower: self.to_map(pointer).is_some_and(|p| game.tower_at(p).is_some()),
            over_hud: self.over_hud(pointer),
            centre: self.layout().map.center(),
            unit: (self.to_screen([5.0, 0.0]) - self.to_screen([-5.0, 0.0])).length() / 10.0,
            in_menu: hud.is_some_and(|h| h.menu_open()) && (self.selected.is_none() || self.over_hud(pointer)),
            over_list: hud.is_some_and(|h| h.over_list(pointer)),
            confirm: hud.and_then(|h| h.confirm_button()),
            sell: hud.and_then(|h| h.sell_button()),
            powers: hud.and_then(|h| h.powers_button()),
        }
    }

    fn towers(&self) -> Vec<Tower> {
        let game = self.game;
        let frame = self.layout().map;
        // (In co-op one's own: a teammate's can be looked at with the hand. To place beside, anyone's.)
        game.towers.iter().enumerate().filter(|(_, t)| self.placing.is_some() || game.is_mine(t.id)).filter_map(|(i, t)| {
            // Where a click means this tower and not one it overlaps (`tower_at` takes the first),
            // clear of the HUD if it can be.
            let r = game.tower_defs[t.def].1.radius * 0.7;
            let spots = std::iter::once(t.pos).chain((0..8).map(|k| { let w = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * r; [t.pos[0] + w.x, t.pos[1] + w.y] }));
            let mut under = None;
            for p in spots {
                if game.tower_at(p) != Some(i) { continue; }
                let at = self.to_screen(p);
                if !frame.contains(at) { continue; }
                if !self.over_hud(at) { return Some(Tower { id: t.id, at, covered: false }); }
                under.get_or_insert(Tower { id: t.id, at, covered: true });
            }
            under
        }).collect()
    }

    fn shop(&self) -> Vec<Item> {
        // (Which can be bought: as hud.rs has it for the tiles.)
        let (game, hud) = (self.game, self.hud);
        let cash = game.cash - hud.map_or(0.0, |h| h.coop_pending_cash);
        let hero_out = hud.is_some_and(|h| h.coop_pending_hero) || game.towers.iter().any(|t| game.hero_def(t.def).is_some() && game.is_mine(t.id));
        game.shop.iter().map(|s| Item {
            id: s.id.clone(),
            hero: s.hero,
            dear: cash < s.cost && !game.locked.contains(&s.id) && !(s.hero && hero_out),
            can_buy: cash >= s.cost && !game.locked.contains(&s.id) && !(s.hero && hero_out) && game.tower_defs.iter().any(|(n, _)| *n == s.id),
        }).collect()
    }

    fn tile_at(&self, at: Vec2) -> Option<usize> { self.hud?.tile_at(at, self.game.shop.len()) }

    fn tiles(&self) -> Vec<Tile> { self.hud.map_or_else(Vec::new, |h| h.shop_tiles(self.game.shop.len())) }

    fn marked(&self) -> usize { self.hud.map_or(0, |h| h.marked_tile()) }

    fn panel_slots(&self) -> [Slot; 4] {
        // (What can be bought: as hud.rs has it for these buttons. A teammate's tower has nothing to press.)
        let game = self.game;
        let Some(t) = self.selected.filter(|t| game.towers.get(*t).is_some_and(|x| game.is_mine(x.id))) else { return Default::default() };
        let hero = game.hero_def(game.towers[t].def).is_some();
        let at = self.hud.map(|h| h.panel_buttons(hero)).unwrap_or_default();
        std::array::from_fn(|i| {
            if i == 3 { let there = !game.target_modes(t).is_empty(); return Slot { there, at: at[3], can: if there { Can::Yes } else { Can::No } }; }
            let shut = game.upgrade_block_id(t, i).is_some() || !game.next_is_paragon(t, i) && game.challenge_path_locked(t, i);
            let can = match game.next_upgrade(t, i).filter(|_| !shut) { None => Can::No, Some((_, cost)) if game.cash < cost => Can::Dear, Some(_) => Can::Yes };
            Slot { there: game.towers[t].paragon.is_none() && (!hero || i == 0), at: at[i], can }
        })
    }

    fn abilities(&self) -> Vec<Ability> {
        let Some(hud) = self.hud else { return Vec::new() };
        hud.ability_buttons().zip(self.game.ability_groups()).map(|(at, g)| Ability { id: id_of(&g.name), at, ready: g.ready > 0 }).collect()
    }

    fn around(&self, tower: u64, off: Vec2) -> Option<Vec2> {
        let p = self.game.towers.iter().find(|t| t.id == tower)?.pos;
        Some(self.to_screen([p[0] + off.x, p[1] + off.y])).filter(|at| self.layout().map.contains(*at))
    }

    fn fits(&self, at: Vec2) -> bool {
        match (self.placing, self.to_map(at)) {
            (Some(def), Some(p)) => !self.over_hud(at) && crate::placement_valid(self.game, self.coop, def, p),
            _ => false,
        }
    }
}

/// A whole match played with a made-up pad on the determinism fixture, then the same clicks and
/// hotkeys with no controller there at all: the commands and every frame's state are the same.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::tests::{Desk, Did, SIZE};
    use crate::controller::{Place, pad::{Axis, Button}};

    /// A frame of input as the game gets it: where the pointer is, clicks, keys and hotkeys.
    type Input = (Vec2, Vec<Did>);

    /// The commands main.rs gives the simulation (or the co-op host), whoever's input it was.
    #[derive(Clone, Debug, PartialEq)]
    enum Command { Place(usize, [f32; 2]), Upgrade(u64, usize), Target(u64), Sell(u64), Start, Speed }

    struct Match { game: Game, view: crate::View, selected: Option<usize>, placing: Option<usize>, commands: Vec<Command>, states: Vec<[u8; 32]> }

    impl Match {
        fn new() -> Self {
            let mut game = crate::determinism_tests::fixture_game();
            game.cash = 6000.0;
            // (The fixture's towers have nothing to choose from.)
            for a in game.tower_tiers.iter_mut().flatten().flat_map(|t| t.tiers.values_mut()).flat_map(|t| std::sync::Arc::make_mut(t).attacks.iter_mut()) { a.targets = vec!["First".into(), "Last".into()]; }
            // (The 2D view: the 3D camera needs a window. The map's middle is the map area's.)
            let (map, s) = (crate::render3d::layout(SIZE.x, SIZE.y).map.center(), 4.0);
            Self { game, view: crate::View { s, ox: map.x, oy: map.y, zmax: 0.0, xmin: 0.0 }, selected: None, placing: None, commands: vec![], states: vec![] }
        }
        fn field(&self) -> Field<'_> {
            Field { game: &self.game, hud: None, coop: None, cam: None, flat: &self.view, size: SIZE, selected: self.selected, placing: self.placing, aiming: false, popup: false }
        }

        /// What main.rs does with a frame of input, then one step of the simulation.
        fn frame(&mut self, (pointer, input): &Input) {
            let field = self.field();
            let (at, over_hud) = (field.to_map(*pointer), field.over_hud(*pointer));
            let g = &mut self.game;
            for did in input {
                match did {
                    Did::Take(id) => { self.placing = g.tower_defs.iter().position(|(n, _)| n == id); self.selected = None; }
                    Did::KeyDown(KeyCode::Escape) => if self.placing.take().is_none() { self.selected = None },
                    Did::Up if !over_hud => match (self.placing, at) {
                        (Some(def), Some(at)) => if g.place(def, at) {
                            self.commands.push(Command::Place(def, at));
                            (self.placing, self.selected) = (None, Some(g.towers.len() - 1));
                        },
                        (None, Some(at)) => self.selected = g.tower_at(at).filter(|t| Some(*t) != self.selected),
                        _ => {}
                    },
                    Did::Ask(what) => match (what.as_str(), self.selected) {
                        ("play", _) => if g.round_active { self.commands.push(Command::Speed) } else { g.start_round(); self.commands.push(Command::Start) },
                        ("targeting", Some(t)) => { let mode = g.cycle_target(t, input.contains(&Did::Ask("reverse_targeting".into()))); g.towers[t].target = mode; self.commands.push(Command::Target(g.towers[t].id)); }
                        ("sell", Some(t)) => { self.commands.push(Command::Sell(g.towers[t].id)); g.sell_ui(t); self.selected = None; }
                        (up, Some(t)) if up.starts_with("upgrade") => {
                            let path = up["upgrade".len()..].parse::<usize>().unwrap() - 1;
                            if g.upgrade(t, path) { self.commands.push(Command::Upgrade(g.towers[t].id, path)); }
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            g.step();
            (g.pops.clear(), g.sfx.clear(), g.tracers.clear(), g.bursts.clear(), g.cash_pops.clear());
            self.states.push(g.coop_digest());
        }
    }

    /// A player: a pad in hand, a match on screen, and a record of what the game was sent.
    struct Player { desk: Desk, game: Match, sent: Vec<Input> }

    impl Player {
        fn frames(&mut self, n: usize) {
            for _ in 0..n {
                let did = self.desk.play(&self.game.field());
                let input = (self.desk.pointer, did);
                self.game.frame(&input);
                self.sent.push(input);
            }
        }
        fn tap(&mut self, b: Button) { self.desk.hold(b); self.frames(2); self.desk.free(b); self.frames(4); }
        /// The bumpers, until this tower is in hand.
        fn pick(&mut self, def: usize) {
            for _ in 0..12 { if self.game.placing != Some(def) { self.tap(Button::R1); } }
            assert_eq!(self.game.placing, Some(def));
        }
        /// Steers with the left stick, as a hand does: slower when near.
        fn steer(&mut self, to: Vec2) {
            for _ in 0..600 {
                let d = to - self.desk.pointer;
                if d.length() < 4.0 { break; }
                let push = d.normalize() * (d.length() / 200.0).clamp(0.3, 1.0);
                self.desk.axis(Axis::LeftX, push.x).axis(Axis::LeftY, -push.y);
                self.frames(1);
            }
            self.desk.axis(Axis::LeftX, 0.0).axis(Axis::LeftY, 0.0);
            self.frames(20);
        }
    }

    #[test]
    fn a_controller_match_is_a_mouse_and_keyboard_match() {
        let mut p = Player { desk: Desk::new(Place::Match), game: Match::new(), sent: vec![] };
        p.frames(3);
        // Four towers beside the track, from the shop.
        let len = p.game.game.track.length();
        for i in 0..4 {
            let c = p.game.game.track.pos(len * (0.2 + 0.2 * i as f32));
            p.pick(i);
            let g = &p.game.game;
            let spot = (0..200).map(|k| Vec2::from_angle(k as f32 * 0.7) * (8.0 + k as f32 * 0.2)).map(|v| [c[0] + v.x, c[1] + v.y]).find(|s| g.can_place(i, *s)).expect("room");
            let to = p.game.field().to_screen(spot);
            p.steer(to);
            p.tap(Button::South);
            assert_eq!(p.game.game.towers.len(), i + 1, "tower {i}");
        }
        p.tap(Button::West);
        for b in [Button::Up, Button::Down, Button::Left] { p.tap(b); p.tap(Button::South); }
        p.frames(200);
        // Off to another tower, and sell it.
        p.tap(Button::East);
        let before = p.game.selected;
        for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] { if p.game.selected.is_none() { p.desk.right(x, y); p.frames(4); p.desk.right(0.0, 0.0); p.frames(6); } }
        assert!(before.is_none() && p.game.selected.is_some());
        p.tap(Button::Right);
        p.tap(Button::South);
        p.tap(Button::West);
        p.desk.hold(Button::North); p.frames(60); p.desk.free(Button::North);
        p.frames(600);
        let commands = &p.game.commands;
        let has = |f: fn(&Command) -> bool| commands.iter().any(f);
        assert!(has(|c| matches!(c, Command::Upgrade(..))) && has(|c| matches!(c, Command::Target(_))) && has(|c| matches!(c, Command::Sell(_))) && has(|c| *c == Command::Start), "{commands:?}");
        assert_eq!(p.game.game.towers.len(), 3);

        // The same clicks and hotkeys from a mouse and a keyboard.
        let mut mouse = Match::new();
        for input in &p.sent { mouse.frame(input); }
        assert_eq!(mouse.commands, p.game.commands);
        for (i, (a, b)) in mouse.states.iter().zip(&p.game.states).enumerate() { assert_eq!(a, b, "frame {i}"); }
        assert_eq!(mouse.states.len(), p.sent.len());
    }

    #[test]
    fn looking_at_the_match_changes_nothing() {
        let (mut seen, mut alone) = (Match::new(), Match::new());
        for m in [&mut seen, &mut alone] { let c = m.game.track.pos(20.0); m.placing = Some(0); m.selected = None; for r in 8..40 { if m.game.place(0, [c[0] + r as f32, c[1]]) { break; } } m.game.start_round(); }
        for i in 0..300 {
            let f = seen.field();
            let at = vec2((i * 37 % 1600) as f32, (i * 53 % 1080) as f32);
            (f.state(at), f.towers(), f.shop(), f.panel_slots(), f.abilities(), f.fits(at));
            for m in [&mut seen, &mut alone] { m.frame(&(at, vec![])); }
        }
        assert_eq!(seen.states, alone.states);
    }

    /// With a tower in hand every tower on the map counts, a teammate's too, and beside each is the nearest spot where
    /// this one can stand.
    #[test]
    fn a_tower_in_hand_finds_the_nearest_room_beside_any_tower() {
        let mut m = Match::new();
        for at in [[-40.0, 0.0], [-20.0, 0.0], [60.0, 60.0]] { m.game.place(0, at); }
        let ids: Vec<u64> = m.game.towers.iter().map(|t| t.id).collect();
        assert!(ids.len() >= 2);
        m.game.coop_init_cash(vec![0, 1]).unwrap();
        m.game.coop_view = Some(1);
        assert_eq!(m.field().towers().len(), 0, "all of them are player 0's");
        m.placing = Some(1);
        let field = m.field();
        assert_eq!(field.towers().iter().map(|t| t.id).collect::<Vec<_>>(), ids);
        for t in &m.game.towers {
            let at = field.to_map(crate::controller::beside_spot(&field, t.id, vec2(0.0, 0.0), |_| true).unwrap()).unwrap();
            assert!(m.game.can_place(1, at));
            let r = (at[0] - t.pos[0]).hypot(at[1] - t.pos[1]);
            let near = (0..400).map(|i| i as f32 * 0.1).find(|r| (0..360).any(|k| { let v = Vec2::from_angle((k as f32).to_radians()) * *r; m.game.can_place(1, [t.pos[0] + v.x, t.pos[1] + v.y]) })).unwrap();
            assert!(r <= near + 1.0, "{r}, and {near} is free");
        }
    }

    #[test]
    fn every_tower_has_a_spot_that_selects_it() {
        let mut m = Match::new();
        let c = m.game.track.pos(30.0);
        for x in 0..40 { for z in 0..40 { m.game.place((x + z) % 2, [c[0] - 100.0 + x as f32 * 5.0, c[1] - 100.0 + z as f32 * 5.0]); } }
        let f = m.field();
        let towers = f.towers();
        assert!(towers.len() >= 5, "{}", towers.len());
        for t in &towers {
            let i = f.game.tower_at(f.to_map(t.at).unwrap()).expect("a tower under it");
            assert_eq!(f.game.towers[i].id, t.id);
        }
    }
}
