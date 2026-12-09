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

/// The targets a manifest may name. UI has none, ever.
pub const TARGETS: &[&str] = &["sprites", "particles", "map", "post", "models"];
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
        ("particles", Stage::Fragment) => &["rtd6_fragment", "rtd6_uv", "rtd6_color", "rtd6_tint", "rtd6_world"],
        ("map", Stage::Fragment) => &["rtd6_fragment", "rtd6_uv", "rtd6_color", "rtd6_world"],
        ("post", Stage::Fragment) => &["rtd6_fragment", "rtd6_uv", "rtd6_texel"],
        ("models", Stage::Fragment) => &["rtd6_fragment", "rtd6_uv", "rtd6_color", "rtd6_normal"],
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

/// One swappable program of a target: its marked sources and what the engine adds (spec 1.3,
/// 1.4). `world`: the vertex stage writes `rtd6_world`.
pub struct Program<'a> {
    pub target: &'static str,
    pub vs: &'a str,
    pub fs: &'a str,
    /// `#define`s (RTD6_ADDITIVE, RTD6_BLEND, ...).
    pub defines: Vec<(&'static str, i32)>,
    pub world: bool,
}

/// The program's (vertex, fragment) sources with a mod's hooks. The hooks' own lines are numbered
/// from 1 (`#line 0`: in GLSL ES 1.00 the line after `#line n` is n + 1; checked on macOS), so a
/// driver's message points into the mod's file. A marker a hook needs that the program lacks makes
/// the target non-swappable (1.3), never a guessed splice.
pub fn hooked(p: &Program, fragment: &str, vertex: Option<&str>) -> Result<(String, String), String> {
    let t = p.target;
    need(t, p.vs, Stage::Vertex, &["decl", "vertex_out"])?;
    need(t, p.fs, Stage::Fragment, &["decl", "fragment_color"])?;
    if vertex.is_some() { need(t, p.vs, Stage::Vertex, &["vertex_position"])?; }
    let world = p.world;
    let vs = splice(p.vs, Stage::Vertex, |m| match m {
        Marker::Decl => {
            let mut d = String::from("varying vec2 rtd6_uv;\n");
            if world { d.push_str("varying vec3 rtd6_world;\n"); }
            if let Some(v) = vertex { d.push_str(&format!("#line 0\n{v}\n")); }
            Some(d)
        }
        // (The attribute can't be assigned: a local takes its place for the rest of main.)
        Marker::VertexPosition(var) => vertex.map(|_| format!("    vec3 rtd6_p = rtd6_vertex({var});\n#define {var} rtd6_p\n")),
        Marker::VertexOut => {
            let mut o = String::from("    rtd6_uv = texcoord;\n");
            if world { o.push_str("    rtd6_world = (Model * vec4(position, 1.0)).xyz * vec3(1.0, 1.0, -1.0);\n"); }
            Some(o)
        }
        _ => None,
    })?;
    let fs = splice(p.fs, Stage::Fragment, |m| match m {
        Marker::Decl => {
            let mut d = String::from("#define RTD6_API 1\n");
            for (k, v) in &p.defines { d.push_str(&format!("#define {k} {v}\n")); }
            d.push_str("#ifdef GL_FRAGMENT_PRECISION_HIGH\nvarying highp vec2 rtd6_uv;\n");
            if world { d.push_str("varying highp vec3 rtd6_world;\n"); }
            d.push_str("#else\nvarying mediump vec2 rtd6_uv;\n");
            if world { d.push_str("varying mediump vec3 rtd6_world;\n"); }
            d.push_str("#endif\n#define rtd6_color color\n");
            match t {
                "particles" => {
                    if !p.fs.contains("uniform lowp vec4 Tint;") { d.push_str("uniform lowp vec4 Tint;\n"); }
                    d.push_str("#define rtd6_tint Tint\n");
                }
                "post" => d.push_str("uniform vec2 rtd6_texel;\n"),
                "models" => d.push_str("#define rtd6_normal n\n"),
                _ => {}
            }
            d.push_str(&format!("#line 0\n{fragment}\n"));
            Some(d)
        }
        Marker::FragmentColor(v) => Some(format!("    {v} = rtd6_fragment({v});")),
        _ => None,
    })?;
    Ok((vs, fs))
}

