//! Mod shaders (docs/dev/research/mod-shaders.md): a mod's GLSL hook functions spliced into the
//! engine's own world programs at named markers. Presentation only: nothing here is hashed,
//! saved or read by the simulation, and no-mod runs draw the stock programs unchanged.
//!
//! As built (first slice): the `sprites` target's fragment hook. The manifest names every spec
//! target; the others (and vertex hooks) fall back to stock with a message until their markers
//! land. Data textures, uniforms, slots, the clock, the stall dialog and Safe Mode come later.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

// ---------------------------------------------------------------------------------------------
// Markers (spec 1.3)
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Vertex, Fragment }

/// A `// @rtd6-hook NAME [VAR]` line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Marker { Decl, VertexPosition(String), VertexOut, FragmentColor(String) }
impl Marker {
    pub fn name(&self) -> &'static str {
        match self { Marker::Decl => "decl", Marker::VertexPosition(_) => "vertex_position", Marker::VertexOut => "vertex_out", Marker::FragmentColor(_) => "fragment_color" }
    }
}

const MARK: &str = "@rtd6-hook";

fn ident(s: &str) -> bool {
    let mut b = s.bytes();
    b.next().is_some_and(|c| c.is_ascii_alphabetic() || c == b'_') && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// The marker on this line, None for an ordinary line, Err for a line that mentions the marker
/// tag but isn't a valid marker for `stage`.
fn parse_marker(line: &str, stage: Stage) -> Result<Option<Marker>, String> {
    if !line.contains(MARK) { return Ok(None); }
    let t = line.trim();
    let rest = t.strip_prefix("//").map(str::trim_start).and_then(|r| r.strip_prefix(MARK)).ok_or_else(|| format!("malformed marker line {t:?}"))?;
    let words: Vec<&str> = rest.split_whitespace().collect();
    let m = match words.as_slice() {
        ["decl"] => Marker::Decl,
        ["vertex_out"] => Marker::VertexOut,
        ["vertex_position", v] if ident(v) => Marker::VertexPosition((*v).into()),
        ["fragment_color", v] if ident(v) => Marker::FragmentColor((*v).into()),
        _ => return Err(format!("unknown marker {t:?}")),
    };
    let ok = match (&m, stage) {
        (Marker::Decl, _) => true,
        (Marker::VertexPosition(_) | Marker::VertexOut, s) => s == Stage::Vertex,
        (Marker::FragmentColor(_), s) => s == Stage::Fragment,
    };
    if !ok { return Err(format!("marker `{}` in the wrong stage", m.name())); }
    Ok(Some(m))
}

/// The program's markers, in order; Err on an unknown, misplaced or duplicated one.
pub fn markers(src: &str, stage: Stage) -> Result<Vec<Marker>, String> {
    let mut out: Vec<Marker> = Vec::new();
    for line in src.lines() {
        if let Some(m) = parse_marker(line, stage)? {
            if out.iter().any(|o| o.name() == m.name()) { return Err(format!("marker `{}` appears twice", m.name())); }
            out.push(m);
        }
    }
    Ok(out)
}

/// The program with each marker line replaced by `insert(marker)` (a None removes the line).
/// Every other line is kept byte for byte, so `splice(src, stage, |_| None)` is the stock source.
pub fn splice(src: &str, stage: Stage, mut insert: impl FnMut(&Marker) -> Option<String>) -> Result<String, String> {
    markers(src, stage)?;
    let mut out = String::with_capacity(src.len() + 256);
    for line in src.split_inclusive('\n') {
        match parse_marker(line, stage)? {
            None => out.push_str(line),
            Some(m) => {
                if let Some(text) = insert(&m) {
                    out.push_str(&text);
                    if !text.ends_with('\n') { out.push('\n'); }
                }
            }
        }
    }
    Ok(out)
}

/// The stock program: the marked source without its marker lines.
pub fn stock(src: &str, stage: Stage) -> String {
    // (The marker tests prove every engine program parses; a failure here is a build bug.)
    splice(src, stage, |_| None).unwrap_or_else(|e| panic!("engine shader markers: {e}"))
}

// ---------------------------------------------------------------------------------------------
// Targets and contracts (spec 1.4)
// ---------------------------------------------------------------------------------------------

/// The targets a manifest may name (`models` comes later). UI has none, ever.
pub const TARGETS: &[&str] = &["sprites", "particles", "map", "post"];
/// Targets whose contract has a vertex hook.
const VERTEX_TARGETS: &[&str] = &["sprites", "particles"];
/// Every engine name in the spec's contracts, built or not, so a mod using one this build lacks
/// is told "not available yet" rather than "unknown".
const CONTRACT_NAMES: &[&str] = &[
    "rtd6_fragment", "rtd6_vertex", "rtd6_uv", "rtd6_color", "rtd6_slot", "rtd6_kind", "rtd6_world", "rtd6_tint",
    "rtd6_texel", "rtd6_normal", "rtd6_clock", "rtd6_real", "rtd6_screen", "rtd6_u", "rtd6_tick", "rtd6_phase",
    "rtd6_byte", "rtd6_u16", "rtd6_unorm16", "rtd6_s8", "rtd6_hsv",
];
/// The engine names a hook of `target` may use in this build (its hook function first).
fn available(target: &str, stage: Stage) -> &'static [&'static str] {
    match (target, stage) {
        ("sprites", Stage::Fragment) => &["rtd6_fragment", "rtd6_uv", "rtd6_color", "rtd6_world"],
        (_, Stage::Fragment) => &["rtd6_fragment"],
        (_, Stage::Vertex) => &["rtd6_vertex"],
    }
}
fn contract_name(n: &str) -> bool {
    CONTRACT_NAMES.contains(&n)
        || ["rtd6_dsize", "rtd6_d"].iter().any(|p| n.strip_prefix(p).is_some_and(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit())))
}

// ---------------------------------------------------------------------------------------------
// The static check (spec 2.2): a small tokenizer, macro expansion and a loop-header matcher.
// ---------------------------------------------------------------------------------------------

pub const MAX_FRAGMENT_BYTES: u64 = 16 * 1024;
pub const MAX_VERTEX_BYTES: u64 = 8 * 1024;
pub const MAX_SHADER_BYTES: u64 = 64 * 1024;
const MAX_LOOP: i64 = 64;
const MAX_NEST: i64 = 256;
const MAX_LOOKUPS: i64 = 32;
const MAX_EXPANDED: usize = 100_000;

