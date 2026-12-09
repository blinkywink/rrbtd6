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
        refused("float _ScreenTexture = 1.0; return stock;", "names starting with _");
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
