"""Update day, the game-code side: which game methods our sim cites changed in a new BTD6 version.

    python -I tools/update/code_snapshot.py snapshot GAME [NAME]   -> research/dumps/update/code-NAME.json
    python -I tools/update/code_snapshot.py diff OLD_NAME NEW_NAME [--all]
    (snapshot of a kept old build: snapshot GAME NAME --dll OLD_GameAssembly.dll --methods ITS_methods.jsonl)

snapshot: every game method cited in our code ("Type.Method ... @0x..." comments in renderer/src,
coop/src, engine/src and tools/assets) is found by name in the installed game (il2cpp_meta.py's
method list, every assembly), disassembled up to its padding and normalised so that what moves
between builds without changing the logic doesn't count: absolute and RIP-relative addresses
become placeholders, calls become the called method's name (or "?" when it isn't a named method),
jumps inside the method become offsets from its start. NAME defaults to the game's version
(local_extracted/game_version.json). Take one on each version, before Steam updates the game:
Steam keeps no old build, so the previous version's snapshot is the only "before".

diff: per cited method, compared without registers and field offsets (both move with unrelated
edits): GONE, CALLS (it calls other methods now: logic changed), SHAPE (instructions differ,
similarity < 0.97), NEW; MINOR / SAME are hidden unless --all. Each with the source lines that
cite it, so an update day starts from the list of code to re-read.
Reads local files only; snapshots name game code, so they stay in research/dumps (git-ignored).
"""
import collections
import hashlib
import json
import os
import re
import subprocess
import sys

import capstone

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, "tools/il2cpp"))
from codegen import PE64  # noqa: E402

OUT = os.path.join(ROOT, "research/dumps/update")
SOURCES = ["renderer/src", "coop/src", "engine/src", "tools/assets"]
CITE = re.compile(r"([A-Z][A-Za-z0-9_]*)\.([A-Za-z_][A-Za-z0-9_]*)[^@\n]{0,60}@0x18[0-9a-fA-F]{7}")


def citations():
    """{(Type, Method): ["file:line", ...]} of every cited game method."""
    out = collections.defaultdict(list)
    for d in SOURCES:
        for dp, _, files in os.walk(os.path.join(ROOT, d)):
            for fn in files:
                if not fn.endswith((".rs", ".py")):
                    continue
                p = os.path.join(dp, fn)
                for k, line in enumerate(open(p, encoding="utf-8", errors="ignore"), 1):
                    for m in CITE.finditer(line):
                        out[(m.group(1), m.group(2))].append(f"{os.path.relpath(p, ROOT)}:{k}".replace(os.sep, "/"))
    return out


def methods(game, version, path=None):
    path = path or os.path.join(OUT, f"methods-{version}.jsonl")
    if not os.path.exists(path):
        os.makedirs(OUT, exist_ok=True)
        subprocess.check_call([sys.executable, "-I", os.path.join(ROOT, "tools/il2cpp/il2cpp_meta.py"),
                               os.path.join(game, "BloonsTD6_Data/il2cpp_data/Metadata/global-metadata.dat"),
                               os.path.join(game, "GameAssembly.dll"), path, "*"])
    return [json.loads(line) for line in open(path, encoding="utf-8")]


def short(type_name):
    """A type's own name: no namespace, nested types (Outer/Inner) by the inner name."""
    return re.split(r"[./+]", type_name)[-1]


def normalise(pe, md, va, names):
    off = pe.rva_to_off(va - pe.base)
    code = pe.d[off:off + 0x4000]
    out, seen_ret = [], False
    for ins in md.disasm(code, va):
        if ins.mnemonic == "int3" and seen_ret:
            break
        seen_ret = ins.mnemonic in ("ret", "jmp") or seen_ret and ins.mnemonic == "int3"
        ops = ins.op_str
        if ins.mnemonic.startswith("j") or ins.mnemonic == "call":
            try:
                t = int(ops, 16)
                ops = f"+{t - va:x}" if 0 <= t - va < 0x4000 and ins.mnemonic != "call" else names.get(t, "?")
            except ValueError:
                pass
        ops = re.sub(r"rip \+ 0x[0-9a-f]+", "rip+X", ops)
        ops = re.sub(r"0x1[0-9a-f]{8,}", "A", ops)
        out.append(f"{ins.mnemonic} {ops}".strip())
        if len(out) > 3000:
            break
    return out