const DIRECTIVES: &[&str] = &["define", "undef", "if", "ifdef", "ifndef", "elif", "else", "endif"];
const KEYWORDS: &[&str] = &[
    "attribute", "const", "uniform", "varying", "break", "continue", "do", "for", "while", "if", "else", "in", "out",
    "inout", "float", "int", "void", "bool", "true", "false", "lowp", "mediump", "highp", "precision", "invariant",
    "discard", "return", "mat2", "mat3", "mat4", "vec2", "vec3", "vec4", "ivec2", "ivec3", "ivec4", "bvec2", "bvec3",
    "bvec4", "sampler2D", "samplerCube", "struct", "texture2D", "textureCube", "defined",
];
const TYPES: &[&str] = &[
    "float", "int", "void", "bool", "mat2", "mat3", "mat4", "vec2", "vec3", "vec4", "ivec2", "ivec3", "ivec4", "bvec2",
    "bvec3", "bvec4", "sampler2D", "samplerCube",
];
const BANNED_CALLS: &[&str] = &[
    "texture2DLod", "texture2DProj", "texture2DProjLod", "textureCubeLod", "texture2DLodEXT", "texture2DProjLodEXT",
    "textureCubeLodEXT", "texture2DGradEXT", "texture2DProjGradEXT", "textureCubeGradEXT", "dFdx", "dFdy", "fwidth",
];
const GL_ALLOWED: &[&str] = &["gl_FragCoord", "gl_FrontFacing", "gl_PointCoord"];

#[derive(Clone, Debug)]
struct Tok { s: String, line: u32 }
impl Tok {
    fn id(&self) -> bool { self.s.as_bytes()[0].is_ascii_alphabetic() || self.s.as_bytes()[0] == b'_' }
}

/// Comments become spaces (newlines kept, so lines still count).
fn strip_comments(src: &str) -> Result<String, String> {
    let (b, mut out, mut i) = (src.as_bytes(), String::with_capacity(src.len()), 0);
    while i < b.len() {
        if b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' { i += 1; }
        } else if b[i..].starts_with(b"/*") {
            let start = i;
            i += 2;
            while i < b.len() && !b[i..].starts_with(b"*/") {
                if b[i] == b'\n' { out.push('\n'); }
                i += 1;
            }
            if i >= b.len() { return Err(format!("{}: unterminated /* comment", 1 + src[..start].matches('\n').count())); }
            i += 2;
            out.push(' ');
        } else {
            let c = src[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    Ok(out)
}

const PUNCT2: &[&str] = &["++", "--", "+=", "-=", "*=", "/=", "<=", ">=", "==", "!=", "&&", "||", "^^", "<<", ">>"];

fn lex(text: &str, line: u32, out: &mut Vec<Tok>) -> Result<(), String> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() { i += 1; continue; }
        let start = i;
        if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
        } else if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || ((b[i] == b'+' || b[i] == b'-') && matches!(b[i - 1], b'e' | b'E'))) { i += 1; }
        } else if !c.is_ascii() {
            return Err(format!("{line}: characters outside ASCII are only allowed in comments"));
        } else {
            i += if PUNCT2.iter().any(|p| b[i..].starts_with(p.as_bytes())) { 2 } else { 1 };
        }
        out.push(Tok { s: text[start..i].to_owned(), line });
    }
    Ok(())
}

#[derive(Clone)]
struct Macro { params: Option<Vec<String>>, body: Vec<Tok> }
enum Item { Tok(Tok), Define(String, Macro), Undef(String) }

fn int_literal(s: &str) -> Option<i64> {
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) { return i64::from_str_radix(h, 16).ok(); }
    if s.len() > 1 && s.starts_with('0') { return i64::from_str_radix(&s[1..], 8).ok(); }
    s.parse().ok()
}

/// The source as directives and code tokens, in order.
fn items(code: &str) -> Result<Vec<Item>, String> {
    let mut out = Vec::new();
    for (n, line) in code.lines().enumerate() {
        let n = n as u32 + 1;
        let t = line.trim_start();
        let Some(d) = t.strip_prefix('#') else {
            let mut toks = Vec::new();
            lex(line, n, &mut toks)?;
            out.extend(toks.into_iter().map(Item::Tok));
            continue;
        };
        let d = d.trim_start();
        let name_len = d.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
        let (name, rest) = d.split_at(name_len);
        if name.is_empty() && rest.trim().is_empty() { continue; }
        if !DIRECTIVES.contains(&name) { return Err(format!("{n}: #{name} is not allowed")); }
        match name {
            "define" => {
                let rest = rest.trim_start();
                let m_len = rest.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
                let (mname, after) = rest.split_at(m_len);
                if !ident(mname) { return Err(format!("{n}: #define needs a name")); }
                if KEYWORDS.contains(&mname) || BANNED_CALLS.contains(&mname) { return Err(format!("{n}: a macro can't redefine `{mname}`")); }
                if mname.starts_with("gl_") || mname.starts_with('_') || mname.starts_with("rtd6_") || mname.starts_with("RTD6_") {
                    return Err(format!("{n}: the macro name `{mname}` is reserved"));
                }
                let (params, body) = if let Some(p) = after.strip_prefix('(') {
                    let close = p.find(')').ok_or_else(|| format!("{n}: #define {mname}( has no )"))?;
                    let params: Vec<String> = p[..close].split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect();
                    if params.iter().any(|s| !ident(s)) { return Err(format!("{n}: bad parameters for macro `{mname}`")); }
                    (Some(params), &p[close + 1..])
                } else {
                    (None, after)
                };
                let mut toks = Vec::new();
                lex(body, n, &mut toks)?;
                out.push(Item::Define(mname.to_owned(), Macro { params, body: toks }));
            }
            "undef" => out.push(Item::Undef(rest.trim().to_owned())),
            _ => {} // conditionals: both branches are scanned
        }
    }
    Ok(out)
}

/// Code tokens with every macro expanded (the defines in force where each is used).
fn expand(items: Vec<Item>) -> Result<Vec<Tok>, String> {
    fn push(t: Tok, rest: &mut std::iter::Peekable<std::vec::IntoIter<Tok>>, macros: &HashMap<String, Macro>, active: &mut Vec<String>, out: &mut Vec<Tok>) -> Result<(), String> {
        if out.len() > MAX_EXPANDED { return Err(format!("{}: macros expand too far", t.line)); }
        let Some(m) = macros.get(&t.s).filter(|_| t.id() && !active.contains(&t.s)) else { out.push(t); return Ok(()) };
        let line = t.line;
        let mut body = m.body.clone();
        if let Some(params) = &m.params {
            // A function-like macro without arguments is just a name.
            if rest.peek().is_none_or(|n| n.s != "(") { out.push(t); return Ok(()); }
            rest.next();
            let (mut args, mut cur, mut depth) = (Vec::<Vec<Tok>>::new(), Vec::new(), 0);
            loop {
                let a = rest.next().ok_or_else(|| format!("{line}: macro `{}` call has no )", t.s))?;
                match a.s.as_str() {
                    "(" => depth += 1,
                    ")" if depth == 0 => break,
                    ")" => depth -= 1,
                    "," if depth == 0 => { args.push(std::mem::take(&mut cur)); continue; }
                    _ => {}
                }
                cur.push(a);
            }
            if !cur.is_empty() || !args.is_empty() { args.push(cur); }
            if args.len() != params.len() { return Err(format!("{line}: macro `{}` takes {} arguments", t.s, params.len())); }
            body = body.into_iter().flat_map(|b| match params.iter().position(|p| *p == b.s) {
                Some(k) => args[k].clone(),
                None => vec![b],
            }).collect();
        }
        active.push(t.s.clone());
        if active.len() > 32 { return Err(format!("{line}: macros nest too deep")); }
        for b in &mut body { b.line = line; }
        let mut inner = body.into_iter().peekable();
        while let Some(b) = inner.next() { push(b, &mut inner, macros, active, out)?; }
        active.pop();
        Ok(())
    }
    let mut macros: HashMap<String, Macro> = HashMap::new();
    let mut out = Vec::new();
    let mut it = items.into_iter().peekable();
    let mut pending: Vec<Tok> = Vec::new();
    // (Runs of code tokens between directives expand together, so a call's arguments may span lines.)
    let flush = |pending: &mut Vec<Tok>, macros: &HashMap<String, Macro>, out: &mut Vec<Tok>| -> Result<(), String> {
        let mut run = std::mem::take(pending).into_iter().peekable();
        while let Some(t) = run.next() { push(t, &mut run, macros, &mut Vec::new(), out)?; }
        Ok(())
    };
    while let Some(item) = it.next() {
        match item {
            Item::Tok(t) => pending.push(t),
            Item::Define(n, m) => { flush(&mut pending, &macros, &mut out)?; macros.insert(n, m); }
            Item::Undef(n) => { flush(&mut pending, &macros, &mut out)?; macros.remove(&n); }
        }
    }
    flush(&mut pending, &macros, &mut out)?;
    Ok(out)
}

