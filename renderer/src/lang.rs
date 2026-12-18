//! The game's Language setting (docs/dev/research/languages.md).
//!
//! LocalizationManager.GetText (VERIFIED-DECOMP @0x182e82840, 57.x; 58.2 the same fields): the active language's
//! table, else GetTextEnglish (the English table, else the key). Fonts per language:
//! LocalizationManager.FontAssetName (@0x183416cf0) = the language's font folder + "/" + the asset name
//! (Btd6FontTitleSDF / Btd6FontBodySDF), each TMP font asset with its own fallback chain
//! (CurrencyExtrasSDF, LatinInfinitySDF; text/languages.json, fonts/lang/*/font.json).
//! Arabic (LanguageEnumUtils.IsRTLLanguage @0x1834163a0: the only RTL language) goes through
//! ArabicSupport.ArabicFixer: letters shaped to their presentation forms, the line reversed.
//! Our own texts (Advanced options, mod versions) have their own table: `ours`, falling back to English.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Language {
    /// NinjaKiwi.Localization.Language (Unity's SystemLanguage values, NK's own from 43).
    pub id: i64,
    pub name: &'static str,
    /// The text table (text/<table>.xml); None: English's (MonkeyCipher draws English in its cipher font).
    pub table: Option<&'static str>,
    /// fonts/lang/<font>/title|body (export_languages.py).
    pub font: &'static str,
    /// Its name on the Language screen (sprite atlas "Languages").
    pub sprite: &'static str,
    pub rtl: bool,
    /// Column of `ours` (lang_ours.rs); None: English.
    ours: Option<usize>,
}

const fn l(id: i64, name: &'static str, table: Option<&'static str>, font: &'static str, sprite: &'static str, ours: Option<usize>) -> Language {
    Language { id, name, table, font, sprite, rtl: id == 1, ours }
}

/// LanguageSelectScreen.languageAsset (LanguageAsset in the LanguageSelectUI scene), in its order.
pub const LANGUAGES: [Language; 22] = [
    l(10, "English", Some("English"), "Latin", "LangEnglishTxt", None),
    l(15, "German", Some("German"), "Latin", "LangGermanTxt", Some(0)),
    l(14, "French", Some("French"), "Latin", "LangFrenchTxt", Some(1)),
    l(34, "Spanish", Some("Spanish"), "Latin", "LangSpanishTxt", Some(2)),
    l(46, "Spanish_LATAM", Some("Spanish (LATAM)"), "Latin", "LangSpanishLATAMTxt", Some(2)),
    l(21, "Italian", Some("Italian"), "Latin", "LangItalianTxt", Some(3)),
    l(43, "Portuguese_Brazil", Some("Portuguese (Brazil)"), "Latin", "LangPortugueseTxt", Some(4)),
    l(26, "Norwegian", Some("Norwegian"), "Latin", "LangNorwegianTxt", Some(5)),
    l(35, "Swedish", Some("Swedish"), "Latin", "LangSwedishTxt", Some(6)),
    l(13, "Finnish", Some("Finnish"), "Latin", "LangFinnishTxt", Some(7)),
    l(8, "Danish", Some("Danish"), "Latin", "LangDanishTxt", Some(8)),
    l(9, "Dutch", Some("Dutch"), "Latin", "LangDutchTxt", Some(9)),
    l(30, "Russian", Some("Russian"), "Russian", "LangRussianTxt", Some(10)),
    l(37, "Turkish", Some("Turkish"), "Turkish", "LangTurkishTxt", Some(11)),
    l(23, "Korean", Some("Korean"), "Korean", "LangKoreanTxt", Some(12)),
    l(22, "Japanese", Some("Japanese"), "Japanese", "LangJapaneseTxt", Some(13)),
    l(40, "ChineseSimplified", Some("ChineseSimplified"), "ChineseSimplified", "LangChineseSimpleTxt", Some(14)),
    l(41, "ChineseTraditional", Some("ChineseTraditional"), "ChineseTraditional", "LangChineseTraditionalTxt", Some(15)),
    l(27, "Polish", Some("Polish"), "Latin", "LangPolishTxt", Some(16)),
    l(36, "Thai", Some("Thai"), "Thai", "LangThaiTxt", Some(17)),
    l(1, "Arabic", Some("Arabic"), "Arabic", "LangArabicTxt", Some(18)),
    l(45, "MonkeyCipher", None, "MonkeyCipher", "LangMonkeyCypherTxt", None),
];

