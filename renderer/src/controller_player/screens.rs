//! Made-up menus in the shape of the game's: the same kinds of rows, grids, lists, popups and tabs, at about
//! the same places. The real layouts are the game's own files, which aren't in the repository.
use super::{Player, Setting, Try, World};
use crate::controller::pad::Button;
use crate::controller::tests::{Desk, Did};
use crate::controller::{Place, ahead, drawn, turn};
use macroquad::math::{Rect, Vec2, vec2};
use macroquad::prelude::KeyCode;

#[derive(Clone, Debug)]
pub struct Item { pub name: String, pub whole: Rect, pub list: Option<Rect> }
impl Item { fn shown(&self) -> Rect { self.list.map_or(self.whole, |l| self.whole.intersect(l).unwrap_or(Rect::new(self.whole.x, l.y, 0.0, 0.0))) } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page { Home, Maps, Difficulty, Modes, Heroes, Settings, Advanced, Hotkeys, Mods, Lobby, Editor, Ask, Pause, Defeat, Match }

pub struct Screens {
    size: Vec2,
    pub page: Page,
    /// Where back goes, and since when this page is there.
    under: Vec<Page>,
    since: f64,
    pub tab: usize,
    pub leaf: usize,
    section: usize,
    /// How far the page's list is scrolled, and its wheel's notch.
    by: f32,
    wheel: f32,
    /// A dropdown's list that's open.
    open: Option<usize>,
    pub toggled: Vec<usize>,
    pub slid: f32,
    drag: bool,
    /// What was clicked, newest last ("" for nothing), and how many backs.
    pub clicks: Vec<String>,
    pub backs: usize,
}

const LEAVES: [usize; 5] = [4, 3, 3, 2, 1];

impl Screens {
    pub fn new(size: Vec2, page: Page) -> Self {
        Self { size, page, under: vec![Page::Home], since: 0.0, tab: 0, leaf: 0, section: 0, by: 0.0, wheel: 0.0, open: None, toggled: Vec::new(), slid: 0.5, drag: false, clicks: Vec::new(), backs: 0 }
    }
    /// A rect by its middle in 1920 x 1080, kept at the side, top or bottom it's near as the window changes.
    fn at(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let s = (self.size.x / 1920.0).min(self.size.y / 1080.0);
        let x = if x < 250.0 { x * s } else if x > 1670.0 { self.size.x - (1920.0 - x) * s } else { self.size.x / 2.0 + (x - 960.0) * s };
        let y = if y < 200.0 { y * s } else if y > 880.0 { self.size.y - (1080.0 - y) * s } else { self.size.y / 2.0 + (y - 540.0) * s };
        Rect::new(x - w * s / 2.0, y - h * s / 2.0, w * s, h * s)
    }
    fn list(&self) -> Option<Rect> {
        Some(match self.page {
            Page::Heroes => self.at(480.0, 560.0, 720.0, 620.0),
            Page::Advanced => self.at(1130.0, 540.0, 1060.0, 660.0),
            Page::Hotkeys => self.at(960.0, 540.0, 1500.0, 640.0),
            Page::Mods => self.at(960.0, 570.0, 1560.0, 600.0),
            Page::Editor => self.at(700.0, 540.0, 900.0, 660.0),
            _ => return None,
        })
    }

