//! What's on the screen: the towers to start with, the three cards, and the bars at the top.
//! Trees as in `mods/README.md`, "Custom UI", in a 3840 x 2160 canvas. The names, descriptions and
//! pictures are the game's own, by its `{name:...}`, `{about:...}` and `{icon:...}`.
use crate::{cards::Card, kinds::KINDS, Member, BOSS_HP, CARDS, TEAM};
use rtd6_mod::{cmd, text, Text, Value};

type Line = Text<96>;
type Rgba = [f64; 4];
const WHITE: Rgba = [1.0; 4];
const INK: Rgba = [0.055, 0.075, 0.16, 0.97];
const PANEL: Rgba = [0.10, 0.145, 0.27, 0.98];
const SOFT: Rgba = [0.80, 0.86, 0.95, 1.0];
const GOLD: Rgba = [1.0, 0.80, 0.24, 1.0];
/// A new teammate, the three paths, and the rest.
const JOIN: Rgba = [0.18, 0.56, 0.95, 1.0];
const PATHS: [Rgba; 3] = [[0.93, 0.36, 0.30, 1.0], [0.97, 0.66, 0.18, 1.0], [0.35, 0.74, 0.34, 1.0]];
const PARAGON: Rgba = [0.55, 0.36, 0.95, 1.0];
const REST: Rgba = [0.92, 0.36, 0.56, 1.0];
const ROUND: &str = "SmallSquareWhiteRound";

/// A node at `at` from `anchor` (0 to 1, up and right), `size` big. Its components and children follow.
fn node(c: Value, name: &str, anchor: [f64; 2], at: [f64; 2], size: [f64; 2]) -> Value {
    c.map("").str("name", name).bool("active", true)
        .map("rect").nums("anchor_min", &anchor).nums("anchor_max", &anchor).nums("pos", &at).nums("size", &size)
        .nums("pivot", &[0.5, 0.5]).nums("scale", &[1.0, 1.0]).num("rot_z", 0.0).end()
}
const MID: [f64; 2] = [0.5, 0.5];
fn image(c: Value, sprite: &str, color: Rgba) -> Value {
    let c = c.map("").str("type", "Image").bool("enabled", true).str("sprite", sprite).nums("color", &color);
    if sprite == ROUND { c.int("m_Type", 1) } else { c.bool("m_PreserveAspect", true) }.end()
}
/// A panel with something in it: closed by two `end`s.
fn panel(c: Value, name: &str, at: [f64; 2], size: [f64; 2], color: Rgba) -> Value {
    image(node(c, name, MID, at, size).list("comps"), ROUND, color).end().list("children")
}
fn leaf(c: Value, name: &str, at: [f64; 2], size: [f64; 2], sprite: &str, color: Rgba) -> Value {
    image(node(c, name, MID, at, size).list("comps"), sprite, color).end().list("children").end().end()
}
/// `size`: the letters', smaller if they don't fit the box.
fn label(c: Value, name: &str, at: [f64; 2], room: [f64; 2], words: &str, size: f64, color: Rgba) -> Value {
    node(c, name, MID, at, room).list("comps").map("").str("type", "TextMeshProUGUI").bool("enabled", true).str("m_text", words)
        .num("m_fontSize", size).bool("m_enableAutoSizing", true).num("m_fontSizeMin", 24.0).num("m_fontSizeMax", size)
        .bool("m_enableWordWrapping", true).nums("color", &color).end().end().list("children").end().end()
}
fn open(w: Value, id: &str, modal: bool, anchor: [f64; 2]) -> Value {
    w.str("id", id).bool("modal", modal).map("tree").str("name", "Root").bool("active", true)
        .map("rect").nums("anchor_min", &anchor).nums("anchor_max", &anchor).nums("pos", &[0.0, 0.0]).nums("size", &[0.0, 0.0])
        .nums("pivot", &[0.5, 0.5]).nums("scale", &[1.0, 1.0]).num("rot_z", 0.0).end().list("children")
}
fn digits(t: [u8; 3]) -> Text<8> { text(format_args!("{}-{}-{}", t[0], t[1], t[2])) }