/// One past the end of the statement starting at `j`.
fn stmt_end(t: &[Tok], j: usize, depth: u32) -> Option<usize> {
    if depth > 64 { return None; }
    let matching = |open: usize| -> Option<usize> {
        let (o, c) = if t.get(open)?.s == "{" { ("{", "}") } else { ("(", ")") };
        let mut d = 0;
        for (k, x) in t.iter().enumerate().skip(open) {
            if x.s == o { d += 1; } else if x.s == c { d -= 1; if d == 0 { return Some(k); } }
        }
        None
    };
    match t.get(j)?.s.as_str() {
        "{" => Some(matching(j)? + 1),
        "for" => stmt_end(t, matching(j + 1)? + 1, depth + 1),
        "if" => {
            let e = stmt_end(t, matching(j + 1)? + 1, depth + 1)?;
            if t.get(e).is_some_and(|x| x.s == "else") { stmt_end(t, e + 1, depth + 1) } else { Some(e) }
        }
        _ => {
            let mut d = 0;
            for (k, x) in t.iter().enumerate().skip(j) {
                match x.s.as_str() { "(" | "[" => d += 1, ")" | "]" => d -= 1, ";" if d == 0 => return Some(k + 1), _ => {} }
            }
            None
        }
    }
}

const LOOP_FORM: &str = "for loops must be `for (int i = A; i < B; i++)` with constant A and B (GLSL ES 1.00 Appendix A)";

/// A `for` header at `t[i]`: (index name, iterations, index of its `)`).
fn loop_header(t: &[Tok], i: usize, consts: &HashMap<String, i64>) -> Result<(String, i64, usize), String> {
    let line = t[i].line;
    let bad = || format!("{line}: {LOOP_FORM}");
    let s = |k: usize| t.get(i + k).map(|x| x.s.as_str()).unwrap_or("");
    // A value: [-] literal or const int.
    let value = |k: usize| -> Option<(i64, usize)> {
        let (neg, k) = if s(k) == "-" { (true, k + 1) } else { (false, k) };
        let v = int_literal(s(k)).or_else(|| consts.get(s(k)).copied())?;
        Some((if neg { -v } else { v }, k + 1))
    };
    if s(1) != "(" || s(2) != "int" || !ident(s(3)) || s(4) != "=" { return Err(bad()); }
    let var = s(3).to_owned();
    let (start, k) = value(5).ok_or_else(bad)?;
    if s(k) != ";" || s(k + 1) != var { return Err(bad()); }
    let op = s(k + 2).to_owned();
    if !["<", "<=", ">", ">=", "!=", "=="].contains(&op.as_str()) { return Err(bad()); }
    let (end, k) = value(k + 3).ok_or_else(bad)?;
    if s(k) != ";" { return Err(bad()); }
    let k = k + 1;
    let (step, k) = match (s(k), s(k + 1)) {
        (v, "++") if v == var => (1, k + 2),
        (v, "--") if v == var => (-1, k + 2),
        ("++", v) if v == var => (1, k + 2),
        ("--", v) if v == var => (-1, k + 2),
        (v, "+=") if v == var => { let (c, k) = value(k + 2).ok_or_else(bad)?; (c, k) }
        (v, "-=") if v == var => { let (c, k) = value(k + 2).ok_or_else(bad)?; (-c, k) }
        _ => return Err(bad()),
    };
    if s(k) != ")" { return Err(bad()); }
    let cond = |x: i64| match op.as_str() { "<" => x < end, "<=" => x <= end, ">" => x > end, ">=" => x >= end, "!=" => x != end, _ => x == end };
    let (mut x, mut n) = (start, 0);
    while cond(x) {
        n += 1;
        if n > MAX_LOOP { return Err(format!("{line}: a loop runs at most {MAX_LOOP} times")); }
        x += step;
    }
    Ok((var, n, i + k))
}