pub const ENGLISH: i64 = 10;

/// Index into LANGUAGES of the active language (English until `set_active`).
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

pub fn by_id(id: i64) -> Option<&'static Language> {
    LANGUAGES.iter().find(|l| l.id == id)
}

pub fn active() -> &'static Language {
    &LANGUAGES[ACTIVE.load(Ordering::Relaxed).min(LANGUAGES.len() - 1)]
}

/// Sets the active language (an unknown id: English). Once at startup, before any text loads.
pub fn set_active(id: i64) {
    ACTIVE.store(LANGUAGES.iter().position(|l| l.id == id).unwrap_or(0), Ordering::Relaxed);
}

/// Display translation (`display`): game texts that reached the screen as resolved text rather than
/// through a key (exporters that baked English, code that builds English strings, screens loaded
/// before a live language switch) are drawn in the active language when the text, or a filled-in
/// `{n}` template, is a value of a table the session has used. Keyed lookups (`load_table`) stay
/// the exact path; this one never changes what the menus' logic reads, only what is drawn.
struct Display {
    /// Shown text (English or an earlier language's) -> the active language's.
    exact: HashMap<String, String>,
    /// English templates with `{n}` (literal pieces, placeholder numbers) -> the active template.
    templates: Vec<(Vec<String>, Vec<usize>, String)>,
}

static TEXT_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
static DISPLAY: std::sync::RwLock<Option<std::sync::Arc<Display>>> = std::sync::RwLock::new(None);
/// Bumped by each rebuild: memoised lookups older than it are dropped.
static GENERATION: AtomicUsize = AtomicUsize::new(0);
/// The languages shown this session (their texts may still be on screen).
static USED: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

/// The text tables' folder (local_extracted/text), once at startup, after `set_active`.
pub fn init(text_dir: &Path) {
    let _ = TEXT_DIR.set(text_dir.to_owned());
    rebuild_display();
}

/// Switches the language while running (Settings > Language): the display index is rebuilt for
/// it; fonts are the caller's to reload (`Fonts::load` reads the active folder).
pub fn switch(id: i64) {
    set_active(id);
    rebuild_display();
}

fn rebuild_display() {
    let active_i = ACTIVE.load(Ordering::Relaxed);
    let used = {
        let mut u = USED.lock().unwrap_or_else(|e| e.into_inner());
        if !u.contains(&active_i) { u.push(active_i); }
        u.clone()
    };
    let display = TEXT_DIR.get().and_then(|dir| build_display(dir, &LANGUAGES[active_i], used.iter().map(|i| &LANGUAGES[*i])));
    *DISPLAY.write().unwrap_or_else(|e| e.into_inner()) = display.map(std::sync::Arc::new);
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

fn table_of(dir: &Path, lang: &Language) -> HashMap<String, String> {
    let mut t = parse_table(&std::fs::read_to_string(dir.join("English.xml")).unwrap_or_default());
    overlay(&mut t, dir, lang);
    t
}

fn build_display<'a>(dir: &Path, active: &Language, shown: impl Iterator<Item = &'a Language>) -> Option<Display> {
    let english = parse_table(&std::fs::read_to_string(dir.join("English.xml")).ok()?);
    let target = table_of(dir, active);
    let mut sources = vec![english.clone()];
    for l in shown {
        if l.table.is_some_and(|t| t != "English") && !std::ptr::eq(l, active) {
            sources.push(table_of(dir, l));
        }
    }
    // A key named as its text first (NK's usual "Play" = "Play"), then by name: one choice per text.
    let mut keys: Vec<&String> = target.keys().collect();
    keys.sort_by_key(|k| (english.get(*k) != Some(*k), k.len(), (*k).clone()));
    let mut exact = HashMap::new();
    let mut templates = Vec::new();
    for k in keys {
        let to = &target[k];
        for src in &sources {
            if let Some(from) = src.get(k).filter(|f| *f != to && !f.trim().is_empty()) {
                exact.entry(from.clone()).or_insert_with(|| to.clone());
                exact.entry(from.to_uppercase()).or_insert_with(|| to.to_uppercase());
            }
        }
        if let Some(t) = english.get(k).filter(|e| *e != to).and_then(|e| template(e)) {
            templates.push((t.0, t.1, to.clone()));
        }
    }
    Some(Display { exact, templates })
}