/// The `sprites` program with a fragment hook (tests and the example's check).
pub fn sprite_program(hook: &str, additive: bool) -> Result<(String, String), String> {
    use crate::render3d::{SPRITE_FS, SPRITE_VS};
    hooked(&Program { target: "sprites", vs: SPRITE_VS, fs: SPRITE_FS, defines: vec![("RTD6_ADDITIVE", additive as i32)], world: true }, hook, None)
}

/// A driver error as the one-line reason of 2.3 (the whole log goes to stderr).
fn driver_reason(rel: &str, e: &macroquad::miniquad::ShaderError) -> String {
    eprintln!("Mod shader {rel}: graphics driver: {e:?}");
    let text = match e {
        macroquad::miniquad::ShaderError::CompilationError { error_message, .. } | macroquad::miniquad::ShaderError::LinkError(error_message) => error_message.clone(),
        other => format!("{other:?}"),
    };
    let line = one_line(&text);
    format!("graphics driver: {}", if line.is_empty() { "compile failed without a message".into() } else { line })
}

/// A hook's files read and checked (2.2): (fragment source, vertex source).
fn sources(folder: &std::path::Path, target: &str, hooks: &Hooks) -> Result<(String, Option<String>), String> {
    if unsafe { macroquad::prelude::get_internal_gl() }.quad_context.info().backend != macroquad::miniquad::Backend::OpenGl {
        return Err("mod shaders need the OpenGL backend".into());
    }
    let f = read_hook(folder, &hooks.fragment, Stage::Fragment)?;
    check(&f, &hooks.fragment, target, Stage::Fragment)?;
    let v = match &hooks.vertex {
        Some(rel) => { let v = read_hook(folder, rel, Stage::Vertex)?; check(&v, rel, target, Stage::Vertex)?; Some(v) }
        None => None,
    };
    Ok((f, v))
}

/// A material for program `p` with the mod's hooks.
fn material(p: &Program, rel: &str, f: &str, v: Option<&str>, params: macroquad::material::MaterialParams) -> Result<macroquad::material::Material, String> {
    let (vs, fs) = hooked(p, f, v)?;
    macroquad::material::load_material(macroquad::prelude::ShaderSource::Glsl { vertex: &vs, fragment: &fs }, params).map_err(|e| match e {
        macroquad::Error::ShaderError(se) => driver_reason(rel, &se),
        other => format!("graphics driver: {other:?}"),
    })
}

/// A raw miniquad shader for program `p` with the mod's hooks (static map, instanced models):
/// the caller makes its pipelines.
pub fn raw_shader(p: &Program, rel: &str, f: &str, v: Option<&str>, meta: macroquad::miniquad::ShaderMeta) -> Result<macroquad::miniquad::ShaderId, String> {
    let (vs, fs) = hooked(p, f, v)?;
    let ctx = unsafe { macroquad::prelude::get_internal_gl() }.quad_context;
    ctx.new_shader(macroquad::miniquad::ShaderSource::Glsl { vertex: &vs, fragment: &fs }, meta).map_err(|e| driver_reason(rel, &e))
}

/// The `sprites` override of one mod: [alpha, additive].
fn build_sprites(folder: &std::path::Path, hooks: &Hooks) -> Result<[macroquad::material::Material; 2], String> {
    use crate::render3d::{SPRITE_FS, SPRITE_VS};
    let (f, v) = sources(folder, "sprites", hooks)?;
    let mat = |additive: bool| {
        let p = Program { target: "sprites", vs: SPRITE_VS, fs: SPRITE_FS, defines: vec![("RTD6_ADDITIVE", additive as i32)], world: true };
        material(&p, &hooks.fragment, &f, v.as_deref(), crate::render3d::sprite_params(additive))
    };
    Ok([mat(false)?, mat(true)?])
}