/// Checks a hook file of `target` against the source rules. `rel` names it in messages
/// (`shaders/glow.glsl:12: while loops are not allowed`).
pub fn check(src: &str, rel: &str, target: &str, stage: Stage) -> Result<(), String> {
    let at = |e: String| format!("{rel}:{e}");
    if src.contains('\0') { return Err(format!("{rel}: contains a NUL byte")); }
    if let Some(n) = src.lines().position(|l| l.contains(MARK)) { return Err(format!("{rel}:{}: `{MARK}` markers can't appear in a mod's file", n + 1)); }
    // (macroquad grabs the whole screen for every draw whose fragment source contains this text,
    // comments included: quad_gl.rs make_pipeline.)
    if let Some(n) = src.lines().position(|l| l.contains("_ScreenTexture")) { return Err(format!("{rel}:{}: `_ScreenTexture` is not allowed, even in a comment", n + 1)); }
    let code = strip_comments(src).map_err(at)?;
    if let Some(n) = code.lines().position(|l| l.contains('\\')) { return Err(format!("{rel}:{}: line continuations (\\) are not allowed", n + 1)); }
    let t = expand(items(&code).map_err(at)?).map_err(at)?;
    let err = |k: usize, msg: String| Err(format!("{rel}:{}: {msg}", t[k].line));
    let allowed = available(target, stage);
    let hook = allowed[0];
    // `const int NAME = [-]literal;` (loop bounds may use them).
    let mut consts = HashMap::new();
    for w in t.windows(6) {
        if w[0].s == "const" && w[1].s == "int" && ident(&w[2].s) && w[3].s == "=" {
            let v = if w[4].s == "-" { w.get(5).and_then(|x| int_literal(&x.s)).map(|v| -v) } else { int_literal(&w[4].s).filter(|_| w[5].s == ";") };
            if let Some(v) = v { consts.insert(w[2].s.clone(), v); }
        }
    }
    let (mut loops, mut lookups): (Vec<(usize, i64)>, i64) = (Vec::new(), 0);
    let mut defined = false;
    for k in 0..t.len() {
        while loops.last().is_some_and(|&(end, _)| k >= end) { loops.pop(); }
        if !t[k].id() { continue; }
        let s = t[k].s.as_str();
        match s {
            "uniform" | "attribute" | "varying" => return err(k, format!("`{s}` declarations are not allowed (the engine declares the inputs)")),
            "while" => return err(k, "while loops are not allowed".into()),
            "do" => return err(k, "do loops are not allowed".into()),
            _ if BANNED_CALLS.contains(&s) => return err(k, format!("`{s}` is not allowed")),
            _ if s.starts_with("gl_") && !GL_ALLOWED.contains(&s) => return err(k, format!("`{s}` is not allowed (only gl_FragCoord, gl_FrontFacing, gl_PointCoord)")),
            _ if s.starts_with('_') => return err(k, format!("`{s}`: names starting with _ are not allowed")),
            _ => {}
        }
        if s.starts_with("rtd6_") {
            let declares = k > 0 && TYPES.contains(&t[k - 1].s.as_str());
            if declares && s != hook { return err(k, format!("`{s}` is an engine name; a mod can't declare it")); }
            if declares { defined = true; }
            if !allowed.contains(&s) {
                return err(k, if contract_name(s) { format!("`{s}` is not available to {target} hooks in this game version") } else { format!("`{s}` is not an engine name") });
            }
        }
        if s == "for" {
            let (var, n, close) = loop_header(&t, k, &consts).map_err(at)?;
            let end = stmt_end(&t, close + 1, 0).ok_or_else(|| format!("{rel}:{}: can't find the end of this loop", t[k].line))?;
            for j in close + 1..end {
                let writes = t[j].s == var && (t.get(j + 1).is_some_and(|n| ["=", "+=", "-=", "*=", "/=", "++", "--"].contains(&n.s.as_str()))
                    || j > 0 && (t[j - 1].s == "++" || t[j - 1].s == "--"));
                if writes { return err(j, format!("the loop index `{var}` is changed in the loop body")); }
            }
            loops.push((end, n));
            if loops.iter().map(|l| l.1).product::<i64>() > MAX_NEST { return err(k, format!("nested loops run at most {MAX_NEST} times in all")); }
        }
        if s == "texture2D" || s == "textureCube" {
            lookups += loops.iter().map(|l| l.1).product::<i64>();
            if lookups > MAX_LOOKUPS { return err(k, format!("at most {MAX_LOOKUPS} texture lookups (a loop body counts once per iteration)")); }
        }
    }
    if !defined {
        let sig = if stage == Stage::Fragment { "vec4 rtd6_fragment(vec4 stock)" } else { "vec3 rtd6_vertex(vec3 p)" };
        return Err(format!("{rel}: no `{sig}` function"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Manifest (spec 3.1) and load-time file checks (2.3 kind 1: refuse the mod)
// ---------------------------------------------------------------------------------------------

/// A manifest's `shaders` (api_version 2).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Shaders {
    /// Shown when the player is asked to allow the shaders; at most 200 characters.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// Target -> hook files.
    pub targets: BTreeMap<String, Hooks>,
    /// Data textures and uniforms (spec 3.2, 3.3) come in a later build; refused until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uniforms: Option<serde_json::Value>,
}
/// A target's hook files, under the mod's `assets/` (`<folder>/<file>.glsl`).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Hooks {
    pub fragment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertex: Option<String>,
}
/// One enabled mod's hooks as a match loads them (`GameData::mod_shaders`, in load order).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Decl {
    pub owner: String,
    pub name: String,
    pub targets: BTreeMap<String, Hooks>,
}

fn glsl_path_ok(rel: &str) -> bool {
    rel.ends_with(".glsl") && rel.split('/').count() == 2 && rrbtd6_coop::mods::asset_path_ok(&format!("assets/{rel}"))
}
impl Shaders {
    /// Each (target, stage, file) the manifest names.
    pub fn files(&self) -> impl Iterator<Item = (&str, Stage, &str)> {
        self.targets.iter().flat_map(|(t, h)| {
            std::iter::once((t.as_str(), Stage::Fragment, h.fragment.as_str())).chain(h.vertex.as_deref().map(|v| (t.as_str(), Stage::Vertex, v)))
        })
    }
}

/// The manifest's `shaders` (names and limits only; `check_files` reads the files).
pub fn validate(s: Option<&Shaders>, api: u32) -> Result<(), String> {
    let Some(s) = s else { return Ok(()) };
    if api < 2 { return Err("shaders need api_version 2".into()); }
    if s.data.is_some() { return Err("shaders.data (data textures) needs a later version of the game".into()); }
    if s.uniforms.is_some() { return Err("shaders.uniforms needs a later version of the game".into()); }
    if s.about.chars().count() > 200 || s.about.chars().any(char::is_control) { return Err("shaders.about is over 200 characters or contains control characters".into()); }
    if s.targets.is_empty() { return Err("shaders.targets names no target".into()); }
    for (t, h) in &s.targets {
        if !TARGETS.contains(&t.as_str()) { return Err(format!("Unknown shader target {t:?}: one of {}", TARGETS.join(", "))); }
        if h.vertex.is_some() && !VERTEX_TARGETS.contains(&t.as_str()) { return Err(format!("Shader target {t} has no vertex hook")); }
    }
    if let Some((_, _, bad)) = s.files().find(|f| !glsl_path_ok(f.2)) { return Err(format!("Shader {bad:?} must be <folder>/<file>.glsl under assets/")); }
    Ok(())
}

/// At load: every hook file is there, a plain file of UTF-8 text without NUL, within the sizes
/// (16 KiB fragment, 8 KiB vertex, 64 KiB in all). They are files under `assets/`, so the mod's
/// 10 MiB counts them. The folder must be named after the mod (the renderer finds them there,
/// as co-op places art).
pub fn check_files(folder: &std::path::Path, id: &str, s: Option<&Shaders>) -> Result<(), String> {
    let Some(s) = s else { return Ok(()) };
    if folder.file_name().is_none_or(|n| n != id) { return Err(format!("Rename the mod's folder to \"{id}\" to use its shaders")); }
    let mut seen = BTreeSet::new();
    let mut total = 0;
    for (_, stage, rel) in s.files() {
        let text = read_hook(folder, rel, stage)?;
        if seen.insert(rel) { total += text.len() as u64; }
    }
    if total > MAX_SHADER_BYTES { return Err(format!("A mod's shader files are at most {} KiB in all", MAX_SHADER_BYTES / 1024)); }
    Ok(())
}

/// A hook file's text, checked as `check_files` describes.
pub fn read_hook(folder: &std::path::Path, rel: &str, stage: Stage) -> Result<String, String> {
    let cap = if stage == Stage::Fragment { MAX_FRAGMENT_BYTES } else { MAX_VERTEX_BYTES };
    let path = folder.join("assets").join(rel);
    let meta = std::fs::symlink_metadata(&path).ok().filter(|m| m.is_file()).ok_or_else(|| format!("Shader assets/{rel} is missing"))?;
    if meta.len() > cap { return Err(format!("Shader assets/{rel} is over {} KiB", cap / 1024)); }
    let bytes = std::fs::read(&path).map_err(|e| format!("Cannot read shader assets/{rel}: {}", e.kind()))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("Shader assets/{rel} is not UTF-8 text"))?;
    if text.contains('\0') { return Err(format!("Shader assets/{rel} contains a NUL byte")); }
    Ok(text)
}