def snapshot(game, name, dll=None, methods_path=None):
    if name is None:
        gv = os.path.join(ROOT, "local_extracted/game_version.json")
        name = json.load(open(gv))["version"] if os.path.exists(gv) else "current"
    ms = methods(game, name, methods_path)
    # (Identical functions are folded: an address many methods share names none of them; "~".)
    names = {}
    for m in ms:
        if m.get("va"):
            va = int(m["va"], 16)
            names[va] = "~" if va in names else f"{short(m['type'])}.{m['name']}"
    by = collections.defaultdict(list)
    for m in ms:
        if m.get("va"):
            by[(short(m["type"]), m["name"])].append(int(m["va"], 16))
    pe = PE64(dll or os.path.join(game, "GameAssembly.dll"))
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    snap, missing = {}, []
    for (t, mname), where in sorted(citations().items()):
        # (Properties are cited by their name, constructors as "ctor"; plain fields have no code.)
        vas = sorted(set(by.get((t, mname), []) or by.get((t, "get_" + mname[:1].upper() + mname[1:]), [])
                         or by.get((t, "." + mname), [])))
        if not vas:
            missing.append(f"{t}.{mname}")
            continue
        bodies = [normalise(pe, md, va, names) for va in vas]
        snap[f"{t}.{mname}"] = {"vas": [hex(v) for v in vas], "cited": where,
                                 "hash": hashlib.sha1("\n".join("\n".join(b) for b in bodies).encode()).hexdigest(),
                                 "body": bodies}
    path = os.path.join(OUT, f"code-{name}.json")
    os.makedirs(OUT, exist_ok=True)
    json.dump({"version": name, "methods": snap, "not_found": missing}, open(path, "w"))
    print(f"{len(snap)} cited methods snapshotted ({len(missing)} cited names not found as methods) -> {path}")


REG = re.compile(r"\b([re]?[abcd]x|[abcd][lh]|[re]?[sd]il?|[re]?[sb]pl?|r\d+[dwb]?|xmm\d+|ymm\d+)\b")


def shape(body):
    """Without registers and memory displacements: a new field before others shifts every offset
    (58.0: +8 on most models) and register choice moves with any edit nearby."""
    out = []
    for ins in body:
        ins = re.sub(r"\[[^\]]*\]", "M", ins)
        out.append(REG.sub("R", ins))
    return out


def calls(body):
    return [i[5:] for i in body if i.startswith("call ") and "." in i[5:]]


def compare(x, y):
    """(kind, similarity, detail): SAME / CALLS (called methods differ: logic changed) / SHAPE."""
    import difflib
    if [shape(b) for b in x] == [shape(b) for b in y]:
        return "SAME", 1.0, ""
    cx = sorted(c for b in x for c in calls(b) if c != "?")
    cy = sorted(c for b in y for c in calls(b) if c != "?")
    sx, sy = [i for b in x for i in shape(b)], [i for b in y for i in shape(b)]
    ratio = difflib.SequenceMatcher(None, sx, sy, autojunk=False).ratio()
    if cx != cy:
        gone = sorted((collections.Counter(cx) - collections.Counter(cy)).elements())
        new = sorted((collections.Counter(cy) - collections.Counter(cx)).elements())
        return "CALLS", ratio, f"calls no longer: {gone[:6]} / now also: {new[:6]}"
    return "SHAPE", ratio, f"{len(sx)} -> {len(sy)} instructions"


def diff(old_name, new_name, show_all):
    a = json.load(open(os.path.join(OUT, f"code-{old_name}.json")))["methods"]
    b = json.load(open(os.path.join(OUT, f"code-{new_name}.json")))["methods"]
    rows, cnt = [], collections.Counter()
    for k in sorted(set(a) | set(b)):
        if k not in b:
            kind, ratio, det = "GONE", 0.0, ""
        elif k not in a:
            kind, ratio, det = "NEW", 0.0, ""
        else:
            kind, ratio, det = compare(a[k]["body"], b[k]["body"])
        # (A shape this close is a compiler re-arrangement far more often than new logic.)
        if kind == "SHAPE" and ratio >= 0.97:
            kind = "MINOR"
        cnt[kind] += 1
        rows.append((kind, ratio, k, det, (b.get(k) or a[k])["cited"]))
    order = {"GONE": 0, "CALLS": 1, "SHAPE": 2, "NEW": 3, "MINOR": 4, "SAME": 5}
    for kind, ratio, k, det, cited in sorted(rows, key=lambda r: (order[r[0]], r[1])):
        if kind in ("SAME", "MINOR") and not show_all:
            continue
        print(f"{kind:6} {ratio:4.2f} {k}  {det}")
        print(f"            cited {len(cited)}x: {', '.join(cited[:4])}{' ...' if len(cited) > 4 else ''}")
    print(dict(cnt))
    print("GONE: renamed or removed, re-find it. CALLS: the method calls different code now, re-read it.")
    print("SHAPE (similarity < 0.97): re-read. MINOR / SAME: compiler noise or nothing (--all lists them).")


def main():
    opt = {k: sys.argv[sys.argv.index(k) + 1] for k in ("--dll", "--methods") if k in sys.argv}
    pos = [a for i, a in enumerate(sys.argv) if not a.startswith("--") and sys.argv[i - 1] not in opt]
    if pos[1] == "snapshot":
        snapshot(pos[2], pos[3] if len(pos) > 3 else None, opt.get("--dll"), opt.get("--methods"))
    else:
        diff(sys.argv[2], sys.argv[3], "--all" in sys.argv)


if __name__ == "__main__":
    main()