/// A one-line reason: control characters removed, at most 200 characters.
fn one_line(s: &str) -> String {
    let line = s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let clean: String = line.chars().filter(|c| !c.is_control()).collect();
    if clean.chars().count() > 200 { clean.chars().take(199).chain(std::iter::once('…')).collect() } else { clean }
}

/// One mod's checked hook for a target.
#[derive(Clone)]
struct Hooked { name: String, id: String, rel: String, f: String, v: Option<String> }

#[derive(Default)]
struct Registry {
    /// The match's hooks this was built for (`Game::mod_shaders`, compared by pointer).
    key: Option<std::sync::Arc<Vec<Decl>>>,
    /// Bumped on every rebuild: raw-pipeline users (static map, instanced models) rebuild theirs.
    generation: u64,
    hooks: BTreeMap<&'static str, Hooked>,
    sprites: Option<[macroquad::material::Material; 2]>,
    /// (RTD6_BLEND, add colour, mesh part).
    particles: HashMap<(u8, bool, bool), macroquad::material::Material>,
    map: Option<macroquad::material::Material>,
    post: Option<macroquad::material::Material>,
    /// Per cull: Nothing, Front, Back (anim::Shaders' order).
    models: Option<[macroquad::material::Material; 3]>,
}
thread_local! {
    /// On only inside a match's world pass with an override built (`begin_world`).
    static ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Targets (TARGETS bits) whose override drew since `take_drew`.
    static DREW: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    /// A new match's overrides were built since `take_loaded`.
    static LOADED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static REG: std::cell::RefCell<Registry> = std::cell::RefCell::new(Registry::default());
}
/// Shader problems by mod id, kept until the next match load (the Mods screen shows them).
static PROBLEMS: std::sync::Mutex<BTreeMap<String, Vec<String>>> = std::sync::Mutex::new(BTreeMap::new());

/// This mod's shader problems from the last match load ("<target> shader not used: <reason>").
pub fn problems(id: &str) -> Vec<String> {
    PROBLEMS.lock().map(|p| p.get(id).cloned().unwrap_or_default()).unwrap_or_default()
}

/// What can be told without a GPU, for the Mods screen before any match: the markers a target
/// lacks and the source rules (2.2), in the same wording as a match load.
pub fn static_problems(folder: &std::path::Path, s: &Shaders) -> Vec<String> {
    s.targets.iter().filter_map(|(target, hooks)| {
        let r = programs_of(target).into_iter().try_for_each(|p| {
            need(target, &p.vs, Stage::Vertex, &["decl", "vertex_out"])?;
            need(target, &p.fs, Stage::Fragment, &["decl", "fragment_color"])?;
            if hooks.vertex.is_some() { need(target, &p.vs, Stage::Vertex, &["vertex_position"])?; }
            Ok::<_, String>(())
        }).and_then(|_| {
            let f = read_hook(folder, &hooks.fragment, Stage::Fragment)?;
            check(&f, &hooks.fragment, target, Stage::Fragment)?;
            if let Some(rel) = &hooks.vertex { check(&read_hook(folder, rel, Stage::Vertex)?, rel, target, Stage::Vertex)?; }
            Ok(())
        });
        r.err().map(|e| format!("{target} shader not used: {}", one_line(&e)))
    }).collect()
}

/// An owned program description (the marked sources of every program of a target's role).
pub struct ProgramSrc { pub vs: String, pub fs: String }
/// Every program a target's role draws with (spec 1.1 "a target is a role").
pub fn programs_of(target: &str) -> Vec<ProgramSrc> {
    use crate::render3d::{SPRITE_FS, SPRITE_VS};
    let p = |vs: &str, fs: &str| ProgramSrc { vs: vs.into(), fs: fs.into() };
    match target {
        "sprites" | "map" | "post" => vec![p(SPRITE_VS, SPRITE_FS)],
        "particles" => vec![p(crate::particles::PART_VS, crate::particles::PART_FS), p(crate::particles::PART_VS, crate::particles::PART_ADD_FS)],
        "models" => vec![p(crate::anim::TOON_VS, crate::anim::TOON_FS), p(&crate::instanced::body_vs(), crate::anim::TOON_FS)],
        _ => Vec::new(),
    }
}