// ---------------------------------------------------------------------------------------------
// Programs with hooks (spec 1.3 inserts, 3.3 prelude) and the registry (6.1)
// ---------------------------------------------------------------------------------------------

/// The message for a target whose program lacks a marker a hook needs (spec 1.3: never guessed).
fn need(target: &str, src: &str, stage: Stage, names: &[&str]) -> Result<(), String> {
    let have = markers(src, stage).map_err(|e| format!("{target} can't be changed by mods in this game version ({e})"))?;
    match names.iter().find(|n| !have.iter().any(|m| m.name() == **n)) {
        Some(n) => Err(format!("{target} can't be changed by mods in this game version (its shader has no `{n}` marker)")),
        None => Ok(()),
    }
}

const SPRITE_VS_DECL: &str = "varying vec2 rtd6_uv;\nvarying vec3 rtd6_world;\n";
const SPRITE_VS_OUT: &str = "    rtd6_uv = texcoord;\n    rtd6_world = (Model * vec4(position, 1.0)).xyz * vec3(1.0, 1.0, -1.0);\n";

/// The `sprites` target's (vertex, fragment) sources with a fragment hook; `additive` sets
/// `RTD6_ADDITIVE`. The hook's own lines are numbered from 1 (`#line 0`: in GLSL ES 1.00 the line
/// after `#line n` is n + 1; checked on macOS), so a driver's message points into the mod's file.
pub fn sprite_program(hook: &str, additive: bool) -> Result<(String, String), String> {
    use crate::render3d::{SPRITE_FS, SPRITE_VS};
    need("sprites", SPRITE_VS, Stage::Vertex, &["decl", "vertex_out"])?;
    need("sprites", SPRITE_FS, Stage::Fragment, &["decl", "fragment_color"])?;
    let vs = splice(SPRITE_VS, Stage::Vertex, |m| match m {
        Marker::Decl => Some(SPRITE_VS_DECL.into()),
        Marker::VertexOut => Some(SPRITE_VS_OUT.into()),
        _ => None,
    })?;
    let fs = splice(SPRITE_FS, Stage::Fragment, |m| match m {
        Marker::Decl => Some(format!(
            "#define RTD6_API 1\n#define RTD6_ADDITIVE {}\n#ifdef GL_FRAGMENT_PRECISION_HIGH\nvarying highp vec2 rtd6_uv;\nvarying highp vec3 rtd6_world;\n#else\nvarying mediump vec2 rtd6_uv;\nvarying mediump vec3 rtd6_world;\n#endif\n#define rtd6_color color\n#line 0\n{hook}\n",
            additive as u8
        )),
        Marker::FragmentColor(v) => Some(format!("    {v} = rtd6_fragment({v});")),
        _ => None,
    })?;
    Ok((vs, fs))
}

/// A one-line reason: control characters removed, at most 200 characters.
fn one_line(s: &str) -> String {
    let line = s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let clean: String = line.chars().filter(|c| !c.is_control()).collect();
    if clean.chars().count() > 200 { clean.chars().take(199).chain(std::iter::once('…')).collect() } else { clean }
}

/// The `sprites` override of one mod: [alpha, additive].
fn build_sprites(folder: &std::path::Path, hooks: &Hooks) -> Result<[macroquad::material::Material; 2], String> {
    use macroquad::prelude::*;
    if hooks.vertex.is_some() { need("sprites", crate::render3d::SPRITE_VS, Stage::Vertex, &["vertex_position"])?; }
    if unsafe { get_internal_gl() }.quad_context.info().backend != macroquad::miniquad::Backend::OpenGl {
        return Err("mod shaders need the OpenGL backend".into());
    }
    let src = read_hook(folder, &hooks.fragment, Stage::Fragment)?;
    check(&src, &hooks.fragment, "sprites", Stage::Fragment)?;
    let mat = |additive: bool| -> Result<Material, String> {
        let (vs, fs) = sprite_program(&src, additive)?;
        load_material(ShaderSource::Glsl { vertex: &vs, fragment: &fs }, crate::render3d::sprite_params(additive)).map_err(|e| {
            let full = format!("{e:?}");
            eprintln!("Mod shader {}: graphics driver: {full}", hooks.fragment);
            let text = match e {
                macroquad::Error::ShaderError(macroquad::miniquad::ShaderError::CompilationError { error_message, .. })
                | macroquad::Error::ShaderError(macroquad::miniquad::ShaderError::LinkError(error_message)) => error_message,
                other => format!("{other:?}"),
            };
            let line = one_line(&text);
            format!("graphics driver: {}", if line.is_empty() { "compile failed without a message".into() } else { line })
        })
    };
    Ok([mat(false)?, mat(true)?])
}

#[derive(Default)]
struct Registry {
    /// The match's hooks this was built for (`Game::mod_shaders`, compared by pointer).
    key: Option<std::sync::Arc<Vec<Decl>>>,
    sprites: Option<[macroquad::material::Material; 2]>,
    /// Whose `sprites` override it is: (name, id).
    sprites_owner: (String, String),
}
thread_local! {
    /// On only inside a match's world pass with an override built (`begin_world`).
    static ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// An override drew since `take_drew`.
    static DREW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// A new match's overrides were built since `take_loaded`.
    static LOADED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static REG: std::cell::RefCell<Registry> = std::cell::RefCell::new(Registry::default());
}
/// Shader problems by mod id, kept until the next match load (the Mods screen shows them).
static PROBLEMS: std::sync::Mutex<BTreeMap<String, Vec<String>>> = std::sync::Mutex::new(BTreeMap::new());
/// Mods already told this run that their shaders wait for the player's permission.
static ASKED: std::sync::Mutex<BTreeSet<String>> = std::sync::Mutex::new(BTreeSet::new());

/// This mod's shader problems from the last match load ("<target> shader not used: <reason>").
pub fn problems(id: &str) -> Vec<String> {
    PROBLEMS.lock().map(|p| p.get(id).cloned().unwrap_or_default()).unwrap_or_default()
}

/// What can be told without a GPU, for the Mods screen before any match: the markers a target
/// lacks and the source rules (2.2), in the same wording as a match load.
pub fn static_problems(folder: &std::path::Path, s: &Shaders) -> Vec<String> {
    s.targets.iter().filter_map(|(target, hooks)| {
        let r = if target != "sprites" {
            need(target, "", Stage::Fragment, &["decl"])
        } else if hooks.vertex.is_some() {
            need("sprites", crate::render3d::SPRITE_VS, Stage::Vertex, &["vertex_position"])
        } else {
            read_hook(folder, &hooks.fragment, Stage::Fragment).and_then(|src| check(&src, &hooks.fragment, target, Stage::Fragment))
        };
        r.err().map(|e| format!("{target} shader not used: {}", one_line(&e)))
    }).collect()
}

