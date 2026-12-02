"""Check the game UI our Rust code addresses against an extraction: node paths, sprites, prefab
files and the component types / fields the UI tree reads.

    python -I tools/ui_refs_check.py [--data local_extracted] [--warn] [--all]
    python -I tools/ui_refs_check.py --scan          # rewrite tools/ui_refs.json from renderer/src
    python -I tools/ui_refs_check.py --write-baseline [--data DIR]

The references come from renderer/src (find / set_active / set_sprite / ... with literal or
`format!("{CONST}/...")` paths, `"<Atlas>/<Sprite>"` strings, prefab `.json` loads, uitree.rs'
component match arms and `c["field"]` reads). A packaged setup has no renderer sources, so they're
kept in tools/ui_refs.json (our own strings, no game data); tools/tests/test_ui_refs.py keeps it in
step with the code.

Against an extraction each reference is:
  ok       found as written,
  moved    found only by uitree's moved-node lookup (a name found MOVED_DEPTH levels deeper);
           printed with where it is now, so the code can be updated,
  missing  not in any prefab / sprite folder.
Known misses (nodes our code adds at run time, optional fields) are in tools/ui_refs_baseline.json;
only new ones are reported unless --all. Exit status 1 when something new is missing, unless --warn
(setup runs it that way after the UI steps, so a game update lists its breakages).
"""
import argparse
import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "renderer" / "src"
REFS = ROOT / "tools" / "ui_refs.json"
BASELINE = ROOT / "tools" / "ui_refs_baseline.json"
# The client's sim / data files aren't UI code.
SKIP_FILES = {"game.rs", "data.rs"}
# uitree::MOVED_DEPTH: how far below a node's children a moved name is looked for.
MOVED_DEPTH = 2

METHODS = ("find", "find_mut", "set_active", "set_text", "set_sprite", "set_img_gray", "set_img_color",
           "set_text_color", "rect", "clicked", "set_interactable", "hide_subtree")
CONST_RE = re.compile(r'const\s+(\w+)\s*:\s*&(?:\'static\s+)?str\s*=\s*"([^"]*)"')
ARRAY_RE = re.compile(r'const\s+(\w+)\s*:\s*\[&(?:\'static\s+)?str\s*;\s*\d+\]\s*=\s*\[(.*?)\];', re.S)
CALL_RE = re.compile(r'\.(' + "|".join(METHODS) + r')\(\s*(?:&\s*)?(?:format!\(\s*"((?:[^"\\]|\\.)*)"|"((?:[^"\\]|\\.)*)"|([A-Z][A-Z0-9_]+)\s*[,)])')
SPRITE_ARG_RE = re.compile(r'set_sprite\([^;]*?Some\(\s*"([^"]+)"\s*\)')
ATLAS_RE = re.compile(r'"([A-Z][A-Za-z0-9]+/[A-Za-z0-9_\-]+)"')
JSON_RE = re.compile(r'join\(\s*"([A-Za-z0-9_/\-]+\.json)"\s*\)')
FOR_RE = re.compile(r'for\s+(.+?)\s+in\s+(\[.*?\]|[A-Z][A-Z0-9_]+|crate::\w+::([A-Z][A-Z0-9_]+))\s*\{', re.S)
LIT_RE = re.compile(r'"([^"\s{}]+)"')
CREATED_RE = re.compile(r'\bname\s*[:=]\s*"([^"]+)"\.(?:into|to_string|to_owned)\(\)|"name"\s*:\s*"([^"]+)"')
ARM_RE = re.compile(r'^\s*"(\w+)"\s*(?:if\s+\w+\s*)?=>', re.M)
FIELD_RE = re.compile(r'c\["(\w+)"\]')


def line_of(text, pos):
    return text.count("\n", 0, pos) + 1


