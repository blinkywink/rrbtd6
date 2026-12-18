"""The public API of the Rust mod SDK (tools/modsdk-rs/src/lib.rs), read from its source.

Feeds the docs' "Rust SDK reference" page (website/build_docs.py) and the check that every SDK function has
a doc comment and appears in a compiled docs sample (tools/tests/test_sdk_reference.py). A line reader, not a
Rust parser: it knows the shapes lib.rs uses (one item per line, `pub mod x {`, `impl T {`, the `numbers!`
lists) and skips private modules, `#[cfg(test)]` code, `pub(crate)` items and the host's `extern "C"`
exports. The generated modules (`cmd`, `helpers`, `fields`) are listed on the field reference page instead.
"""
import os
import re

LIB_RS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "modsdk-rs", "src", "lib.rs")

# Strings, byte strings, raw strings and char literals, so their braces don't count (lifetimes like `'a`
# don't match: a char literal is one character, or an escape, between quotes).
LITERAL = re.compile(r'r(#*)"[\s\S]*?"\1|b?"(?:\\.|[^"\\])*"|b?\'(?:\\.|[^\'\\])\'')


def _code(line):
    """The line without literals and its `//` comment (doc comments included)."""
    line = LITERAL.sub('""', line)
    at = line.find("//")
    return line if at < 0 else line[:at]


def _matching(text, at):
    """The index just past the bracket that closes the one at `at`."""
    pairs = {"(": ")", "[": "]", "<": ">"}
    stack = []
    for i in range(at, len(text)):
        c = text[i]
        if c in pairs and not (c == "<" and text[i - 1:i + 1] == "->"):
            stack.append(pairs[c])
        elif stack and c == stack[-1] and not (c == ">" and text[i - 1] == "-"):
            stack.pop()
            if not stack:
                return i + 1
    return len(text)


def _fn_sig(code):
    """`pub fn name<..>(..) -> T` of a function line, up to its body."""
    m = re.match(r"\s*pub (?:const )?fn (\w+)", code)
    at = m.end()
    if at < len(code) and code[at] == "<":
        at = _matching(code, at)
    end = _matching(code, code.index("(", at))
    tail, depth, cut = code[end:], 0, None
    for i, c in enumerate(tail):
        if c in "([<" and tail[i - 1:i + 1] != "->":
            depth += 1
        elif c in ")]>" and tail[i - 1:i + 1] != "->":
            depth -= 1
        elif depth == 0 and (c in "{;" or tail.startswith("where ", i)):
            cut = i
            break
    ret = tail[:cut].strip()
    sig = code[code.index("fn ", m.start()):end].replace("mut self", "self") + (" " + ret if ret else "")
    return re.sub(r"\s+", " ", sig).strip()