/// Builds the overrides when the match changed (spec 6.1: at match load; menu worlds never call
/// this, and `end_world` turns overrides off after each world pass). Nothing is built in Safe
/// Mode, with the global switch off, or for a mod the player hasn't allowed (spec 5: keyed by its
/// files' hash). Failures fall back to the stock shader for that target with a message and a
/// toast (2.3); nothing here can stop the match.
fn sync(decls: &std::sync::Arc<Vec<Decl>>, root: &std::path::Path) {
    use crate::shader_guard as guard;
    REG.with(|r| {
        let mut r = r.borrow_mut();
        if r.key.as_ref().is_some_and(|k| std::sync::Arc::ptr_eq(k, decls)) { return; }
        let was_empty = r.key.as_ref().is_none_or(|k| k.is_empty());
        *r = Registry { key: Some(decls.clone()), ..Default::default() };
        if decls.is_empty() && was_empty { return; }
        LOADED.set(true);
        let mut problems: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let settings = crate::read_settings(root);
        if guard::safe_mode(&settings) || guard::all_off(&settings) || decls.is_empty() {
            if guard::safe_mode(&settings) && !decls.is_empty() { guard::toast("Safe Mode: mod shaders are off. Turn them back on in Mods.".into()); }
            if let Ok(mut p) = PROBLEMS.lock() { *p = problems; }
            return;
        }
        let mut owner: BTreeMap<&str, &str> = BTreeMap::new();
        for d in decls.iter() {
            let folder = crate::modding::directory(root).join(&d.owner);
            let hash = guard::files_hash(&folder, &d.targets);
            if !hash.as_deref().is_some_and(|h| guard::allowed(&settings, &d.owner, h)) {
                if ASKED.lock().is_ok_and(|mut a| a.insert(d.owner.clone())) {
                    guard::toast(format!("{}: its shaders are off until you allow them on its page in Mods.", d.name));
                }
                continue;
            }
            for (target, hooks) in &d.targets {
                let result = if let Some(first) = owner.get(target.as_str()) {
                    Err(format!("{first} already changes it (one mod per target, in load order)"))
                } else if target == "sprites" {
                    build_sprites(&folder, hooks).map(|m| { r.sprites = Some(m); r.sprites_owner = (d.name.clone(), d.owner.clone()); })
                } else {
                    need(target, "", Stage::Fragment, &["decl"])
                };
                owner.entry(target).or_insert(&d.name);
                if let Err(e) = result {
                    let msg = format!("{target} shader not used: {}", one_line(&e));
                    eprintln!("{}: {msg}", d.name);
                    problems.entry(d.owner.clone()).or_default().push(msg);
                }
            }
            // (The toast: once per mod per match, naming its first failing target.)
            if let Some(first) = problems.get(&d.owner).and_then(|p| p.first()) {
                let target = first.split(' ').next().unwrap_or("");
                guard::toast(format!("{}: {target} shader not used. See Mods for details.", d.name));
            }
        }
        if let Ok(mut p) = PROBLEMS.lock() { *p = problems; }
    });
}

/// Start of a match's world pass: builds overrides on a new match, then turns them on (not after
/// the stall dialog turned them off for this run).
pub fn begin_world(decls: &std::sync::Arc<Vec<Decl>>, root: &std::path::Path) {
    sync(decls, root);
    ON.set(!crate::shader_guard::session_off() && REG.with(|r| r.borrow().sprites.is_some()));
}
/// End of the world pass: everything after (overlay, HUD, menus) draws stock.
pub fn end_world() { ON.set(false); }
/// Once a frame: the overrides that drew since the last call, as (name, id, target).
pub fn take_drew() -> Vec<(String, String, String)> {
    if !DREW.replace(false) { return Vec::new(); }
    REG.with(|r| { let r = r.borrow(); vec![(r.sprites_owner.0.clone(), r.sprites_owner.1.clone(), "sprites".into())] })
}
/// Whether a new match's overrides were built since the last call (the stall detector's warm-up).
pub fn take_loaded() -> bool { LOADED.replace(false) }

/// The `sprites` override to draw with, while one is on.
#[inline]
pub fn sprite_override(additive: bool) -> Option<macroquad::material::Material> {
    if !ON.get() { return None; }
    DREW.set(true);
    REG.with(|r| r.borrow().sprites.as_ref().map(|m| m[additive as usize].clone()))
}

#[cfg(test)]
mod marker_tests {
    use super::*;
    use crate::render3d::{SPRITE_FS, SPRITE_VS};

    /// The sprite program exactly as it was before markers (render3d.rs at 8d3477f5).
    const OLD_SPRITE_VS: &str = "#version 100\nattribute vec3 position;\nattribute vec2 texcoord;\nattribute vec4 color0;\nvarying lowp vec2 uv;\nvarying lowp vec4 color;\nuniform mat4 Model;\nuniform mat4 Projection;\nvoid main() {\n    gl_Position = Projection * Model * vec4(position, 1);\n    color = color0 / 255.0;\n    uv = texcoord;\n}";
    const OLD_SPRITE_FS: &str = "#version 100\nprecision mediump float;\nvarying lowp vec2 uv;\nvarying lowp vec4 color;\nuniform sampler2D Texture;\nvoid main() {\n    gl_FragColor = texture2D(Texture, uv) * color;\n}";

    #[test]
    fn stock_sprite_program_is_byte_identical() {
        assert_eq!(stock(SPRITE_VS, Stage::Vertex), OLD_SPRITE_VS);
        assert_eq!(stock(SPRITE_FS, Stage::Fragment), OLD_SPRITE_FS);
        assert_eq!(crate::render3d::sprite_vs(), OLD_SPRITE_VS);
        assert_eq!(crate::render3d::sprite_fs(), OLD_SPRITE_FS);
    }

    #[test]
    fn sprite_program_has_its_markers() {
        assert_eq!(markers(SPRITE_VS, Stage::Vertex).unwrap(), [Marker::Decl, Marker::VertexOut]);
        assert_eq!(markers(SPRITE_FS, Stage::Fragment).unwrap(), [Marker::Decl, Marker::FragmentColor("gl_FragColor".into())]);
    }