def scan(src=SRC):
    """Every UI reference in the Rust sources: {kind: {value: [file:line, ...]}}."""
    refs = {"paths": {}, "sprites": {}, "prefabs": {}, "components": {}, "fields": {}, "created": []}
    files = sorted(p for p in src.rglob("*.rs") if p.name not in SKIP_FILES)
    arrays = {}
    for p in files:
        for m in ARRAY_RE.finditer(p.read_text(encoding="utf-8")):
            arrays[m.group(1)] = LIT_RE.findall(m.group(2))
    created = set()

    def add(kind, value, where):
        refs[kind].setdefault(value, [])
        if where not in refs[kind][value]:
            refs[kind][value].append(where)

    for p in files:
        text = p.read_text(encoding="utf-8")
        # (Unit tests build their own trees: the code up to the file's test module.)
        text = strip_tests(text)
        rel = p.relative_to(src).as_posix()
        consts = dict(CONST_RE.findall(text))
        for m in CREATED_RE.finditer(text):
            created.add(m.group(1) or m.group(2))
        for m in CALL_RE.finditer(text):
            where = f"{rel}:{line_of(text, m.start())}"
            method, fmt, lit, const = m.groups()
            if const is not None:
                if const in consts:
                    add("paths", consts[const], where)
                continue
            if lit is not None:
                add("paths", lit, where)
                continue
            # format!: substitute this file's consts; a loop variable takes the names its `for`
            # walks (a literal array or a const array); any other placeholder ends the check there.
            path = re.sub(r"\{(\w+)\}", lambda v: consts.get(v.group(1), v.group(0)), fmt)
            holes = re.findall(r"\{(\w*)\}", path)
            if not holes:
                add("paths", path, where)
                continue
            if len(holes) == 1 and holes[0] and path.endswith("{" + holes[0] + "}"):
                head = path[:-len(holes[0]) - 2]
                names = loop_names(text, m.start(), holes[0], arrays)
                if names:
                    for n in names:
                        add("paths", head + n, where)
                    continue
            head = path.split("{", 1)[0].rsplit("/", 1)[0]
            if "/" in head:
                add("paths", head, where)
        for m in SPRITE_ARG_RE.finditer(text):
            add("sprites", m.group(1), f"{rel}:{line_of(text, m.start())}")
        for m in ATLAS_RE.finditer(text):
            add("sprites", m.group(1), f"{rel}:{line_of(text, m.start())}")
        for name, value in consts.items():
            if "SPRITE" in name or "ICON" in name:
                add("sprites", value, f"{rel}:{line_of(text, text.find(name))}")
        for m in JSON_RE.finditer(text):
            # Prefab and UI runtime exports ("MainMenuUI.json", "ui/runtime/...json"), not the
            # client's own files (settings.json, meta.json...).
            name = m.group(1)
            if name.startswith("ui/") or ("/" not in name and name[0].isupper()):
                add("prefabs", name, f"{rel}:{line_of(text, m.start())}")
        if rel == "uitree.rs":
            start = text.find("pub fn from_json")
            end = text.find("\n    pub fn common_panel", start)
            body = text[start:end]
            for m in ARM_RE.finditer(body):
                if m.group(1)[0].isupper():
                    add("components", m.group(1), f"{rel}:{line_of(text, start + m.start())}")
            for m in FIELD_RE.finditer(body):
                add("fields", m.group(1), f"{rel}:{line_of(text, start + m.start())}")
    refs["created"] = sorted(created)
    # The path sets are only worth checking when rooted (checked against the extraction's roots).
    refs["paths"] = {k: v for k, v in sorted(refs["paths"].items()) if k and not k.startswith("/")}
    for kind in ("sprites", "prefabs", "components", "fields"):
        refs[kind] = dict(sorted(refs[kind].items()))
    return refs