const COLUMNS: usize = 9;
/// Every tower there is, to start with one.
pub fn choose() {
    cmd::ui(|w| {
        let c = open(w, "choose", true, MID);
        let c = leaf(c, "Dim", [0.0, 0.0], [6000.0, 4000.0], ROUND, [0.02, 0.03, 0.08, 0.62]);
        let c = panel(c, "Edge", [0.0, 0.0], [3130.0, 1730.0], GOLD).end().end();
        let mut c = panel(c, "Board", [0.0, 0.0], [3100.0, 1700.0], INK);
        c = label(c, "Title", [0.0, 735.0], [2800.0, 150.0], "Pick your first monkey", 118.0, WHITE);
        c = label(c, "How", [0.0, 625.0], [2800.0, 80.0], "Bloons come from every side. Walk with W A S D, the arrow keys or the left stick; your squad shoots by itself.", 50.0, SOFT);
        for (i, k) in KINDS.iter().enumerate() {
            let (col, row) = (i % COLUMNS, i / COLUMNS);
            let across = if row == KINDS.len() / COLUMNS { KINDS.len() % COLUMNS } else { COLUMNS };
            let at = [(col as f64 - (across as f64 - 1.0) / 2.0) * 330.0, 350.0 - 440.0 * row as f64];
            c = image(node(c, text::<4>(format_args!("T{i}")).as_str(), MID, at, [306.0, 410.0]).list("comps"), ROUND, PANEL)
                .map("").str("type", "Button").bool("enabled", true).end().end().list("children");
            c = leaf(c, "Face", [0.0, 44.0], [250.0, 270.0], text::<48>(format_args!("{{icon:{}}}", k.id)).as_str(), WHITE);
            c = label(c, "Name", [0.0, -150.0], [286.0, 84.0], text::<48>(format_args!("{{name:{}}}", k.id)).as_str(), 42.0, WHITE).end().end();
        }
        let mut a = c.end().end().end().end().map("actions");
        for (i, event) in crate::PICKS.iter().enumerate() { a = a.str(text::<12>(format_args!("Board/T{i}")).as_str(), event); }
        a.end()
    }).send();
}