fn bit(target: &str) -> u8 { 1 << TARGETS.iter().position(|t| *t == target).unwrap_or(7) }

/// Builds one target's overrides for one mod into `r` (all programs of the role, or none).
fn build(r: &mut Registry, target: &'static str, folder: &std::path::Path, h: &Hooks, name: &str, id: &str) -> Result<(), String> {
    use crate::render3d::{SPRITE_FS, SPRITE_VS};
    let (f, v) = sources(folder, target, h)?;
    let (rel, vv) = (h.fragment.as_str(), v.as_deref());
    match target {
        "sprites" => r.sprites = Some(build_sprites(folder, h)?),
        "particles" => {
            let mut m = HashMap::new();
            for blend in 0..3u8 {
                for (add, mesh) in [(false, false), (true, false), (false, true)] {
                    if mesh && blend != 0 { continue; }
                    let fs = if add { crate::particles::PART_ADD_FS } else { crate::particles::PART_FS };
                    let p = Program { target, vs: crate::particles::PART_VS, fs, world: true,
                        defines: vec![("RTD6_BLEND", blend as i32), ("RTD6_PARTICLE_ADD", add as i32), ("RTD6_PARTICLE_MESH", mesh as i32)] };
                    m.insert((blend, add, mesh), material(&p, rel, &f, vv, crate::particles::material_params(blend, mesh))?);
                }
            }
            r.particles = m;
        }
        "map" => {
            let p = Program { target, vs: SPRITE_VS, fs: SPRITE_FS, defines: Vec::new(), world: true };
            let m = material(&p, rel, &f, vv, crate::render3d::opaque_params())?;
            // (The cached static map draws with a raw pipeline: its shader must compile too.)
            let s = raw_shader(&p, rel, &f, vv, crate::static_map::meta())?;
            unsafe { macroquad::prelude::get_internal_gl() }.quad_context.delete_shader(s);
            r.map = Some(m);
        }
        "post" => {
            let p = Program { target, vs: SPRITE_VS, fs: SPRITE_FS, defines: Vec::new(), world: true };
            let params = macroquad::material::MaterialParams {
                uniforms: vec![macroquad::miniquad::UniformDesc::new("rtd6_texel", macroquad::miniquad::UniformType::Float2)],
                ..Default::default()
            };
            r.post = Some(material(&p, rel, &f, vv, params)?);
        }
        "models" => {
            let p = Program { target, vs: crate::anim::TOON_VS, fs: crate::anim::TOON_FS, defines: Vec::new(), world: false };
            let mats = [0, 1, 2].map(|c| material(&p, rel, &f, vv, crate::anim::unlit_params(c)));
            let [a, b, c] = mats;
            let models = [a?, b?, c?];
            let body = crate::instanced::body_vs();
            let p = Program { target, vs: &body, fs: crate::anim::TOON_FS, defines: Vec::new(), world: false };
            let s = raw_shader(&p, rel, &f, vv, crate::instanced::meta())?;
            unsafe { macroquad::prelude::get_internal_gl() }.quad_context.delete_shader(s);
            r.models = Some(models);
        }
        _ => return Err(format!("{target} can't be changed by mods in this game version")),
    }
    r.hooks.insert(target, Hooked { name: name.into(), id: id.into(), rel: rel.into(), f, v });
    Ok(())
}