    pub fn items(&self) -> Vec<Item> {
        let mut all: Vec<Item> = Vec::new();
        let mut put = |name: &str, x: f32, y: f32, w: f32, h: f32| all.push(Item { name: name.into(), whole: self.at(x, y, w, h), list: None });
        match self.page {
            Page::Home => {
                put("Play", 960.0, 890.0, 300.0, 260.0);
                for (i, n) in ["Monkeys", "Powers", "Heroes", "Knowledge", "Store", "Trophies"].iter().enumerate() { put(n, [330.0, 510.0, 690.0, 1230.0, 1410.0, 1590.0][i], 960.0, 150.0, 170.0); }
                for (i, n) in ["Profile", "Mail", "Social"].iter().enumerate() { put(n, 110.0 + 160.0 * i as f32, 90.0, 130.0, 130.0); }
                for (i, n) in ["Achievements", "Mods", "Gear"].iter().enumerate() { put(n, 1500.0 + 155.0 * i as f32, 90.0, 130.0, 130.0); }
                for (i, n) in ["Quests", "Events", "Editor"].iter().enumerate() { put(n, 130.0, 380.0 + 170.0 * i as f32, 170.0, 150.0); }
                for (i, n) in ["Boss", "Race", "Odyssey"].iter().enumerate() { put(n, 1790.0, 330.0 + 170.0 * i as f32, 170.0, 150.0); }
            }
            Page::Maps => {
                for i in 0..6 {
                    let (x, y) = (500.0 + 460.0 * (i % 3) as f32, 320.0 + 320.0 * (i / 3) as f32);
                    put(&format!("map{i}"), x, y, 420.0, 280.0);
                    put(&format!("star{i}"), x + 170.0, y - 100.0, 60.0, 60.0);
                }
                put("PagePrev", 130.0, 480.0, 110.0, 170.0);
                put("PageNext", 1790.0, 480.0, 110.0, 170.0);
                for i in 0..5 { put(&format!("tab{i}"), 480.0 + 240.0 * i as f32, 960.0, 220.0, 120.0); }
                put("Search", 1760.0, 960.0, 130.0, 120.0);
            }
            Page::Difficulty => for (i, x) in [460.0, 960.0, 1460.0].into_iter().enumerate() { put(&format!("difficulty{i}"), x, 580.0, 400.0, 520.0); },
            Page::Modes => for (i, (x, y, w)) in [(960.0, 560.0, 250.0), (560.0, 400.0, 190.0), (960.0, 270.0, 190.0), (1360.0, 400.0, 190.0), (430.0, 660.0, 190.0), (1500.0, 660.0, 190.0), (650.0, 850.0, 190.0), (960.0, 860.0, 190.0), (1280.0, 850.0, 190.0)].into_iter().enumerate() { put(&format!("mode{i}"), x, y, w, w); },
            Page::Heroes => {
                put("Select", 1420.0, 960.0, 400.0, 130.0);
                for i in 0..4 { put(&format!("skin{i}"), 1100.0 + 130.0 * i as f32, 800.0, 110.0, 110.0); }
                put("Info", 1790.0, 90.0, 120.0, 120.0);
            }
            Page::Settings => {
                for i in 0..8 { put(&format!("setting{i}"), 480.0 + 320.0 * (i % 4) as f32, 380.0 + 260.0 * (i / 4) as f32, 270.0, 210.0); }
                put("Advanced", 720.0, 900.0, 420.0, 110.0);
                put("Hotkeys", 1200.0, 900.0, 420.0, 110.0);
            }
            Page::Advanced => {
                for i in 0..7 { put(&format!("section{i}"), 370.0, 260.0 + 95.0 * i as f32, 380.0, 84.0); }
                put("Ok", 960.0, 980.0, 320.0, 110.0);
            }
            Page::Hotkeys => put("Restore", 1500.0, 960.0, 360.0, 110.0),
            Page::Mods => {
                put("Field", 700.0, 160.0, 700.0, 80.0);
                put("Sort", 1200.0, 160.0, 240.0, 80.0);
                for i in 0..3 { put(&format!("filter{i}"), 1420.0 + 110.0 * i as f32, 160.0, 90.0, 80.0); }
            }
            Page::Lobby => {
                for i in 0..4 { put(&format!("slot{i}"), 420.0 + 360.0 * i as f32, 430.0, 330.0, 400.0); }
                put("Code", 560.0, 740.0, 360.0, 90.0);
                put("Copy", 830.0, 740.0, 90.0, 90.0);
                put("Share", 1250.0, 740.0, 500.0, 90.0);
                put("Ready", 960.0, 930.0, 380.0, 130.0);
                put("Map", 420.0, 930.0, 300.0, 130.0);
            }
            Page::Editor => {
                for i in 0..12 { put(&format!("extra{i}"), 1310.0 + 140.0 * (i % 4) as f32, 330.0 + 140.0 * (i / 4) as f32, 120.0, 120.0); }
                put("Start", 1500.0, 960.0, 380.0, 120.0);
                put("Save", 1060.0, 960.0, 380.0, 120.0);
            }
            Page::Ask => { put("Yes", 1150.0, 730.0, 300.0, 110.0); put("No", 770.0, 730.0, 300.0, 110.0); put("CloseButton", 1370.0, 320.0, 90.0, 90.0); }
            Page::Pause => {
                for (i, n) in ["Quit", "Restart", "Settings", "Continue"].iter().enumerate() { put(n, 600.0 + 240.0 * i as f32, 830.0, 200.0, 150.0); }
                for i in 0..3 { let v = if i == 0 { self.slid } else { 0.5 }; put(&format!("volume{i}"), 760.0 + 560.0 * v, 340.0 + 90.0 * i as f32, 70.0, 70.0); }
                for (i, n) in ["Prev", "Next", "Loop", "Shuffle"].iter().enumerate() { put(n, 820.0 + 95.0 * i as f32, 650.0, 80.0, 80.0); }
                put("CloseButton", 1420.0, 200.0, 90.0, 90.0);
            }
            Page::Defeat => for (i, n) in ["Home", "Restart", "Review", "Last"].iter().enumerate() { put(n, 600.0 + 240.0 * i as f32, 790.0, 200.0, 150.0); },
            Page::Match => {}
        }
        if !matches!(self.page, Page::Home | Page::Ask | Page::Pause | Page::Defeat | Page::Match) { all.push(Item { name: "Back".into(), whole: self.at(110.0, 90.0, 130.0, 130.0), list: None }); }
        if let Some(l) = self.list() {
            let s = (self.size.x / 1920.0).min(self.size.y / 1080.0);
            let mut row = |name: String, x: f32, y: f32, w: f32, h: f32| all.push(Item { name, whole: Rect::new(l.x + x * s, l.y + y * s - self.by, w * s, h * s), list: Some(l) });
            match self.page {
                Page::Heroes => for i in 0..17 { row(format!("hero{i}"), 20.0 + 230.0 * (i % 3) as f32, 20.0 + 250.0 * (i / 3) as f32, 210.0, 230.0); },
                // (A switch, a dropdown or a slider's handle at the right of its row, each at its own place.)
                Page::Advanced => for i in 0..14 { let x = match i % 3 { 0 => 880.0, 1 => 640.0, _ => 600.0 + 25.0 * ((i * 7) % 13) as f32 }; row(format!("row{i}"), x, 25.0 + 130.0 * i as f32, [120.0, 380.0, 60.0][i % 3], 75.0); },
                Page::Hotkeys => for i in 0..60 { row(format!("key{i}"), [300.0, 800.0, 1290.0][i % 3], 20.0 + 90.0 * (i / 3) as f32, 180.0, 70.0); },
                Page::Mods => for i in 0..40 {
                    let (x, y) = (15.0 + 385.0 * (i % 4) as f32, 15.0 + 340.0 * (i / 4) as f32);
                    row(format!("mod{i}"), x, y, 365.0, 320.0);
                    row(format!("get{i}"), x + 190.0, y + 235.0, 160.0, 70.0);
                },
                Page::Editor => for i in 0..12 { let y = 20.0 + 110.0 * i as f32; row(format!("less{i}"), 330.0, y, 80.0, 80.0); row(format!("bar{i}"), 440.0 + 23.0 * ((i * 5) % 11) as f32, y + 5.0, 60.0, 70.0); row(format!("more{i}"), 760.0, y, 80.0, 80.0); },
                _ => {}
            }
            // (An open dropdown lies over the rows next to it, which are still there: under its row, or above it when it
            // would leave the view.)
            if let Some(i) = self.open {
                let top = 25.0 + 130.0 * i as f32;
                let y = if (top + 75.0 + 280.0) * s - self.by <= l.h { top + 75.0 } else { top - 280.0 };
                for k in 0..4 { row(format!("Option{k}"), 640.0, y + 70.0 * k as f32, 380.0, 70.0); }
            }
        }
        all
    }
    fn room(&self) -> f32 {
        let Some(l) = self.list() else { return 0.0 };
        let low = self.items().iter().filter(|i| i.list.is_some() && !i.name.starts_with("Option")).map(|i| i.whole.bottom()).fold(0.0, f32::max) + self.by;
        (low + 15.0 - l.bottom()).max(0.0)
    }
    /// What a click there hits: the last drawn, and nothing under an open dropdown.
    pub fn under(&self, p: Vec2) -> Option<String> {
        let hit = self.items().into_iter().rev().find(|i| i.shown().contains(p)).map(|i| i.name);
        hit.filter(|n| self.open.is_none() || n.starts_with("Option"))
    }
    pub fn place(&self) -> Place {
        match self.page { Page::Home => Place::Home, Page::Pause => Place::Menu { pause: true }, Page::Defeat => Place::End, Page::Match => Place::Match, _ => Place::Front }
    }
    fn go(&mut self, to: Page, now: f64) {
        if self.under.last() != Some(&self.page) { self.under.push(self.page); }
        (self.page, self.since, self.by, self.open) = (to, now, 0.0, None);
    }
    fn back(&mut self, now: f64) {
        self.backs += 1;
        if self.open.take().is_some() { return; }
        if self.under.last() == Some(&self.page) { self.under.pop(); }
        let to = self.under.pop().unwrap_or(Page::Home);
        (self.page, self.since, self.by) = (to, now, 0.0);
    }