/// The three cards, and what another three would cost.
pub fn cards(cards: &[Card; CARDS], team: &[Member; TEAM], title: &str, reroll: f64, can: bool) {
    cmd::ui(|w| {
        let mut c = open(w, "cards", true, MID);
        c = leaf(c, "Dim", [0.0, 0.0], [6000.0, 4000.0], ROUND, [0.02, 0.03, 0.08, 0.55]);
        c = label(c, "Title", [0.0, 800.0], [3000.0, 170.0], title, 140.0, GOLD);
        c = label(c, "Sub", [0.0, 690.0], [3000.0, 70.0], "Pick one: click it, or press 1, 2 or 3", 54.0, SOFT);
        for (i, card) in cards.iter().enumerate() { c = one(c, i, card, team); }
        c = image(node(c, "Reroll", MID, [0.0, -760.0], [760.0, 150.0]).list("comps"), ROUND, if can { [0.16, 0.50, 0.24, 1.0] } else { [0.25, 0.28, 0.34, 0.9] })
            .map("").str("type", "Button").bool("enabled", can).end().end().list("children");
        c = label(c, "Cost", [0.0, 0.0], [720.0, 100.0], text::<48>(format_args!("Other cards (R): ${}", reroll as i64)).as_str(), 58.0, if can { WHITE } else { [0.7, 0.7, 0.7, 1.0] }).end().end();
        c.end().end().map("actions").str("C0", "card_0").str("C1", "card_1").str("C2", "card_2").str("Reroll", "reroll").end()
    }).send();
}
fn one(c: Value, i: usize, card: &Card, team: &[Member; TEAM]) -> Value {
    let x = (i as f64 - 1.0) * 1010.0;
    let (color, kicker, name, about): (Rgba, Line, Line, Line) = match *card {
        Card::Join(k) => (JOIN, text(format_args!("NEW TEAMMATE")), text(format_args!("{{name:{}}}", KINDS[k as usize].id)), text(format_args!("{{about:{}}}", KINDS[k as usize].id))),
        Card::Up { who, path, tier } => {
            let id = KINDS[team[who as usize].kind as usize].id;
            (PATHS[path as usize], text(format_args!("TIER {tier}: {{name:{id}}}")), text(format_args!("{{name:{id}:{path}:{tier}}}")), text(format_args!("{{about:{id}:{path}:{tier}}}")))
        }
        Card::Paragon { who, .. } => {
            let id = KINDS[team[who as usize].kind as usize].id;
            (PARAGON, text(format_args!("PARAGON: {{name:{id}}}")), text(format_args!("{{name:{id}:paragon}}")), text(format_args!("All its tier 5s become one.")))
        }
        Card::Lives(n) => (REST, text(format_args!("TAKE A BREAK")), text(format_args!("+{n} lives")), text(format_args!("Sit down for a banana."))),
        Card::Cash(n) => (GOLD, text(format_args!("BANANA MONEY")), text(format_args!("+${n}")), text(format_args!("Buys you other cards when you don't like these."))),
        Card::None => return c,
    };
    let frame = text::<4>(format_args!("C{i}"));
    let mut c = image(node(c, frame.as_str(), MID, [x, -40.0], [940.0, 1230.0]).list("comps"), ROUND, color)
        .map("").str("type", "Button").bool("enabled", true).end().end().list("children");
    c = panel(c, "Inside", [0.0, -48.0], [900.0, 1094.0], INK).end().end();
    c = label(c, "Kicker", [0.0, 554.0], [860.0, 74.0], kicker.as_str(), 52.0, WHITE);
    c = leaf(c, "Well", [0.0, 236.0], [600.0, 480.0], ROUND, PANEL);
    match *card {
        Card::Join(k) => c = leaf(c, "Face", [0.0, 236.0], [470.0, 460.0], text::<48>(format_args!("{{icon:{}:0-0-0}}", KINDS[k as usize].id)).as_str(), WHITE),
        Card::Up { who, path, tier } => {
            let m = &team[who as usize];
            let id = KINDS[m.kind as usize].id;
            let mut next = m.tiers;
            next[path as usize] = tier;
            c = leaf(c, "Icon", [-150.0, 236.0], [330.0, 330.0], text::<48>(format_args!("{{icon:{id}:{path}:{tier}}}")).as_str(), WHITE);
            c = leaf(c, "Face", [160.0, 256.0], [260.0, 300.0], text::<48>(format_args!("{{icon:{id}:{}}}", digits(next).as_str())).as_str(), WHITE);
            c = label(c, "Tiers", [160.0, 58.0], [260.0, 60.0], digits(next).as_str(), 50.0, SOFT);
        }
        Card::Paragon { who, .. } => c = leaf(c, "Face", [0.0, 236.0], [470.0, 460.0], text::<48>(format_args!("{{icon:{}:paragon}}", KINDS[team[who as usize].kind as usize].id)).as_str(), WHITE),
        Card::Lives(_) => c = leaf(c, "Heart", [0.0, 236.0], [330.0, 330.0], "LivesIcon", WHITE),
        _ => c = label(c, "Heart", [0.0, 236.0], [480.0, 330.0], "$", 300.0, GOLD),
    }
    c = label(c, "Name", [0.0, -90.0], [840.0, 130.0], name.as_str(), 82.0, WHITE);
    c = label(c, "About", [0.0, -315.0], [810.0, 290.0], about.as_str(), 48.0, SOFT);
    c = panel(c, "Key", [0.0, -522.0], [96.0, 96.0], color);
    label(c, "Digit", [0.0, 0.0], [90.0, 90.0], text::<4>(format_args!("{}", i + 1)).as_str(), 64.0, WHITE).end().end().end().end()
}
pub fn close(id: &str) { cmd::remove_ui(id).send(); }