def strip_tests(text):
    """The source without its `#[cfg(test)] mod ... { ... }` blocks (brace-matched)."""
    out, at = [], 0
    for m in re.finditer(r"#\[cfg\(test\)\]\s*mod\s+\w+\s*\{", text):
        if m.start() < at:
            continue
        depth, i = 1, m.end()
        while i < len(text) and depth:
            depth += {"{": 1, "}": -1}.get(text[i], 0)
            i += 1
        out.append(text[at:m.start()])
        at = i
    out.append(text[at:])
    return "".join(out)


def loop_names(text, pos, var, arrays):
    """The string names a `for <.. var ..> in [...]` (or `in CONST`) shortly before `pos` walks."""
    window = text[max(0, pos - 2500):pos]
    best = None
    for m in FOR_RE.finditer(window):
        if re.search(r"\b" + re.escape(var) + r"\b", m.group(1)):
            best = m
    if best is None:
        return None
    if best.group(2).startswith("["):
        # (A tuple array: the first string of each tuple is the name.)
        body = best.group(2)
        tuples = re.findall(r"\(\s*\"([^\"]+)\"", body)
        return tuples or LIT_RE.findall(body)
    return arrays.get(best.group(3) or best.group(2))


# --- the extraction side ---------------------------------------------------------------------

class Prefab:
    def __init__(self, tree):
        self.root = tree

    @staticmethod
    def children(n):
        return n.get("children", [])

    def find(self, path, tolerant):
        n, route = self.root, []
        for part in [p for p in path.split("/") if p]:
            hit = next((c for c in self.children(n) if c.get("name") == part), None)
            if hit is not None:
                n = hit
                route.append(part)
                continue
            if not tolerant:
                return None
            found = self.deeper(n, part)
            if found is None:
                return None
            n, names = found
            route += names
        return "/".join(route)

    def deeper(self, n, name):
        level = [(c, [c.get("name")]) for c in self.children(n)]
        for _ in range(MOVED_DEPTH):
            nxt = []
            for node, names in level:
                for c in self.children(node):
                    r = names + [c.get("name")]
                    if c.get("name") == name:
                        return c, r
                    nxt.append((c, r))
            if not nxt:
                return None
            level = nxt
        return None


def load_prefabs(data):
    prefabs = {}
    for p in sorted((data / "ui" / "prefabs").glob("*.json")):
        try:
            prefabs[p.stem] = Prefab(json.loads(p.read_text(encoding="utf-8")))
        except (ValueError, UnicodeDecodeError):
            continue
    return prefabs


def sprite_index(data):
    names = set()
    for base in (data / "sprites", data / "ui"):
        if not base.is_dir():
            continue
        for d, _, files in os.walk(base):
            folder = Path(d).name
            for f in files:
                if f.endswith(".png"):
                    names.add(f[:-4])
                    names.add(f"{folder}/{f[:-4]}")
    return names


def component_facts(prefabs):
    types, fields = set(), set()

    def walk(n):
        for c in n.get("comps", []):
            types.add(c.get("type"))
            fields.update(c.keys())
        for c in n.get("children", []):
            walk(c)
    for p in prefabs.values():
        walk(p.root)
    return types, fields