    fn click(&mut self, name: Option<String>, now: f64) {
        let name = name.unwrap_or_default();
        let number = || name.trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<usize>().unwrap_or(0);
        self.clicks.push(name.clone());
        if self.open.take().is_some() { return; }
        match (self.page, name.trim_end_matches(|c: char| c.is_ascii_digit())) {
            (Page::Home, "Play") => self.go(Page::Maps, now),
            (Page::Home, "Heroes") => self.go(Page::Heroes, now),
            (Page::Home, "Gear") => self.go(Page::Settings, now),
            (Page::Home, "Mods") => self.go(Page::Mods, now),
            (Page::Home, "Social") => self.go(Page::Lobby, now),
            (Page::Home, "Editor") => self.go(Page::Editor, now),
            (Page::Maps, "map") => self.go(Page::Difficulty, now),
            (Page::Maps, "tab") => (self.tab, self.leaf) = (number(), 0),
            (Page::Maps, "PageNext") => self.turn(1),
            (Page::Maps, "PagePrev") => self.turn(-1),
            (Page::Difficulty, "difficulty") => self.go(Page::Modes, now),
            (Page::Modes, "mode") => if number() == 8 { self.go(Page::Ask, now) } else { self.go(Page::Match, now) },
            (Page::Ask, "Yes") => self.go(Page::Match, now),
            (Page::Settings, "Advanced") => self.go(Page::Advanced, now),
            (Page::Settings, "Hotkeys") => self.go(Page::Hotkeys, now),
            (Page::Advanced, "section") => (self.section, self.by) = (number(), 0.0),
            (Page::Advanced, "row") => if number() % 3 == 1 { self.open = Some(number()); } else { self.toggled.push(number()); },
            (Page::Pause, "volume") => self.drag = true,
            (_, "Back" | "Ok" | "CloseButton" | "No") => self.back(now),
            _ => {}
        }
    }
    fn turn(&mut self, by: isize) {
        let all: Vec<(usize, usize)> = LEAVES.iter().enumerate().flat_map(|(t, n)| (0..*n).map(move |l| (t, l))).collect();
        let i = all.iter().position(|p| *p == (self.tab, self.leaf)).unwrap_or(0) as isize;
        (self.tab, self.leaf) = all[(i + by).rem_euclid(all.len() as isize) as usize];
    }
}

impl World for Screens {
    fn frame(&mut self, d: &mut Desk) {
        // (A wheel notch is 150 units here, in the frame after it was turned. An open dropdown keeps it.)
        let turned = std::mem::replace(&mut self.wheel, d.wheel);
        if self.list().is_some_and(|l| l.contains(d.pointer)) && self.open.is_none() { self.by = (self.by - (d.wheel - turned) * 150.0 * self.size.y / 1080.0).clamp(0.0, self.room()); }
        // A page opens by growing for a fifth of a second.
        let grow = 0.8 + 0.2 * ((d.time - self.since) / 0.2).clamp(0.0, 1.0) as f32;
        let mid = self.size / 2.0;
        let big = |r: Rect| Rect::new(mid.x + (r.x - mid.x) * grow, mid.y + (r.y - mid.y) * grow, r.w * grow, r.h * grow);
        let (mut a, mut b) = (Vec::new(), Vec::new());
        turn(true, self.size, &mut a, &mut b);
        for i in self.items() { let (s, w) = (big(i.shown()), big(i.whole)); drawn(s, w, i.list.map(big), &i.name); }
        turn(true, self.size, &mut d.core.targets, &mut d.core.away);
        d.show(self.place());
        d.frame();
        if self.drag { let (l, r) = (self.at(480.0 + 280.0, 0.0, 0.0, 0.0).x, self.at(1320.0, 0.0, 0.0, 0.0).x); self.slid = ((d.pointer.x - l) / (r - l)).clamp(0.0, 1.0); }
        for did in d.did() {
            match did {
                Did::Down => { let hit = self.under(d.pointer); self.click(hit, d.time); }
                Did::Up | Did::Dropped => self.drag = false,
                Did::KeyDown(KeyCode::Escape) => self.back(d.time),
                Did::KeyDown(KeyCode::Left) if self.page == Page::Maps => self.turn(-1),
                Did::KeyDown(KeyCode::Right) if self.page == Page::Maps => self.turn(1),
                _ => {}
            }
        }
    }
}

/// The player goes to this button and presses it, a stick at a time: the way it lies, as many flicks as there are
/// buttons between, then a look. False: given up.
pub fn choose(p: &mut Player, w: &mut Screens, name: &str, t: &mut Try) -> bool {
    let page = w.page;
    let (mut last, mut before, mut other, mut tries) = (None, None, false, 0);
    loop {
        let items = w.items();
        let Some(goal) = items.iter().find(|i| i.name == name).cloned() else { t.stuck += 1; return false };
        let here = p.desk.pointer;
        let on = w.under(here);
        if on.as_deref() == Some(name) { break; }
        tries += 1;
        if tries > 25 { t.stuck += 1; return false; }
        // (A push that changed nothing, or came back to where it was: the other way round.)
        if last.is_some() && last == on { other = !other; } else { other = before.is_some() && before == on; }
        before = std::mem::replace(&mut last, on.clone());
        let from = on.as_ref().and_then(|n| items.iter().find(|i| i.name == *n)).map_or(Rect::new(here.x, here.y, 0.0, 0.0), |i| i.whole);
        let (a, b) = (from.center(), goal.whole.center());
        let gap = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.0);
        let (gx, gy) = (gap(from.x, from.right(), goal.whole.x, goal.whole.right()), gap(from.y, from.bottom(), goal.whole.y, goal.whole.bottom()));
        // In line with it: straight there. Else the longer way first.
        let across = if gy <= 0.0 { true } else if gx <= 0.0 { false } else { gx > gy };
        let across = across != other;
        let way = if across { vec2((b.x - a.x).signum(), 0.0) } else { vec2(0.0, (b.y - a.y).signum()) };
        // How many buttons lie between, as an eye counts them.
        let mut at = from;
        let mut steps = 0;
        while steps < 30 {
            let Some(next) = ahead(items.iter().filter(|i| i.list.is_none_or(|_| goal.list.is_some()) || i.shown() == i.whole).map(|i| (i.whole, i.whole)), at, way) else { break };
            let past = if across { (next.center().x - b.x) * way.x } else { (next.center().y - b.y) * way.y };
            if past > if across { goal.whole.w } else { goal.whole.h } * 0.3 { break; }
            steps += 1;
            at = next;
            if past.abs() < 5.0 { break; }
        }
        let push = vec2(way.x, -way.y);
        if steps <= 4 {
            let mut at = p.now();
            for _ in 0..steps.max(1) { at = p.push(0, push, at, 0.05) + 0.03; }
        } else {
            // Far: held, and let go when it's nearly there (as seen).
            let long = 0.35 + 0.16 * (steps as f64 - 3.0);
            p.push(0, push, p.now(), long);
        }
        p.look(w);
        if w.page != page { t.wrong += 1; return false; }
    }
    let n = w.clicks.len();
    p.press(w, Button::South);
    let hit = w.clicks.get(n).cloned();
    if hit.as_deref() == Some(name) && w.clicks.len() == n + 1 { return true; }
    t.wrong += 1;
    false
}