/// The bar at the top: the level and how far it is to the next, the time, the wave, what's coming.
pub fn top(level: u32, fill: f64, seconds: u32, wave: usize, waves: usize, note: &str) {
    const W: f64 = 1500.0;
    let fill = fill.clamp(0.0, 1.0);
    cmd::ui(|w| {
        // (Left of the middle: the shop covers the right.)
        let mut c = open(w.bool("hide_round", true), "top", false, [0.44, 1.0]);
        c = panel(c, "Bar", [0.0, -70.0], [W + 24.0, 78.0], INK);
        c = leaf(c, "Fill", [(fill - 1.0) * W / 2.0, 0.0], [(W * fill).max(40.0), 54.0], ROUND, JOIN);
        c = label(c, "Level", [0.0, 0.0], [600.0, 66.0], text::<24>(format_args!("Level {level}")).as_str(), 48.0, WHITE).end().end();
        c = panel(c, "Clock", [0.0, -156.0], [620.0, 76.0], INK);
        c = label(c, "Time", [0.0, 0.0], [590.0, 62.0], text::<48>(format_args!("{}:{:02}    Wave {} / {waves}", seconds / 60, seconds % 60, wave + 1)).as_str(), 46.0, WHITE).end().end();
        if !note.is_empty() {
            c = panel(c, "Note", [0.0, -268.0], [1180.0, 118.0], [0.62, 0.14, 0.20, 0.95]);
            c = label(c, "Words", [0.0, 0.0], [1120.0, 96.0], note, 70.0, WHITE).end().end();
        }
        c.end().end()
    }).send();
}
/// Who's on the squad, down the left side.
pub fn squad(team: &[Member; TEAM], n: usize) {
    cmd::ui(|w| {
        let mut c = open(w, "squad", false, [0.0, 0.5]);
        for i in 0..TEAM {
            let y = 420.0 - 186.0 * i as f64;
            let name = text::<4>(format_args!("M{i}"));
            c = panel(c, name.as_str(), [112.0, y], [176.0, 172.0], if i == 0 && n > 0 { [0.75, 0.56, 0.10, 0.92] } else { [0.055, 0.075, 0.16, if i < n { 0.88 } else { 0.38 }] });
            if i < n {
                let m = &team[i];
                let id = KINDS[m.kind as usize].id;
                let face: Text<48> = if m.paragon { text(format_args!("{{icon:{id}:paragon}}")) } else { text(format_args!("{{icon:{id}:{}}}", digits(m.tiers).as_str())) };
                c = leaf(c, "Face", [0.0, 14.0], [128.0, 124.0], face.as_str(), WHITE);
                let tiers = digits(m.tiers);
                c = label(c, "Tiers", [0.0, -64.0], [160.0, 38.0], if m.paragon { "PARAGON" } else { tiers.as_str() }, 32.0, WHITE);
            }
            c = c.end().end();
        }
        c.end().end()
    }).send();
}
pub fn boss(hp: f64) {
    const W: f64 = 1900.0;
    let fill = (hp / BOSS_HP).clamp(0.0, 1.0);
    cmd::ui(|w| {
        let mut c = open(w, "boss", false, [0.44, 0.0]);
        c = panel(c, "Bar", [0.0, 150.0], [W + 28.0, 92.0], INK);
        c = leaf(c, "Fill", [(fill - 1.0) * W / 2.0, 0.0], [(W * fill).max(40.0), 64.0], ROUND, [0.86, 0.16, 0.24, 1.0]);
        c = label(c, "Name", [0.0, 0.0], [1200.0, 74.0], "THE BIG BAD", 56.0, WHITE).end().end();
        c.end().end()
    }).send();
}