def check(refs, data):
    """{kind: [(status, value, detail, where)]} for every reference that isn't plainly ok."""
    prefabs = load_prefabs(data)
    roots = {}
    for name, p in prefabs.items():
        for c in p.children(p.root):
            roots.setdefault(c.get("name"), []).append(name)
    created = set(refs.get("created", []))
    sprites = sprite_index(data)
    atlases = {d.name for d in (data / "sprites").iterdir() if d.is_dir()} if (data / "sprites").is_dir() else set()
    types, fields = component_facts(prefabs)
    out = {"paths": [], "sprites": [], "prefabs": [], "components": [], "fields": []}
    for path, where in refs["paths"].items():
        parts = [p for p in path.split("/") if p]
        owners = roots.get(parts[0]) if parts else None
        if not owners:
            continue  # relative to a node the code holds, or a tree the code builds itself
        if any(prefabs[o].find(path, False) for o in owners):
            continue
        moved = next(filter(None, (prefabs[o].find(path, True) for o in owners)), None)
        if moved:
            out["paths"].append(("moved", path, moved, where))
        elif not any(p in created for p in parts):
            out["paths"].append(("missing", path, "", where))
    for name, where in refs["sprites"].items():
        if "/" in name and name.split("/", 1)[0] not in atlases and not name.split("/", 1)[0].endswith("Atlas"):
            continue  # not an "<Atlas>/<Sprite>" name (a path, a file name)
        if name not in sprites and name.rsplit("/", 1)[-1] not in sprites:
            out["sprites"].append(("missing", name, "", where))
    for rel, where in refs["prefabs"].items():
        if not ((data / rel).exists() or (data / "ui" / "prefabs" / rel).exists() or (data / "ui" / "runtime" / rel).exists()):
            out["prefabs"].append(("missing", rel, "", where))
    for t, where in refs["components"].items():
        if t not in types:
            out["components"].append(("missing", t, "", where))
    for f, where in refs["fields"].items():
        if f not in fields:
            out["fields"].append(("missing", f, "", where))
    return out


def report(result, baseline, show_all):
    known = {(k, v) for k, vs in baseline.items() for v in vs}
    new, lines = 0, []
    for kind, rows in result.items():
        for status, value, detail, where in rows:
            if not show_all and (kind, value) in known:
                continue
            new += status == "missing" or status == "moved"
            at = ", ".join(where[:3]) + (f" (+{len(where) - 3})" if len(where) > 3 else "")
            moved = f" -> now {detail}" if status == "moved" else ""
            lines.append(f"  {status:7} {kind[:-1]:9} {value}{moved}   [{at}]")
    seen = {(k, r[1]) for k, rows in result.items() for r in rows}
    fixed = sorted(f"{k[:-1]} {v}" for k, v in known if (k, v) not in seen)
    return new, lines, fixed


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--data", default=str(ROOT / "local_extracted"))
    ap.add_argument("--scan", action="store_true", help="rewrite tools/ui_refs.json from renderer/src")
    ap.add_argument("--write-baseline", action="store_true", help="accept the current misses")
    ap.add_argument("--warn", action="store_true", help="always exit 0 (setup)")
    ap.add_argument("--all", action="store_true", help="also list baseline misses")
    a = ap.parse_args(argv)
    if a.scan:
        REFS.write_text(json.dumps(scan(), indent=1, sort_keys=True) + "\n", encoding="utf-8")
        print(f"wrote {REFS}")
        return 0
    refs = scan() if SRC.is_dir() else json.loads(REFS.read_text(encoding="utf-8"))
    data = Path(a.data)
    if not (data / "ui" / "prefabs").is_dir():
        print(f"ui_refs_check: no extraction at {data}")
        return 0 if a.warn else 1
    result = check(refs, data)
    if a.write_baseline:
        base = {k: sorted({r[1] for r in rows}) for k, rows in result.items() if rows}
        BASELINE.write_text(json.dumps(base, indent=1, sort_keys=True) + "\n", encoding="utf-8")
        print(f"wrote {BASELINE} ({sum(map(len, base.values()))} accepted)")
        return 0
    baseline = json.loads(BASELINE.read_text(encoding="utf-8")) if BASELINE.exists() else {}
    new, lines, fixed = report(result, baseline, a.all)
    total = sum(len(v) for v in refs.values() if isinstance(v, dict))
    if lines:
        print(f"UI references not found as written in {data} ({new} of {total} checked):")
        print("\n".join(lines))
    else:
        print(f"ui_refs_check: all {total} UI references found in {data}")
    if fixed:
        print(f"  ({len(fixed)} baseline entries are found now: --write-baseline drops them)")
    return 0 if a.warn or not new else 1


if __name__ == "__main__":
    sys.exit(main())