/// "Level {0} of {1}" -> (["Level ", " of ", ""], [0, 1]); None without placeholders or with
/// too little literal text to recognise it by.
fn template(s: &str) -> Option<(Vec<String>, Vec<usize>)> {
    let mut pieces = vec![String::new()];
    let mut args = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        let after = &rest[i + 1..];
        let Some(j) = after.find('}') else { break };
        let Ok(n) = after[..j].parse::<usize>() else {
            pieces.last_mut()?.push_str(&rest[..=i]);
            rest = after;
            continue;
        };
        pieces.last_mut()?.push_str(&rest[..i]);
        pieces.push(String::new());
        args.push(n);
        rest = &after[j + 1..];
    }
    pieces.last_mut()?.push_str(rest);
    let literal: usize = pieces.iter().map(|p| p.trim().chars().count()).sum();
    (!args.is_empty() && literal >= 3 && pieces.iter().skip(1).take(args.len().saturating_sub(1)).all(|p| !p.is_empty())).then_some((pieces, args))
}

fn fill(d: &Display, s: &str) -> Option<String> {
    for (pieces, args, to) in &d.templates {
        let (first, last) = (&pieces[0], &pieces[pieces.len() - 1]);
        if !s.starts_with(first.as_str()) || !s.ends_with(last.as_str()) || s.len() < first.len() + last.len() {
            continue;
        }
        let mut body = &s[first.len()..s.len() - last.len()];
        let mut values = Vec::new();
        let mut ok = true;
        for (k, mid) in pieces[1..pieces.len() - 1].iter().enumerate() {
            let _ = k;
            match body.find(mid.as_str()) {
                Some(i) => { values.push(&body[..i]); body = &body[i + mid.len()..]; }
                None => { ok = false; break; }
            }
        }
        if !ok { continue; }
        values.push(body);
        if values.iter().any(|v| v.is_empty()) { continue; }
        let mut out = to.clone();
        for (v, n) in values.iter().zip(args) {
            let shown = d.exact.get(*v).cloned().unwrap_or_else(|| v.to_string());
            out = out.replace(&format!("{{{n}}}"), &shown);
        }
        return Some(out);
    }
    None
}

thread_local! {
    static MEMO: std::cell::RefCell<(usize, HashMap<String, Option<String>>)> = std::cell::RefCell::new((usize::MAX, HashMap::new()));
}

/// `text` as the active language shows it (see `Display`); borrowed when nothing changes.
/// Text with no letters (a typed number: the sandbox panel's Set Round, spacing and count) is never
/// looked up: another language's "1" would come back as an ordinal ("1st").
pub fn display(text: &str) -> std::borrow::Cow<'_, str> {
    if text.is_empty() || !text.chars().any(char::is_alphabetic) || (ACTIVE.load(Ordering::Relaxed) == 0 && USED.lock().map_or(true, |u| u.len() <= 1)) {
        return text.into();
    }
    let generation = GENERATION.load(Ordering::Relaxed);
    let found = MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if m.0 != generation || m.1.len() > 20_000 { *m = (generation, HashMap::new()); }
        if let Some(v) = m.1.get(text) { return v.clone(); }
        let d = DISPLAY.read().ok().and_then(|d| d.clone());
        let v = d.and_then(|d| d.exact.get(text).cloned().or_else(|| fill(&d, text)));
        m.1.insert(text.to_string(), v.clone());
        v
    });
    found.map_or(text.into(), Into::into)
}

/// settings.json "language": the saved Language value.
pub fn saved(settings: &serde_json::Value) -> i64 {
    settings["language"].as_i64().filter(|id| by_id(*id).is_some()).unwrap_or(ENGLISH)
}