    #[test]
    fn bad_markers_are_refused_never_guessed() {
        let dup = "a\n// @rtd6-hook decl\n//@rtd6-hook decl\n";
        assert!(markers(dup, Stage::Fragment).unwrap_err().contains("twice"));
        assert!(markers("// @rtd6-hook vertex_out\n", Stage::Fragment).unwrap_err().contains("wrong stage"));
        assert!(markers("// @rtd6-hook fragment_color c\n", Stage::Vertex).unwrap_err().contains("wrong stage"));
        assert!(markers("// @rtd6-hook colour c\n", Stage::Fragment).unwrap_err().contains("unknown"));
        assert!(markers("// @rtd6-hook fragment_color\n", Stage::Fragment).unwrap_err().contains("unknown"));
        assert!(markers("x = 1; // @rtd6-hook decl\n", Stage::Fragment).unwrap_err().contains("malformed"));
        assert!(splice("// @rtd6-hook decl\n// @rtd6-hook decl\n", Stage::Vertex, |_| None).is_err());
        // Splicing replaces only the marker line; whitespace around it is kept.
        let s = splice("a\n  //   @rtd6-hook   fragment_color  c  \nb", Stage::Fragment, |m| Some(format!("X {}", m.name()))).unwrap();
        assert_eq!(s, "a\nX fragment_color\nb");
    }
}

#[cfg(test)]
mod check_tests {
    use super::*;

    fn frag(body: &str) -> Result<(), String> { check(&format!("vec4 rtd6_fragment(vec4 stock) {{\n{body}\n}}\n"), "shaders/t.glsl", "sprites", Stage::Fragment) }
    fn refused(body: &str, what: &str) {
        let e = frag(body).expect_err(body);
        assert!(e.contains(what), "{body:?}: {e}");
        assert!(e.starts_with("shaders/t.glsl:"), "{e}");
    }

    #[test]
    fn accepts_a_plain_hook() {
        frag("return stock * vec4(1.0, 0.8, 0.8, 1.0);").unwrap();
        frag("vec4 c = texture2D(Texture, rtd6_uv) * rtd6_color; if (c.a < 0.1) discard; return mix(stock, c, 0.5 + 0.0 * rtd6_world.x);").unwrap();
        frag("#if RTD6_API >= 1\nreturn stock;\n#else\nreturn vec4(1.0);\n#endif").unwrap();
        frag("float s = 0.0;\nfor (int i = 0; i < 4; i++) { s += texture2D(Texture, rtd6_uv + float(i) * 0.01).a; }\nreturn stock * s;").unwrap();
        frag("// a comment with while and gl_Position and _x\n/* and uniform */ return stock;").unwrap();
    }

    #[test]
    fn refuses_each_rule() {
        refused("#version 100\nreturn stock;", "#version is not allowed");
        refused("#extension GL_OES_standard_derivatives : enable\nreturn stock;", "#extension");
        refused("#pragma optimize(off)\nreturn stock;", "#pragma");
        refused("#line 4\nreturn stock;", "#line");
        refused("#include \"x\"\nreturn stock;", "#include");
        refused("return vec4(gl_Position.x);", "gl_Position");
        refused("float _x = 1.0; return stock;", "names starting with _");
        refused("// reads _ScreenTexture\nreturn stock;", "`_ScreenTexture` is not allowed, even in a comment");
        refused("float a_ScreenTexture = 1.0; return stock;", "`_ScreenTexture` is not allowed");
        refused("float x = 0.0; while (x < 1.0) { x += 0.5; } return stock;", "while loops");
        refused("float x = 0.0; do { x += 0.5; } while (x < 1.0); return stock;", "do loops");
        refused("return texture2DLod(Texture, rtd6_uv, 0.0);", "texture2DLod");
        refused("return stock * dFdx(rtd6_uv.x);", "dFdx");
        refused("return stock; } uniform float k; vec4 f() { return vec4(k);", "uniform");
        refused("// @rtd6-hook decl\nreturn stock;", "markers can't appear");
        refused("vec2 rtd6_uv = vec2(0.0); return stock;", "can't declare");
        refused("return stock * rtd6_clock.x;", "not available to sprites hooks");
        refused("return stock * rtd6_slot;", "not available");
        refused("return stock * rtd6_frobnicate;", "not an engine name");
        refused("#define W while\nfloat x = 0.0; W (x < 1.0) { x += 1.0; } return stock;", "while loops are not allowed");
        refused("#define while for\nreturn stock;", "a macro can't redefine `while`");
        refused("#define texture2D(a, b) vec4(1.0)\nreturn stock;", "can't redefine");
        refused("float x = 0.0; \\\nreturn stock;", "line continuations");
    }

    #[test]
    fn loops_follow_appendix_a() {
        refused("float s = 0.0; for (int i = 0; i < 65; i++) { s += 1.0; } return stock;", "at most 64 times");
        frag("float s = 0.0; for (int i = 0; i < 64; i++) { s += 1.0; } return stock;").unwrap();
        frag("const int N = 8; float s = 0.0; for (int i = N; i > 0; i -= 2) { s += 1.0; } return stock;").unwrap();
        refused("float s = 0.0; for (int i = 0; i < 4; i++) { i += 1; } return stock;", "loop index `i` is changed");
        refused("float s = 0.0; float n = 4.0; for (float i = 0.0; i < n; i++) { s += 1.0; } return stock;", "for loops must be");
        refused("float s = 0.0; int n = 4; for (int i = 0; i < n; i++) { s += 1.0; } return stock;", "for loops must be");
        refused("float s = 0.0; for (int i = 0; i < 1; i += 0) { s += 1.0; } return stock;", "at most 64 times");
        refused("float s = 0.0; for (int i = 0; i < 32; i++) for (int j = 0; j < 16; j++) s += 1.0; return stock;", "256 times in all");
        frag("float s = 0.0; for (int i = 0; i < 16; i++) for (int j = 0; j < 16; j++) s += 1.0; return stock;").unwrap();
    }

    #[test]
    fn lookups_count_per_iteration_and_through_macros() {
        frag("float s = 0.0; for (int i = 0; i < 32; i++) { s += texture2D(Texture, rtd6_uv).a; } return stock * s;").unwrap();
        refused("float s = texture2D(Texture, rtd6_uv).a; for (int i = 0; i < 32; i++) { s += texture2D(Texture, rtd6_uv).a; } return stock * s;", "at most 32 texture lookups");
        refused("#define S(u) texture2D(Texture, u).a\nfloat s = 0.0; for (int i = 0; i < 17; i++) { s += S(rtd6_uv) + S(rtd6_uv.yx); } return stock * s;", "at most 32 texture lookups");
        // A loop after the first one no longer multiplies.
        frag("float s = 0.0; for (int i = 0; i < 8; i++) { s += 1.0; } s += texture2D(Texture, rtd6_uv).a; return stock * s;").unwrap();
    }

    #[test]
    fn needs_the_hook_function() {
        let e = check("vec4 f(vec4 s) { return s; }", "shaders/t.glsl", "sprites", Stage::Fragment).unwrap_err();
        assert!(e.contains("no `vec4 rtd6_fragment(vec4 stock)` function"), "{e}");
        assert!(check("vec4 rtd6_fragment(vec4 stock) { return stock * rtd6_uv.x; }", "s/t.glsl", "map", Stage::Fragment).unwrap_err().contains("not available to map hooks"));
    }
}

#[cfg(test)]
mod manifest_tests {
    use super::*;
    use crate::modding::Manifest;

    const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/sprite-tint");

