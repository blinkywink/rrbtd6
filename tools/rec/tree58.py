#!/usr/bin/env python3
"""A side tree for replaying recordings against a different game.json (e.g. the 58.0 export)
without touching local_extracted (other runs compare against it at the same time).

  python tools/rec/tree58.py sync <tree> <game.json>   # code copied, local_extracted hard-linked
  python tools/rec/tree58.py run <tree> <rec> [<rec>..] # first differences, one line per recording

`sync` copies the workspace code (engine, renderer, coop, ..., vendor) into <tree> and builds
<tree>/local_extracted from hard links to the repo's own local_extracted (maps, data, game, ...)
except game/game.json, which is copied from <game.json>. `run` builds renderer's compare test
there (CARGO_TARGET_DIR=target/check-lite, shared dependencies) and prints the first state /
bloon / position difference rt of each recording (paths relative to research/dumps/recordings,
e.g. pending/sky/sky_000, `--set <name>..` for the 58.0 recordings of pending/<name>, or
`--root [prefix..]` for the 58.0 ones in the recordings folder itself); RRBTD6_JOBS (default 6) at a time.
"""
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CODE = ["Cargo.toml", "Cargo.lock", "BTD6_VERSION", "VERSION", "engine", "renderer", "coop", "tests", "benchmarks",
        "launcher", "vendor", "assets", "specs", "web", "mods"]
LINK_DIRS = ["maps", "data", "game", "decoded", "text", "models", "effects", "bloon_displays", "display_plans",
             "game_model", "sprites", "ui", "fonts"]
SKIP = {"target", ".git", "__pycache__"}
NEW_AFTER = time.mktime((2026, 12, 1, 0, 0, 0, 0, 0, -1))


def link_tree(src, dst):
    for d, dirs, files in os.walk(src):
        dirs[:] = [x for x in dirs if x not in SKIP]
        rel = os.path.relpath(d, src)
        out = Path(dst) / rel
        out.mkdir(parents=True, exist_ok=True)
        for f in files:
            t = out / f
            if t.exists():
                continue
            try:
                os.link(Path(d) / f, t)
            except OSError:
                shutil.copy2(Path(d) / f, t)


def sync(tree, game_json):
    tree = Path(tree)
    tree.mkdir(parents=True, exist_ok=True)
    for name in CODE:
        s = ROOT / name
        if not s.exists():
            continue
        if s.is_dir():
            shutil.copytree(s, tree / name, dirs_exist_ok=True, ignore=shutil.ignore_patterns(*SKIP))
        else:
            shutil.copy2(s, tree / name)
    le = tree / "local_extracted"
    for d in LINK_DIRS:
        if (ROOT / "local_extracted" / d).is_dir():
            link_tree(ROOT / "local_extracted" / d, le / d)
    for f in (ROOT / "local_extracted").iterdir():
        if f.is_file() and not (le / f.name).exists():
            try:
                os.link(f, le / f.name)
            except OSError:
                shutil.copy2(f, le / f.name)
    g = le / "game" / "game.json"
    if g.exists():
        g.unlink()  # a hard link to the repo's file: never write through it
    shutil.copy2(game_json, g)
    print("synced", tree)


def first(tree, rec):
    p = rec if rec.endswith(".rec") else rec + ".rec"
    rec_path = (ROOT / "research/dumps/recordings" / p).as_posix()
    env = dict(os.environ, RRBTD6_REC=rec_path, RUST_MIN_STACK="268435456",
               CARGO_PROFILE_RELEASE_DEBUG="0", CARGO_PROFILE_RELEASE_CODEGEN_UNITS="16",
               CARGO_TARGET_DIR=str(ROOT / "target/check-lite"))
    out = subprocess.run(["cargo", "test", "-j", "2", "-p", "btd6-game", "--release", "compare_recording", "--",
                          "--ignored", "--nocapture"], cwd=Path(tree) / "renderer", env=env,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True).stdout
    if re.search(r"^MATCH", out, re.M):
        return "MATCH"
    rts = []
    for key in ("state", "bloon", "position"):
        m = re.search(r"first %s difference[^\n]*? at roundTime (\d+)" % key, out)
        if m:
            rts.append("%s@%s" % (key, m.group(1)))
    st = re.search(r"first state difference[^:]*: ([^\n]{0,90})", out)
    if not rts:
        return "NO RESULT " + out.strip().splitlines()[-1][:100] if out.strip() else "NO RESULT"
    return " ".join(rts) + ("  | " + st.group(1) if st else "")


def main():
    cmd = sys.argv[1]
    if cmd == "sync":
        sync(sys.argv[2], sys.argv[3])
        return
    tree, args = sys.argv[2], sys.argv[3:]
    recs = []
    if args and args[0] == "--root":  # root recordings (58.0 ones), optionally with name prefixes
        for f in sorted((ROOT / "research/dumps/recordings").glob("*.rec")):
            if f.stat().st_mtime >= NEW_AFTER and (len(args) == 1 or any(f.stem.startswith(a) for a in args[1:])):
                recs.append(f.stem)
    elif args and args[0] == "--set":
        for s in args[1:]:
            for f in sorted((ROOT / "research/dumps/recordings/pending" / s).glob("*.rec")):
                if f.stat().st_mtime >= NEW_AFTER:
                    recs.append("pending/%s/%s" % (s, f.stem))
    else:
        recs = args
    if not os.environ.get("RRBTD6_MK"):  # Monkey Knowledge recordings need game/mk/*.json of the same build
        recs = [r for r in recs if "_mk" not in r.split("/")[-1] and "mk_" not in r]
    from concurrent.futures import ThreadPoolExecutor
    out = open(os.environ["RRBTD6_OUT"], "w") if os.environ.get("RRBTD6_OUT") else None  # DIFF lines also go here
    n = 0
    with ThreadPoolExecutor(int(os.environ.get("RRBTD6_JOBS", "6"))) as ex:
        for r, res in zip(recs, ex.map(lambda r: first(tree, r), recs)):
            n += res == "MATCH"
            if res != "MATCH":
                print("%-40s %s" % (r, res), flush=True)
                if out:
                    out.write("%-40s %s\n" % (r, res))
                    out.flush()
    print("%d of %d match" % (n, len(recs)))


main()