/// `<T id="..">text</T>` entries of a table, the first of a repeated id kept.
pub fn parse_table(s: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let unescape = |t: &str| t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
    for part in s.split("<T id=\"").skip(1) {
        let Some((id, rest)) = part.split_once("\">") else { continue };
        let Some((text, _)) = rest.split_once("</T>") else { continue };
        out.entry(unescape(id)).or_insert_with(|| unescape(text));
    }
    out
}

/// The English table at `english` with the active language's entries over it (GetText: the
/// active table, else English). RTL texts are shaped here (ArabicFixer runs on GetText's result).
pub fn load_table(english: &Path) -> HashMap<String, String> {
    let mut out = parse_table(&std::fs::read_to_string(english).unwrap_or_default());
    overlay(&mut out, english.parent().unwrap_or(Path::new(".")), active());
    out
}

fn overlay(out: &mut HashMap<String, String>, dir: &Path, lang: &Language) {
    let Some(table) = lang.table.filter(|t| *t != "English") else { return };
    let Ok(s) = std::fs::read_to_string(dir.join(format!("{table}.xml"))) else { return };
    for (k, v) in parse_table(&s) {
        out.insert(k, if lang.rtl { shape_rtl(&v) } else { v });
    }
}

/// The font folder for a font exported at `dir` ("fonts/title" / "fonts/body"): the active
/// language's fonts/lang/<folder>/<kind> (with its fallback chain) when it was exported; else
/// `dir` (Latin's, as an install from before the languages step has it).
pub fn font_dir(root: &Path, dir: &str) -> PathBuf {
    font_dir_for(root, dir, active())
}

pub fn font_dir_for(root: &Path, dir: &str, lang: &Language) -> PathBuf {
    if let Some(kind) = dir.strip_prefix("fonts/").filter(|k| *k == "title" || *k == "body") {
        let p = root.join("fonts/lang").join(lang.font).join(kind);
        if p.join("font.json").is_file() {
            return p;
        }
    }
    root.join(dir)
}

/// One of our own texts (English) in the active language; English when it has no translation.
pub fn ours(english: &str) -> String {
    ours_in(english, active())
}

pub fn ours_in(english: &str, lang: &Language) -> String {
    let t = ours_raw(english, lang);
    if lang.rtl { shape_rtl(t) } else { t.to_string() }
}

/// The table's text for `english` (unshaped), else `english`.
fn ours_raw<'a>(english: &'a str, lang: &Language) -> &'a str {
    lang.ours.and_then(|c| crate::lang_ours::OURS.iter().find(|(e, _)| *e == english).map(|(_, t)| t[c]))
        .filter(|t| !t.is_empty()).unwrap_or(english)
}

/// One of our own texts with places to fill: `template` is the English with {0}, {1}... where
/// `args` go (a name, a number), translated as a whole, then filled.
pub fn ours_fmt(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    ours_fmt_in(template, args, active())
}

pub fn ours_fmt_in(template: &str, args: &[&dyn std::fmt::Display], lang: &Language) -> String {
    let mut t = ours_raw(template, lang).to_string();
    for (i, a) in args.iter().enumerate() {
        t = t.replace(&format!("{{{i}}}"), &a.to_string());
    }
    if lang.rtl { shape_rtl(&t) } else { t }
}

// ---- ArabicSupport.ArabicFixer (HYPOTHESIS: the open-source ArabicFixer's behaviour, not
// decompiled; the 58.2 build ships ArabicSupport.ArabicFixer / ArabicTable / ReplacementImplRTL).