    fn manifest(api: u32, shaders: &str) -> Result<Manifest, String> {
        Manifest::parse(format!(r#"{{"api_version":{api},"id":"glow","name":"Glow","version":"1","shaders":{shaders}}}"#).as_bytes())
    }

    #[test]
    fn manifest_rules() {
        let ok = manifest(2, r#"{"about":"Glows.","targets":{"sprites":{"fragment":"shaders/glow.glsl"}}}"#).unwrap();
        assert_eq!(ok.shaders.unwrap().targets["sprites"].fragment, "shaders/glow.glsl");
        let refused = |api: u32, s: &str, what: &str| {
            let e = manifest(api, s).expect_err(s);
            assert!(e.contains(what), "{s}: {e}");
        };
        refused(1, r#"{"targets":{"sprites":{"fragment":"shaders/glow.glsl"}}}"#, "api_version 2");
        refused(2, r#"{"targets":{"hud":{"fragment":"shaders/glow.glsl"}}}"#, "Unknown shader target");
        refused(2, r#"{"targets":{"models":{"fragment":"shaders/glow.glsl"}}}"#, "Unknown shader target");
        refused(2, r#"{"targets":{"map":{"fragment":"shaders/glow.glsl","vertex":"shaders/v.glsl"}}}"#, "no vertex hook");
        refused(2, r#"{"targets":{"sprites":{"fragment":"glow.glsl"}}}"#, "<folder>/<file>.glsl");
        refused(2, r#"{"targets":{"sprites":{"fragment":"shaders/glow.png"}}}"#, "<folder>/<file>.glsl");
        refused(2, r#"{"targets":{"sprites":{"fragment":"../x/glow.glsl"}}}"#, "<folder>/<file>.glsl");
        refused(2, r#"{"targets":{}}"#, "no target");
        refused(2, r#"{"targets":{"sprites":{"fragment":"shaders/glow.glsl"}},"data":[{"name":"glow","size":[4,1]}]}"#, "later version");
        refused(2, r#"{"targets":{"sprites":{"fragment":"shaders/glow.glsl"}},"uniforms":["Glow"]}"#, "later version");
        refused(2, r#"{"targets":{"sprites":{"fragment":"shaders/glow.glsl","extra":1}}}"#, "unknown field");
    }

    #[test]
    fn files_are_checked_and_counted_in_the_mod_size() {
        let base = std::env::temp_dir().join(format!("rtd6-shaders-{}", std::process::id()));
        let folder = base.join("glow");
        std::fs::create_dir_all(folder.join("assets/shaders")).unwrap();
        let s: Shaders = serde_json::from_str(r#"{"targets":{"sprites":{"fragment":"shaders/glow.glsl"}}}"#).unwrap();
        assert!(check_files(&folder, "glow", Some(&s)).unwrap_err().contains("missing"));
        assert!(check_files(&base, "glow", Some(&s)).unwrap_err().contains("Rename the mod's folder"));
        std::fs::write(folder.join("assets/shaders/glow.glsl"), vec![b' '; 16 * 1024 + 1]).unwrap();
        assert!(check_files(&folder, "glow", Some(&s)).unwrap_err().contains("over 16 KiB"));
        std::fs::write(folder.join("assets/shaders/glow.glsl"), [0xff, 0xfe]).unwrap();
        assert!(check_files(&folder, "glow", Some(&s)).unwrap_err().contains("UTF-8"));
        std::fs::write(folder.join("assets/shaders/glow.glsl"), "a\0b").unwrap();
        assert!(check_files(&folder, "glow", Some(&s)).unwrap_err().contains("NUL"));
        std::fs::write(folder.join("assets/shaders/glow.glsl"), "vec4 rtd6_fragment(vec4 stock) { return stock; }").unwrap();
        check_files(&folder, "glow", Some(&s)).unwrap();
        // The mod's 10 MiB counts shader files (they are under assets/).
        let m = manifest(2, r#"{"targets":{"sprites":{"fragment":"shaders/glow.glsl"}}}"#).unwrap();
        let without = crate::modding::mod_bytes(&folder, &m, 100);
        std::fs::write(folder.join("assets/shaders/glow.glsl"), vec![b' '; 4000]).unwrap();
        assert_eq!(crate::modding::mod_bytes(&folder, &m, 100), without - 48 + 4000);
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn sprite_tint_example_passes_every_check() {
        let folder = std::path::Path::new(EXAMPLE);
        let s: Shaders = serde_json::from_str(r#"{"targets":{"sprites":{"fragment":"shaders/tint.glsl"}}}"#).unwrap();
        check_files(folder, "sprite-tint", Some(&s)).unwrap();
        let src = read_hook(folder, "shaders/tint.glsl", Stage::Fragment).unwrap();
        check(&src, "shaders/tint.glsl", "sprites", Stage::Fragment).unwrap();
        let (vs, fs) = sprite_program(&src, false).unwrap();
        assert!(fs.contains("    gl_FragColor = rtd6_fragment(gl_FragColor);\n}"));
        assert!(fs.contains("#line 0\n// Sprite Tint"));
        assert!(vs.contains("rtd6_uv = texcoord;"));
        assert!(!vs.contains(MARK) && !fs.contains(MARK));
    }

    #[test]
    fn spliced_program_keeps_every_stock_line_in_order() {
        let (vs, fs) = sprite_program("vec4 rtd6_fragment(vec4 stock) { return stock; }", true).unwrap();
        assert!(fs.contains("#define RTD6_ADDITIVE 1"));
        for (stock, spliced) in [(crate::render3d::sprite_vs(), &vs), (crate::render3d::sprite_fs(), &fs)] {
            let mut rest = spliced.lines();
            for line in stock.lines() { assert!(rest.any(|l| l == line), "{line:?} missing or out of order"); }
        }
    }

    #[test]
    fn the_mods_screen_tells_static_problems_before_a_match() {
        let folder = std::path::Path::new(EXAMPLE);
        let s: Shaders = serde_json::from_str(r#"{"targets":{"sprites":{"fragment":"shaders/tint.glsl"},"map":{"fragment":"shaders/tint.glsl"}}}"#).unwrap();
        assert_eq!(static_problems(folder, &s), ["map shader not used: map can't be changed by mods in this game version (its shader has no `decl` marker)"]);
        let s: Shaders = serde_json::from_str(r#"{"targets":{"sprites":{"fragment":"shaders/none.glsl"}}}"#).unwrap();
        assert_eq!(static_problems(folder, &s), ["sprites shader not used: Shader assets/shaders/none.glsl is missing"]);
    }

    #[test]
    fn other_targets_are_refused_with_the_marker_message() {
        let e = need("particles", "", Stage::Fragment, &["decl"]).unwrap_err();
        assert_eq!(e, "particles can't be changed by mods in this game version (its shader has no `decl` marker)");
        let e = need("sprites", crate::render3d::SPRITE_VS, Stage::Vertex, &["vertex_position"]).unwrap_err();
        assert!(e.contains("no `vertex_position` marker"), "{e}");
        assert_eq!(one_line("\n  ERROR: 0:3: 'x' : undeclared\nERROR: 2\n"), "ERROR: 0:3: 'x' : undeclared");
    }
}
