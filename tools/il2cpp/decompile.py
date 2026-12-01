"""Decompile IL2CPP methods with Ghidra (headless) to C.

    python -I tools/il2cpp/decompile.py <Type::Method | 0xVA> [...]

Addresses come from the installed build (tools/il2cpp/live_methods.py). `Type` may be a suffix ("Weapons.Weapon::Process"); every overload matches. Output goes to
research/dumps/decomp/<Type>/<Method>@<va>.c. Lines that use the method's `this` (param_1) get
a trailing comment naming the fields at the offsets they touch (from field_offsets.json).

The first run imports GameAssembly.dll into a Ghidra project under tools/external/ghidra_proj
(no auto-analysis; a few minutes) and labels every known method address; later runs reuse it.
"""
import glob
import json
import os
import re
import shutil
import subprocess
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.dirname(__file__))
from codegen import game_dir  # noqa: E402
GAME = os.path.join(game_dir(), "GameAssembly.dll")
EXT = os.path.join(ROOT, "tools", "external")
PROJ = os.path.join(EXT, "ghidra_proj")
OUT = os.path.join(ROOT, "research", "dumps", "decomp")
TMP = os.path.join(EXT, "ghidra_tmp")


def headless():
    found = sorted(glob.glob(os.path.join(EXT, "ghidra", "ghidra_*", "support", "analyzeHeadless.bat")))
    if not found:
        raise SystemExit("Ghidra not found under tools/external/ghidra")
    # RRBTD6_GHIDRA picks a version by substring (e.g. 12.2: the one that takes the bundled JDK 25).
    want = os.environ.get("RRBTD6_GHIDRA")
    pick = [f for f in found if want and want in f]
    # (Default: the newest; the project is saved by the newest one used, and an older Ghidra
    # refuses it: "created with a newer version of Ghidra", every function then "missing".)
    return (pick or found)[-1]


def same_build():
    """The method map and Ghidra project are for one GameAssembly.dll (its size and mtime in
    ghidra_tmp/build.txt). Another install's (Epic vs Steam builds differ in every address): the
    old ones move aside to <name>_<stamp> and are rebuilt for this one."""
    st = os.stat(GAME)
    stamp = f"{st.st_size}_{int(st.st_mtime)}"
    path = os.path.join(TMP, "build.txt")
    old = open(path).read().strip() if os.path.exists(path) else None
    if old == stamp:
        return
    if old is not None or os.path.exists(os.path.join(TMP, "methods_live.tsv")):
        tag = old or "unstamped"
        for d in (TMP, PROJ):
            if os.path.exists(d):
                os.replace(d, f"{d}_{tag}")
        print(f"decompile: GameAssembly.dll changed ({tag} -> {stamp}); rebuilding the method map and project", flush=True)
    os.makedirs(TMP, exist_ok=True)
    open(path, "w").write(stamp + "\n")


def methods():
    """(va, type, method) for the installed build (live_methods.py; built on first use)."""
    same_build()
    live = os.path.join(TMP, "methods_live.tsv")
    if not os.path.exists(live):
        subprocess.run([sys.executable, "-X", "utf8", "-I", os.path.join(ROOT, "tools", "il2cpp", "live_methods.py"), live], check=True)
    rows = []
    for line in open(live, encoding="utf-8"):
        va, _img, t, m, *_ = line.rstrip("\n").split("\t")
        rows.append((int(va, 16), t, m))
    return rows


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    rows = methods()
    want = []  # (va, type, method)
    for a in args:
        if a.lower().startswith("0x"):
            va = int(a, 16)
            hit = next((r for r in rows if r[0] == va), (va, "unknown", a))
            want.append(hit)
        else:
            t, m = a.rsplit("::", 1)
            hits = [r for r in rows if (r[1] == t or r[1].endswith("." + t)) and r[2] == m]
            if not hits:
                raise SystemExit(f"no method {a}")
            want += hits
    os.makedirs(TMP, exist_ok=True)
    vas = os.path.join(TMP, "vas.txt")
    open(vas, "w").write("\n".join(f"{va:x}" for va, _, _ in want) + "\n")
    names = os.path.join(TMP, "names.txt")
    if not os.path.exists(names):
        with open(names, "w", encoding="utf-8") as f:
            seen = set()
            for va, t, m in rows:
                if va not in seen:
                    seen.add(va)
                    f.write(f"{va:x}\t{t.split('.')[-1]}::{m}\n")
    raw = os.path.join(TMP, "out")
    os.makedirs(PROJ, exist_ok=True)
    exists = os.path.exists(os.path.join(PROJ, "btd6.gpr"))
    cmd = [headless(), PROJ, "btd6"]
    src = GAME
    if not exists and "(" in GAME:
        # analyzeHeadless.bat breaks on parentheses in an argument ("Program Files (x86)").
        src = os.path.join(TMP, "GameAssembly.dll")
        shutil.copyfile(GAME, src)
    cmd += (["-process", "GameAssembly.dll"] if exists else ["-import", src]) + ["-noanalysis"]
    cmd += ["-scriptPath", os.path.join(ROOT, "tools", "il2cpp", "ghidra"),
            "-postScript", "DecompileVAs.java", vas, names, raw]
    # Ghidra 12 needs JDK 25+: RRBTD6_JDK, else a JetBrains IDE's bundled JBR.
    env = dict(os.environ)
    jdk = os.environ.get("RRBTD6_JDK") or next(iter(sorted(glob.glob(r"C:\Program Files\JetBrains\*\jbr"), reverse=True)), None)
    if jdk:
        env["JAVA_HOME"] = jdk
        env["PATH"] = os.path.join(jdk, "bin") + os.pathsep + env.get("PATH", "")
    r = subprocess.run(cmd, capture_output=True, text=True, env=env, stdin=subprocess.DEVNULL)
    if r.returncode != 0:
        print(r.stdout[-3000:], r.stderr[-3000:])
        raise SystemExit("ghidra failed")
    offsets = json.load(open(os.path.join(ROOT, "research", "dumps", "field_offsets.json")))
    for va, t, m in want:
        src = os.path.join(raw, f"{va:x}.c")
        if not os.path.exists(src):
            print("missing", hex(va), t, m)
            # (Ghidra's own log says why: "no function at", a script error, a locked project.)
            print("\n".join(l for l in r.stdout.splitlines() if "no function" in l or "ERROR" in l or "Exception" in l or "lock" in l.lower())[-3000:])
            continue
        c = open(src, encoding="utf-8").read()
        fields = {o: n for n, o in offsets.get(t, [])}
        if fields:
            lines = []
            for line in c.splitlines():
                if "param_1" in line:
                    hits = [fields[int(h, 16)] for h in re.findall(r"param_1\s*\+\s*0x([0-9a-f]+)", line) if int(h, 16) in fields]
                    if hits:
                        line += "   // " + ", ".join(hits)
                lines.append(line)
            c = "\n".join(lines) + "\n"
        d = os.path.join(OUT, re.sub(r"[<>:|?*]", "_", t.split(".")[-1]))
        os.makedirs(d, exist_ok=True)
        dst = os.path.join(d, f"{m}@{va:x}.c".replace("<", "_").replace(">", "_").replace("|", "_"))
        open(dst, "w", encoding="utf-8").write(f"// {t}::{m} @ {va:#x}\n" + c)
        print(dst)


if __name__ == "__main__":
    main()