/// Arabic letter -> (isolated, final, initial, medial); initial 0 for right-joining letters.
fn forms(c: char) -> Option<[u32; 4]> {
    let d = |b: u32| Some([b, b + 1, b + 2, b + 3]);
    let r = |b: u32| Some([b, b + 1, 0, 0]);
    match c as u32 {
        0x0621 => Some([0xFE80, 0, 0, 0]),
        0x0622 => r(0xFE81), 0x0623 => r(0xFE83), 0x0624 => r(0xFE85), 0x0625 => r(0xFE87),
        0x0626 => d(0xFE89), 0x0627 => r(0xFE8D), 0x0628 => d(0xFE8F), 0x0629 => r(0xFE93),
        0x062A => d(0xFE95), 0x062B => d(0xFE99), 0x062C => d(0xFE9D), 0x062D => d(0xFEA1),
        0x062E => d(0xFEA5), 0x062F => r(0xFEA9), 0x0630 => r(0xFEAB), 0x0631 => r(0xFEAD),
        0x0632 => r(0xFEAF), 0x0633 => d(0xFEB1), 0x0634 => d(0xFEB5), 0x0635 => d(0xFEB9),
        0x0636 => d(0xFEBD), 0x0637 => d(0xFEC1), 0x0638 => d(0xFEC5), 0x0639 => d(0xFEC9),
        0x063A => d(0xFECD), 0x0641 => d(0xFED1), 0x0642 => d(0xFED5), 0x0643 => d(0xFED9),
        0x0644 => d(0xFEDD), 0x0645 => d(0xFEE1), 0x0646 => d(0xFEE5), 0x0647 => d(0xFEE9),
        0x0648 => r(0xFEED), 0x0649 => r(0xFEEF), 0x064A => d(0xFEF1),
        0x067E => d(0xFB56), 0x0686 => d(0xFB7A), 0x06A9 => d(0xFB8E), 0x06AF => d(0xFB92), 0x06CC => d(0xFBFC),
        _ => None,
    }
}

/// Every (presentation form, letter) pair: a font without a form draws the letter.
pub fn presentation_bases() -> impl Iterator<Item = (char, char)> {
    (0x0621u32..=0x06CC).filter_map(char::from_u32).filter_map(|c| forms(c).map(|f| (c, f)))
        .flat_map(|(c, f)| f.into_iter().filter(|x| *x != 0).filter_map(char::from_u32).map(move |x| (x, c)))
        .chain([(0xFEF5, 0x0622), (0xFEF6, 0x0622), (0xFEF7, 0x0623), (0xFEF8, 0x0623), (0xFEF9, 0x0625), (0xFEFA, 0x0625), (0xFEFB, 0x0627), (0xFEFC, 0x0627)]
            .into_iter().filter_map(|(a, b)| Some((char::from_u32(a)?, char::from_u32(b)?))))
}

fn joins_next(c: char) -> bool {
    c == '\u{0640}' || forms(c).is_some_and(|f| f[2] != 0)
}

fn is_rtl_char(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
}

/// Shapes Arabic letters (tashkeel and direction marks dropped, as ArabicFixer without
/// tashkeel) and reverses each line for left-to-right drawing; runs of Latin letters, digits,
/// `{n}` placeholders and `<tags>` keep their order.
pub fn shape_rtl(s: &str) -> String {
    if !s.chars().any(is_rtl_char) {
        return s.to_string();
    }
    s.split('\n').map(shape_line).collect::<Vec<_>>().join("\n")
}