/// Builds the overrides when the match changed (spec 6.1: at match load; menu worlds never call
/// this, and `end_world` turns overrides off after each world pass). Nothing is built in Safe
/// Mode, with the global switch off, or for a mod whose shaders the player turned off (spec 5,
/// opt-out). Failures fall back to the stock shader for that target with a message and a
/// toast (2.3); nothing here can stop the match.
fn sync(decls: &std::sync::Arc<Vec<Decl>>, root: &std::path::Path) {
    use crate::shader_guard as guard;
    REG.with(|r| {
        let mut r = r.borrow_mut();
        if r.key.as_ref().is_some_and(|k| std::sync::Arc::ptr_eq(k, decls)) { return; }
        let was_empty = r.key.as_ref().is_none_or(|k| k.is_empty());
        let generation = r.generation + 1;
        *r = Registry { key: Some(decls.clone()), generation, ..Default::default() };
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
            if !guard::mod_on(&settings, &d.owner) { continue; }
            let folder = crate::modding::directory(root).join(&d.owner);
            for (target, hooks) in &d.targets {
                let Some(&t) = TARGETS.iter().find(|t| **t == target.as_str()) else { continue };
                let result = if let Some(first) = owner.get(t) {
                    Err(format!("{first} already changes it (one mod per target, in load order)"))
                } else {
                    build(&mut r, t, &folder, hooks, &d.name, &d.owner)
                };
                owner.entry(t).or_insert(&d.name);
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
/// the stall dialog turned them off for this run). Returns whether a `post` override is on (the
/// world pass then renders offscreen for it).
pub fn begin_world(decls: &std::sync::Arc<Vec<Decl>>, root: &std::path::Path) -> bool {
    sync(decls, root);
    let on = !crate::shader_guard::session_off() && REG.with(|r| !r.borrow().hooks.is_empty());
    ON.set(on);
    on && REG.with(|r| r.borrow().post.is_some())
}
/// End of the world pass: everything after (overlay, HUD, menus) draws stock.
pub fn end_world() { ON.set(false); }
/// Once a frame: the overrides that drew since the last call, as (name, id, target).
pub fn take_drew() -> Vec<(String, String, String)> {
    let bits = DREW.replace(0);
    if bits == 0 { return Vec::new(); }
    REG.with(|r| r.borrow().hooks.iter().filter(|(t, _)| bits & bit(t) != 0).map(|(t, h)| (h.name.clone(), h.id.clone(), t.to_string())).collect())
}
/// Whether a new match's overrides were built since the last call (the stall detector's warm-up).
pub fn take_loaded() -> bool { LOADED.replace(false) }

fn drew(target: &str) { DREW.set(DREW.get() | bit(target)); }

/// The `sprites` override to draw with, while one is on.
#[inline]
pub fn sprite_override(additive: bool) -> Option<macroquad::material::Material> {
    if !ON.get() { return None; }
    let m = REG.with(|r| r.borrow().sprites.as_ref().map(|m| m[additive as usize].clone()));
    if m.is_some() { drew("sprites"); }
    m
}
/// The `particles` override: `blend` 0 alpha / 1 add / 2 premultiplied.
#[inline]
pub fn particle_override(blend: u8, add: bool, mesh: bool) -> Option<macroquad::material::Material> {
    if !ON.get() { return None; }
    let m = REG.with(|r| r.borrow().particles.get(&(blend, add, mesh)).cloned());
    if m.is_some() { drew("particles"); }
    m
}
/// The `map` override for opaque map parts (streamed path).
#[inline]
pub fn map_override() -> Option<macroquad::material::Material> {
    if !ON.get() { return None; }
    let m = REG.with(|r| r.borrow().map.clone());
    if m.is_some() { drew("map"); }
    m
}
/// The `models` override for a cull (0 none, 1 front, 2 back).
#[inline]
pub fn model_override(cull: usize) -> Option<macroquad::material::Material> {
    if !ON.get() { return None; }
    let m = REG.with(|r| r.borrow().models.as_ref().map(|m| m[cull].clone()));
    if m.is_some() { drew("models"); }
    m
}
/// For raw pipelines (static map: "map"; instanced models: "models"): the registry generation and
/// the hooked sources of `vs` / `fs` while the target's override is on.
pub fn raw_override(target: &'static str, vs: &str, fs: &str) -> Option<(u64, Result<(String, String), String>)> {
    if !ON.get() { return None; }
    REG.with(|r| {
        let r = r.borrow();
        let h = r.hooks.get(target)?;
        let world = target != "models";
        let p = Program { target, vs, fs, defines: Vec::new(), world };
        Some((r.generation, hooked(&p, &h.f, h.v.as_deref())))
    })
}
/// The registry generation while `target` is on (raw users rebuild when it changes).
pub fn raw_generation(target: &'static str) -> Option<u64> {
    if !ON.get() { return None; }
    REG.with(|r| { let r = r.borrow(); r.hooks.contains_key(target).then_some(r.generation) })
}
pub fn mark_drew(target: &'static str) { drew(target); }

/// `post`: draws the offscreen world view `tex` to the screen through the mod's hook (after the
/// world pass, before the overlay and the HUD). False if there is none (the caller blits stock).
pub fn draw_post(tex: &macroquad::texture::Texture2D, w: f32, h: f32) -> bool {
    use macroquad::prelude::*;
    if crate::shader_guard::session_off() { return false; }
    let Some(m) = REG.with(|r| r.borrow().post.clone()) else { return false };
    m.set_uniform("rtd6_texel", vec2(1.0 / tex.width().max(1.0), 1.0 / tex.height().max(1.0)));
    gl_use_material(&m);
    draw_texture_ex(tex, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), flip_y: true, ..Default::default() });
    gl_use_default_material();
    drew("post");
    true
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
        assert_eq!(markers(SPRITE_VS, Stage::Vertex).unwrap(), [Marker::Decl, Marker::VertexPosition("position".into()), Marker::VertexOut]);
        assert_eq!(markers(SPRITE_FS, Stage::Fragment).unwrap(), [Marker::Decl, Marker::FragmentColor("gl_FragColor".into())]);
    }

    /// The other programs exactly as they were before markers (at ad97ff64).
    const OLD_PART_VS: &str = "#version 100\nattribute vec3 position;\nattribute vec2 texcoord;\nattribute vec4 color0;\nvarying lowp vec2 uv;\nvarying lowp vec4 color;\nuniform mat4 Model;\nuniform mat4 Projection;\nvoid main() {\n    gl_Position = Projection * Model * vec4(position, 1);\n    color = color0 / 255.0;\n    uv = texcoord;\n}";
    const OLD_PART_FS: &str = "#version 100\nprecision mediump float;\nvarying lowp vec4 color;\nvarying lowp vec2 uv;\nuniform sampler2D Texture;\nvoid main() {\n    gl_FragColor = texture2D(Texture, uv) * color;\n}";
    const OLD_PART_ADD_FS: &str = "#version 100\nprecision mediump float;\nvarying lowp vec4 color;\nvarying lowp vec2 uv;\nuniform sampler2D Texture;\nuniform lowp vec4 Tint;\nvoid main() {\n    lowp vec4 t = texture2D(Texture, uv) * Tint;\n    gl_FragColor = vec4(min(t.rgb + color.rgb, vec3(1.0)), t.a * color.a);\n}";
    const OLD_TOON_VS: &str = "#version 100\nattribute vec3 position;\nattribute vec2 texcoord;\nattribute vec4 color0;\nattribute vec4 normal;\nvarying lowp vec2 uv;\nvarying lowp vec4 color;\nvarying mediump vec3 n;\nuniform mat4 Model;\nuniform mat4 Projection;\nvoid main() {\n    gl_Position = Projection * Model * vec4(position, 1);\n    color = color0 / 255.0;\n    uv = texcoord;\n    n = normal.xyz;\n}";
    const OLD_TOON_FS: &str = "#version 100\nprecision mediump float;\nvarying lowp vec2 uv;\nvarying lowp vec4 color;\nvarying mediump vec3 n;\nuniform sampler2D Texture;\nvoid main() {\n    gl_FragColor = vec4(texture2D(Texture, uv).rgb * color.rgb, 1.0);\n}";
    const OLD_BODY_VS: &str = "\nattribute vec3 position;\nattribute vec2 texcoord;\nattribute vec4 color0;\nattribute vec4 normal;\nvarying lowp vec2 uv;\nvarying lowp vec4 color;\nvarying mediump vec3 n;\nuniform mat4 Model;\nuniform mat4 Projection;\nvoid main() {\n    gl_Position = Projection * Model * vec4(place(position), 1);\n    color = color0 / 255.0;\n    uv = texcoord;\n    n = normal.xyz;\n}";
    const OLD_PLACE: &str = "\nattribute vec4 inst;\nvec3 turn(vec3 g) {\n    float s = sin(inst.w);\n    float c = cos(inst.w);\n    return vec3(g.x * c - g.z * s, g.y, g.x * s + g.z * c);\n}\nvec3 place(vec3 g) { return turn(g) + vec3(inst.x, inst.y, -inst.z); }\n";

    #[test]
    fn every_swappable_program_is_byte_identical_without_hooks() {
        use crate::particles::{PART_ADD_FS, PART_FS, PART_VS};
        assert_eq!(stock(PART_VS, Stage::Vertex), OLD_PART_VS);
        assert_eq!(stock(PART_FS, Stage::Fragment), OLD_PART_FS);
        assert_eq!(stock(PART_ADD_FS, Stage::Fragment), OLD_PART_ADD_FS);
        assert_eq!((crate::particles::stock_vs(), crate::particles::stock_fs(), crate::particles::stock_add_fs()), (OLD_PART_VS, OLD_PART_FS, OLD_PART_ADD_FS));
        assert_eq!(crate::anim::toon_vs(), OLD_TOON_VS);
        assert_eq!(crate::anim::toon_fs(), OLD_TOON_FS);
        assert_eq!(stock(&crate::instanced::body_vs(), Stage::Vertex), format!("#version 100\n{OLD_PLACE}{OLD_BODY_VS}"));
    }

    /// Every program of every target's role has the markers its hooks need (spec 1.3: a build
    /// without them fails here, not at a player's runtime).
    #[test]
    fn every_target_has_its_markers() {
        for t in TARGETS {
            let progs = programs_of(t);
            assert!(!progs.is_empty(), "{t}");
            for p in progs {
                need(t, &p.vs, Stage::Vertex, &["decl", "vertex_out"]).unwrap();
                need(t, &p.fs, Stage::Fragment, &["decl", "fragment_color"]).unwrap();
                if VERTEX_TARGETS.contains(t) { need(t, &p.vs, Stage::Vertex, &["vertex_position"]).unwrap(); }
            }
        }
    }

    #[test]
    fn hooks_splice_into_every_target() {
        let f = "vec4 rtd6_fragment(vec4 stock) { return stock; }";
        let v = "vec3 rtd6_vertex(vec3 p) { return p + vec3(0.0, 1.0, 0.0); }";
        for t in TARGETS {
            for p in programs_of(t) {
                let world = *t != "models";
                let prog = Program { target: t, vs: &p.vs, fs: &p.fs, defines: vec![("RTD6_BLEND", 1)], world };
                let (vs, fs) = hooked(&prog, f, VERTEX_TARGETS.contains(t).then_some(v)).unwrap();
                assert!(fs.contains("gl_FragColor = rtd6_fragment(gl_FragColor);") && fs.contains("#define RTD6_BLEND 1"), "{t}");
                assert!(vs.contains("rtd6_uv = texcoord;"), "{t}");
                assert_eq!(vs.contains("rtd6_world ="), world, "{t}");
                if VERTEX_TARGETS.contains(t) {
                    assert!(vs.contains("vec3 rtd6_p = rtd6_vertex(position);\n#define position rtd6_p\n") && vs.contains("vec3 rtd6_vertex(vec3 p)"), "{t}");
                }
                // Stock lines stay, in order.
                let (sv, sf) = (stock(&p.vs, Stage::Vertex), stock(&p.fs, Stage::Fragment));
                for (stock, spliced) in [(&sv, &vs), (&sf, &fs)] {
                    let mut rest = spliced.lines();
                    for line in stock.lines() { assert!(rest.any(|l| l == line), "{t}: {line:?}"); }
                }
            }
        }
        // A target whose program lacks a marker is refused, never guessed.
        let bare = Program { target: "map", vs: crate::render3d::sprite_vs(), fs: crate::render3d::SPRITE_FS, defines: Vec::new(), world: true };
        assert!(hooked(&bare, f, None).unwrap_err().contains("its shader has no `decl` marker"));
        let p = Program { target: "models", vs: crate::anim::TOON_VS, fs: crate::anim::TOON_FS, defines: Vec::new(), world: false };
        assert!(hooked(&p, f, Some(v)).unwrap_err().contains("no `vertex_position` marker"));
        // Each target's names.
        assert!(check("vec4 rtd6_fragment(vec4 stock) { return stock * rtd6_tint; }", "a.glsl", "particles", Stage::Fragment).is_ok());
        assert!(check("vec4 rtd6_fragment(vec4 stock) { return stock * rtd6_tint; }", "a.glsl", "map", Stage::Fragment).unwrap_err().contains("not available to map"));
        assert!(check("vec4 rtd6_fragment(vec4 stock) { return texture2D(Texture, rtd6_uv + rtd6_texel); }", "a.glsl", "post", Stage::Fragment).is_ok());
        assert!(check("vec4 rtd6_fragment(vec4 stock) { return stock * rtd6_normal.y; }", "a.glsl", "models", Stage::Fragment).is_ok());
        assert!(check(v, "v.glsl", "sprites", Stage::Vertex).is_ok());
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
        assert!(check("vec4 rtd6_fragment(vec4 stock) { return stock * rtd6_uv.x; }", "s/t.glsl", "post", Stage::Fragment).is_ok());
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

    /// tools/mod_examples/world-look: every world target, a vertex hook; all pass and splice.
    #[test]
    fn world_look_example_passes_every_check() {
        let folder = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/world-look"));
        let s: Shaders = serde_json::from_str(r#"{"targets":{"map":{"fragment":"shaders/dusk.glsl"},"models":{"fragment":"shaders/dusk.glsl"},
            "particles":{"fragment":"shaders/embers.glsl","vertex":"shaders/sway.glsl"},"post":{"fragment":"shaders/vignette.glsl"}}}"#).unwrap();
        validate(Some(&s), 2).unwrap();
        check_files(folder, "world-look", Some(&s)).unwrap();
        assert_eq!(static_problems(folder, &s), Vec::<String>::new());
        let f = read_hook(folder, "shaders/embers.glsl", Stage::Fragment).unwrap();
        let v = read_hook(folder, "shaders/sway.glsl", Stage::Vertex).unwrap();
        let p = Program { target: "particles", vs: crate::particles::PART_VS, fs: crate::particles::PART_FS, defines: vec![("RTD6_BLEND", 1)], world: true };
        let (vs, fs) = hooked(&p, &f, Some(&v)).unwrap();
        assert!(fs.contains("#define RTD6_BLEND 1") && vs.contains("vec3 rtd6_vertex(vec3 p)"));
    }

    #[test]
    fn the_mods_screen_tells_static_problems_before_a_match() {
        let folder = std::path::Path::new(EXAMPLE);
        let s: Shaders = serde_json::from_str(r#"{"targets":{"sprites":{"fragment":"shaders/tint.glsl"},"map":{"fragment":"shaders/tint.glsl"},"post":{"fragment":"shaders/tint.glsl"}}}"#).unwrap();
        assert_eq!(static_problems(folder, &s), ["post shader not used: shaders/tint.glsl:6: `rtd6_world` is not available to post hooks in this game version"]);
        let s: Shaders = serde_json::from_str(r#"{"targets":{"sprites":{"fragment":"shaders/none.glsl"}}}"#).unwrap();
        assert_eq!(static_problems(folder, &s), ["sprites shader not used: Shader assets/shaders/none.glsl is missing"]);
    }

    #[test]
    fn other_targets_are_refused_with_the_marker_message() {
        let e = need("particles", "", Stage::Fragment, &["decl"]).unwrap_err();
        assert_eq!(e, "particles can't be changed by mods in this game version (its shader has no `decl` marker)");
        let e = need("models", crate::anim::TOON_VS, Stage::Vertex, &["vertex_position"]).unwrap_err();
        assert!(e.contains("no `vertex_position` marker"), "{e}");
        assert_eq!(one_line("\n  ERROR: 0:3: 'x' : undeclared\nERROR: 2\n"), "ERROR: 0:3: 'x' : undeclared");
    }
}