def items(path=LIB_RS):
    """Every public SDK item: dicts with `module` (e.g. "present::frame", "" for the crate root), `owner`
    (the type of a method, else ""), `kind` ("fn", "method", "const", "struct", "type", "macro", "mod"),
    `name`, `sig` (functions), `doc` (its doc comment, joined) and `line`."""
    with open(path, encoding="utf-8") as f:
        src = f.read().split("\n")
    out = []
    # Scopes: (kind, name, public); kinds "mod", "impl", "skip" (private or test code) and "other".
    stack = [("mod", "", True)]
    doc, attrs, numbers = [], [], None

    def module():
        return "::".join(n for k, n, _ in stack if k == "mod" and n)

    def visible():
        return all(pub for _, _, pub in stack) and not any(k == "skip" for k, _, _ in stack)

    for no, line in enumerate(src, 1):
        t = line.strip()
        if numbers is not None:  # inside `numbers!(`: `/// doc` then `name = FIELD,` per item
            if t.startswith("///"):
                doc.append(t[3:].strip())
            else:
                m = re.match(r"(\w+)\s*=", t)
                if m and visible():
                    out.append({"module": module(), "owner": "", "kind": "fn", "name": m.group(1),
                                "sig": f"fn {m.group(1)}() -> f64", "doc": " ".join(doc), "line": no})
                doc = []
                if ");" in t:
                    numbers = None
                    t = t[t.index(");") + 2:]
                else:
                    continue
        if t.startswith("///"):
            doc.append(t[3:].strip())
            continue
        if t.startswith("#["):
            attrs.append(t)
            if t.endswith("]"):
                continue
        code = _code(line)
        top = stack[-1][0]
        new = "other"
        if top in ("mod", "impl") and visible():
            m = re.match(r"\s*pub (?:const )?fn (\w+)", code)
            if m and 'extern "C"' not in line:
                out.append({"module": module(), "owner": stack[-1][1] if top == "impl" else "",
                            "kind": "method" if top == "impl" else "fn", "name": m.group(1), "sig": _fn_sig(code),
                            "doc": " ".join(doc), "line": no})
            m = re.match(r"\s*pub (const|struct|type|enum) (\w+)", code)
            if m and top == "mod":
                out.append({"module": module(), "owner": "", "kind": m.group(1), "name": m.group(2), "sig": "",
                            "doc": " ".join(doc), "line": no})
            m = re.match(r"\s*macro_rules! (\w+)", code)
            if m and any("macro_export" in a for a in attrs):
                out.append({"module": "", "owner": "", "kind": "macro", "name": m.group(1) + "!", "sig": "",
                            "doc": " ".join(doc), "line": no})
        m = re.match(r"\s*(pub )?mod (\w+)\s*\{", code)
        if m:
            test = any("cfg(test" in a or "cfg(all(test" in a for a in attrs)
            if m.group(1) and top == "mod" and visible() and not test:
                out.append({"module": module(), "owner": "", "kind": "mod", "name": m.group(2), "sig": "",
                            "doc": " ".join(doc), "line": no})
            new = ("skip" if test else "mod", m.group(2), bool(m.group(1)))
        else:
            m = re.match(r"\s*impl\b(?:<[^>]*>)?\s+(?:[\w:]+(?:<[^>]*>)?\s+for\s+)?(\w+)", code)
            if m and "{" in code:
                new = ("impl", m.group(1), " for " not in code)
            elif "{" in code:
                new = ("other", "", True)
        if "numbers!(" in code:
            numbers = []
            rest = code[code.index("numbers!(") + 9:]
            if ");" in rest:
                numbers = None
        first = True
        for c in code:
            if c == "{":
                stack.append(new if first else ("other", "", True))
                first = False
            elif c == "}" and len(stack) > 1:
                stack.pop()
        doc, attrs = [], []
    return out


def qualified(it):
    """`present::frame::dt`, `entity::Query::circle`, `log`."""
    parts = [p for p in (it["module"], it["owner"], it["name"]) if p]
    return "::".join(parts)


# A method counts as shown in a sample that also names its type, or one of these ways in (`Value` is the
# closure argument of `cmd::ui`, `Prop` what `frame::prop` returns, `Text` what `text::<N>` makes).
ENTRY = {"Value": r"cmd::ui\(|\.value\(|\.map\(\"", "Prop": r"\bprop\(", "Text": r"\btext::<"}


def shown(it, samples):
    """Whether a Rust sample calls the SDK function or method `it`."""
    n = re.escape(it["name"].rstrip("!"))
    if it["kind"] == "macro":
        pat = [rf"\b{n}!"]
    elif it["kind"] == "method":
        t = re.escape(it["owner"])
        way = rf"\b{t}\b" + (f"|{ENTRY[it['owner']]}" if it["owner"] in ENTRY else "")
        return any(re.search(rf"\b{t}::{n}\b", s) or (re.search(rf"\.{n}\s*(?:::<[^>]*>)?\(", s) and re.search(way, s))
                   for s in samples)
    else:
        last = it["module"].split("::")[-1]
        if last:
            pat = [rf"\b{re.escape(last)}::{n}\b"]
            imported = rf"use [\w:]*\b{re.escape(last)}::(?:\*|\{{[^}}]*\b{n}\b)"
        else:
            pat = [rf"rtd6_mod::{n}\b"]
            imported = rf"use rtd6_mod::(?:\*|\{{[^}}]*\b{n}\b)"
        call = rf"(?<![\w.:]){n}\s*(?:::<[^>]*>)?\("
        return any(re.search(p, s) for p in pat for s in samples) or \
            any(re.search(imported, s) and re.search(call, s) for s in samples)
    return any(re.search(p, s) for p in pat for s in samples)