fn shape_line(line: &str) -> String {
    let chars: Vec<char> = line.chars().filter(|c| !matches!(*c as u32, 0x064B..=0x0652 | 0x0670 | 0x200B..=0x200F | 0xFEFF)).collect();
    // Shaping.
    let mut shaped = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let prev = i.checked_sub(1).map(|p| chars[p]).filter(|p| joins_next(*p)).is_some();
        let next = chars.get(i + 1).copied();
        if c == '\u{0644}' {
            if let Some(lig) = next.and_then(|n| match n as u32 { 0x0622 => Some(0xFEF5), 0x0623 => Some(0xFEF7), 0x0625 => Some(0xFEF9), 0x0627 => Some(0xFEFB), _ => None }) {
                shaped.extend(char::from_u32(lig + prev as u32));
                i += 2;
                continue;
            }
        }
        match forms(c) {
            Some(f) => {
                let next_joins = next.is_some_and(|n| forms(n).is_some_and(|nf| nf[1] != 0) || n == '\u{0640}');
                let k = match (prev, f[2] != 0 && next_joins) {
                    (true, true) => 3,
                    (true, false) if f[1] != 0 => 1,
                    (false, true) => 2,
                    _ => 0,
                };
                shaped.extend(char::from_u32(f[k]));
            }
            None => shaped.push(c),
        }
        i += 1;
    }
    // Reordering: tokens, each LTR (Latin / digits / placeholder / tag) or not.
    let cs: Vec<char> = shaped.chars().collect();
    let mut tokens: Vec<(String, bool)> = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '{' || c == '<' {
            let close = if c == '{' { '}' } else { '>' };
            if let Some(j) = cs[i..].iter().position(|x| *x == close) {
                tokens.push((cs[i..=i + j].iter().collect(), true));
                i += j + 1;
                continue;
            }
        }
        tokens.push((c.to_string(), c.is_ascii_alphanumeric() || (c.is_alphabetic() && !is_rtl_char(c))));
        i += 1;
    }
    // Neutrals between two LTR tokens join the LTR run.
    let ltr: Vec<bool> = (0..tokens.len()).map(|k| {
        tokens[k].1 || {
            let before = tokens[..k].iter().rev().find(|t| t.1 || t.0.chars().any(is_rtl_char));
            let after = tokens[k + 1..].iter().find(|t| t.1 || t.0.chars().any(is_rtl_char));
            before.is_some_and(|t| t.1) && after.is_some_and(|t| t.1) && !tokens[k].0.chars().any(is_rtl_char)
        }
    }).collect();
    let mut runs: Vec<(String, bool)> = Vec::new();
    for (k, (t, _)) in tokens.iter().enumerate() {
        match runs.last_mut() {
            Some((s, l)) if *l == ltr[k] => s.push_str(t),
            _ => runs.push((t.clone(), ltr[k])),
        }
    }
    let mirror = |c: char| match c { '(' => ')', ')' => '(', '[' => ']', ']' => '[', '«' => '»', '»' => '«', _ => c };
    runs.into_iter().rev().map(|(s, l)| if l { s } else { s.chars().rev().map(mirror).collect() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_numbers_are_never_translated() {
        assert_eq!(display("1"), "1");
        assert_eq!(display("2.5"), "2.5");
    }

    #[test]
    fn language_list_matches_the_game() {
        assert_eq!(LANGUAGES.len(), 22);
        assert_eq!(LANGUAGES[0].name, "English");
        let ids: Vec<i64> = LANGUAGES.iter().map(|l| l.id).collect();
        assert_eq!(ids, [10, 15, 14, 34, 46, 21, 43, 26, 35, 13, 8, 9, 30, 37, 23, 22, 40, 41, 27, 36, 1, 45]);
        assert!(LANGUAGES.iter().filter(|l| l.rtl).map(|l| l.name).eq(["Arabic"]));
        assert_eq!(by_id(43).unwrap().table, Some("Portuguese (Brazil)"));
        assert_eq!(saved(&serde_json::json!({"language": 999})), ENGLISH);
        assert_eq!(saved(&serde_json::json!({"language": 22})), 22);
    }

    #[test]
    fn lookup_falls_back_to_english() {
        let dir = std::env::temp_dir().join(format!("rrbtd6_lang_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("English.xml"), "<T id=\"Play\">Play</T><T id=\"Only\">English only</T>").unwrap();
        std::fs::write(dir.join("German.xml"), "<T id=\"Play\">Spielen</T>").unwrap();
        let mut t = parse_table(&std::fs::read_to_string(dir.join("English.xml")).unwrap());
        overlay(&mut t, &dir, by_id(15).unwrap());
        assert_eq!(t["Play"], "Spielen");
        assert_eq!(t["Only"], "English only");
        // MonkeyCipher has no table: English.
        let mut c = parse_table(&std::fs::read_to_string(dir.join("English.xml")).unwrap());
        overlay(&mut c, &dir, by_id(45).unwrap());
        assert_eq!(c["Play"], "Play");
        let _ = std::fs::remove_dir_all(&dir);
        // Our own texts: translated, else English.
        assert_eq!(ours_in("Show FPS", by_id(10).unwrap()), "Show FPS");
        assert_ne!(ours_in("Show FPS", by_id(15).unwrap()), "Show FPS");
        assert_eq!(ours_in("not a text of ours", by_id(15).unwrap()), "not a text of ours");
    }

    #[test]
    fn baked_english_and_templates_display_translated() {
        let dir = std::env::temp_dir().join(format!("rrbtd6_disp_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("English.xml"), "<T id=\"Play\">Play</T><T id=\"Primary\">Primary</T><T id=\"Req\">Requires {0} in {1}</T>").unwrap();
        std::fs::write(dir.join("German.xml"), "<T id=\"Play\">Spielen</T><T id=\"Primary\">Primär</T><T id=\"Req\">Benötigt {0} in {1}</T>").unwrap();
        let d = build_display(&dir, by_id(15).unwrap(), [by_id(10).unwrap()].into_iter()).unwrap();
        assert_eq!(d.exact["Play"], "Spielen");
        assert_eq!(d.exact["PLAY"], "SPIELEN");
        assert_eq!(fill(&d, "Requires 5 in Primary").as_deref(), Some("Benötigt 5 in Primär"));
        assert_eq!(fill(&d, "Something else"), None);
        // After German, a switch to French still recognises the German on screen.
        std::fs::write(dir.join("French.xml"), "<T id=\"Play\">Jouer</T>").unwrap();
        let d = build_display(&dir, by_id(14).unwrap(), [by_id(10).unwrap(), by_id(15).unwrap()].into_iter()).unwrap();
        assert_eq!(d.exact["Spielen"], "Jouer");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn arabic_is_shaped_and_reversed() {
        // "لعب" (play): lam initial, ain medial, beh final, drawn right to left.
        assert_eq!(shape_rtl("\u{0644}\u{0639}\u{0628}"), "\u{FE90}\u{FECC}\u{FEDF}");
        // Lam-alef ligature; a placeholder keeps its order.
        assert_eq!(shape_rtl("\u{0644}\u{0627} {0}"), "{0} \u{FEFB}");
        assert_eq!(shape_rtl("Latin only"), "Latin only");
    }

    #[test]
    fn every_language_has_its_fonts_and_tables() {
        // Against the exported data, when this checkout has it.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        if !root.join("text/languages.json").is_file() {
            return;
        }
        let list: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("text/languages.json")).unwrap()).unwrap();
        let ids: Vec<i64> = list["languages"].as_array().unwrap().iter().map(|l| l["id"].as_i64().unwrap()).collect();
        assert_eq!(ids, LANGUAGES.iter().map(|l| l.id).collect::<Vec<_>>());
        for l in &LANGUAGES {
            if let Some(t) = l.table {
                assert!(root.join(format!("text/{t}.xml")).is_file(), "{t}.xml");
            }
            for kind in ["title", "body"] {
                assert!(root.join(format!("fonts/lang/{}/{kind}/font.json", l.font)).is_file(), "{} {kind}", l.font);
            }
        }
    }

    /// Every text literal given to `lang::ours` in the renderer sources has a row in lang_ours.rs, and
    /// every row has all 19 columns filled, so a new text can't silently stay English.
    #[test]
    fn every_ours_literal_is_in_the_table() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = Vec::new();
        for entry in std::fs::read_dir(&src).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            for part in code.split("lang::ours(\"").skip(1) {
                let Some(end) = part.find("\")") else { continue };
                let english = part[..end].replace("\\n", "\n").replace("\\\"", "\"");
                if !crate::lang_ours::OURS.iter().any(|(e, _)| *e == english) {
                    missing.push(format!("{}: {english:?}", path.file_name().unwrap().to_string_lossy()));
                }
            }
        }
        assert!(missing.is_empty(), "not in lang_ours.rs: {missing:#?}");
        for (english, t) in crate::lang_ours::OURS {
            assert!(t.iter().all(|t| !t.is_empty()), "{english:?} has an empty translation");
        }
    }

    #[test]
    fn profile_texts_are_translated() {
        let german = by_id(15).unwrap();
        assert_eq!(ours_in("Name saved.", german), "Name gespeichert.");
        assert_eq!(ours_in("No such text", german), "No such text");
        assert!(ours_in("Reset Profile", by_id(1).unwrap()).chars().all(|c| !c.is_ascii_alphabetic()));
    }
}