pub struct Job { pub name: &'static str, start: Page, run: fn(&mut Player, &mut Screens, &mut Try) -> bool }

pub const JOBS: [Job; 12] = [
    Job { name: "Main menu to a match: map, difficulty, mode", start: Page::Home, run: |p, w, t| {
        let (page, map, mode) = (p.dice.below(13), p.dice.below(6), p.dice.below(9));
        if !choose(p, w, "Play", t) { return false; }
        for _ in 0..page.min(12 - page) { let b = if page < 7 { Button::R1 } else { Button::L1 }; let up = p.press_at(b, p.now()); p.wait(w, up - p.now() + 0.08); }
        p.look(w);
        let want = LEAVES.iter().enumerate().flat_map(|(t, n)| (0..*n).map(move |l| (t, l))).nth(page);
        // (Seen on the way: a page too many or too few is put right.)
        for _ in 0..4 { if want != Some((w.tab, w.leaf)) { p.press(w, if want > Some((w.tab, w.leaf)) { Button::R1 } else { Button::L1 }); } }
        let d = p.dice.below(3);
        choose(p, w, &format!("map{map}"), t) && choose(p, w, &format!("difficulty{d}"), t) && choose(p, w, &format!("mode{mode}"), t) && (mode != 8 || choose(p, w, "Yes", t)) && w.page == Page::Match
    } },
    Job { name: "Any button of the main menu", start: Page::Home, run: |p, w, t| { let all = w.items(); let n = all[p.dice.below(all.len())].name.clone(); choose(p, w, &n, t) } },
    Job { name: "Another map's star, a tab, search", start: Page::Maps, run: |p, w, t| { let n = [format!("star{}", p.dice.below(6)), format!("tab{}", p.dice.below(5)), "Search".into()][p.dice.below(3)].clone(); choose(p, w, &n, t) } },
    Job { name: "A hero far down the list, then Select", start: Page::Heroes, run: |p, w, t| { let n = format!("hero{}", 6 + p.dice.below(11)); choose(p, w, &n, t) && choose(p, w, "Select", t) } },
    Job { name: "Settings: an option in another section", start: Page::Settings, run: |p, w, t| {
        let (s, r) = (1 + p.dice.below(6), p.dice.below(14));
        choose(p, w, "Advanced", t) && choose(p, w, &format!("section{s}"), t) && choose(p, w, &format!("row{r}"), t) && (r % 3 != 1 || { let n = format!("Option{}", p.dice.below(4)); choose(p, w, &n, t) })
    } },
    Job { name: "Hotkeys: a row in the middle", start: Page::Hotkeys, run: |p, w, t| { let n = format!("key{}", p.dice.below(60)); choose(p, w, &n, t) } },
    Job { name: "Mod browser: install one of forty", start: Page::Mods, run: |p, w, t| { let n = format!("get{}", p.dice.below(40)); choose(p, w, &n, t) } },
    Job { name: "Co-op lobby: any button", start: Page::Lobby, run: |p, w, t| { let all = w.items(); let n = all[p.dice.below(all.len())].name.clone(); choose(p, w, &n, t) } },
    Job { name: "Challenge editor: a step up or down", start: Page::Editor, run: |p, w, t| { let n = format!("{}{}", ["less", "more", "extra"][p.dice.below(3)], p.dice.below(12)); choose(p, w, &n, t) } },
    Job { name: "Pause: music louder, then continue", start: Page::Pause, run: |p, w, t| {
        // Hold A on the handle, push, let go.
        w.clicks.clear();
        let page = w.page;
        if !hover(p, w, "volume0", t) { return false; }
        let at = p.now();
        p.hold(Button::South, at, at + 0.9);
        p.push(0, vec2(0.6, 0.0), at + 0.35, 0.3);
        p.look(w);
        if w.slid < 0.6 || w.page != page { t.wrong += 1; return false; }
        choose(p, w, "Continue", t)
    } },
    Job { name: "Defeat: the button that's wanted", start: Page::Defeat, run: |p, w, t| { let n = ["Home", "Restart", "Review", "Last"][p.dice.below(4)]; choose(p, w, n, t) } },
    Job { name: "Back from a screen, and into it again", start: Page::Home, run: |p, w, t| {
        let n = ["Heroes", "Mods", "Social", "Gear", "Editor"][p.dice.below(5)];
        if !choose(p, w, n, t) { return false; }
        let was = w.page;
        p.press(w, Button::East);
        w.page == Page::Home && choose(p, w, n, t) && w.page == was
    } },
];

/// The same without the press.
fn hover(p: &mut Player, w: &mut Screens, name: &str, t: &mut Try) -> bool {
    for _ in 0..12 {
        let items = w.items();
        let goal = items.iter().find(|i| i.name == name).unwrap().whole;
        if w.under(p.desk.pointer).as_deref() == Some(name) { return true; }
        let d = goal.center() - p.desk.pointer;
        let way = if d.y.abs() > goal.h { vec2(0.0, -d.y.signum()) } else { vec2(d.x.signum(), 0.0) };
        p.push(0, way, p.now(), 0.05);
        p.look(w);
    }
    t.stuck += 1;
    false
}

pub fn play(job: &Job, setting: Setting) -> (Try, usize, f64) {
    let mut w = Screens::new(setting.size, job.start);
    let mut p = Player::new(setting, w.place());
    p.wait(&mut w, 0.8);
    let (start, presses) = (p.now(), p.presses);
    let mut t = Try::default();
    t.done = (job.run)(&mut p, &mut w, &mut t);
    (t, p.presses - presses, p.now() - start)
}
