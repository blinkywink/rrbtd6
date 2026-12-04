"""Send new recordings to the Mac, replay them there, and keep website/regression_last.txt current.

    python -I tools/rec/auto_regress.py            one cycle (sync, replay, collect, update the site file)
    python -I tools/rec/auto_regress.py --loop 20  repeat every 20 minutes
    python -I tools/rec/auto_regress.py --install  a scheduled task that runs one cycle every 20 minutes
    python -I tools/rec/auto_regress.py --uninstall
    options: --publish   also run tools/publish.sh when the results changed and the last publish is
                         6+ hours old (the site's progress section is rebuilt by publish.sh)
             --full      replay every recording again (after a sim change); default: only new ones
             --no-code   don't send the committed code (use what is already on the Mac)

Flow: (1) the committed code (git archive HEAD) goes to the Mac tree ~/rrbtd6-58 when HEAD changed;
(2) the recordings the Mac lacks (or that differ in size) are sent with tar over ssh, nothing else;
(3) tools/rec/rec_runner.sh runs there (nohup) and keeps website/rec_results.tsv, one result per
recording; (4) this script pulls that file and rewrites the "== <set>: m/n match" line of every set
whose recordings all have a result, merging into website/regression_last.txt like compare.sh does.
Sets: pending/<set>/*.rec -> <set>; top-level dart_* / boomerang_* -> dart / boomerang; every other
top-level recording and pending/update58 -> update58 (new 58.0 scenarios not sorted into a set yet).
Never touches the recordings on the PC. State: %TEMP%\\auto_regress\\ (log: auto_regress.log).
"""
import argparse
import os
import re
import subprocess
import sys
import tempfile
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
REC = os.path.join(ROOT, "research", "dumps", "recordings")
SITE = os.path.join(ROOT, "website", "regression_last.txt")
STATE = os.path.join(tempfile.gettempdir(), "auto_regress")
LOG = os.path.join(STATE, "auto_regress.log")
MAC = "evan@10.1.10.221"
KEY = os.path.expanduser("~/.ssh/verity_mac")
MROOT = "~/rrbtd6-58"
BASH = r"C:\Program Files\Git\bin\bash.exe"
SKIP = re.compile(r"_fx|fxp|rot3d|hand_lvl|menu_")
TASK = "RustTD6 auto regress"


def say(msg):
    os.makedirs(STATE, exist_ok=True)
    line = time.strftime("%m-%d %H:%M ") + msg
    print(line, flush=True)
    with open(LOG, "a", encoding="utf-8") as f:
        f.write(line + "\n")


def ssh(cmd, **kw):
    return subprocess.run(["ssh", "-i", KEY, "-o", "BatchMode=yes", "-o", "ConnectTimeout=15", MAC, cmd],
                          capture_output=True, text=True, **kw)


def sh_pipe(cmd):
    """Run a bash pipeline (tar over ssh) and return its exit code."""
    return subprocess.run([BASH, "-c", cmd]).returncode


def set_of(rel):
    """The compare set of a recording path relative to the recordings folder (None: not compared)."""
    base = os.path.basename(rel)
    if SKIP.search(base) or base.endswith(".partial.rec") or not base.endswith(".rec"):
        return None
    parts = rel.replace("\\", "/").split("/")
    if len(parts) == 1:
        m = re.match(r"(dart|boomerang)_", base)
        return m.group(1) if m else "update58"
    if parts[0] == "pending" and len(parts) == 3:
        return parts[1]
    return None


def local_manifest():
    out = {}
    for dp, dn, fn in os.walk(REC):
        rel_dir = os.path.relpath(dp, REC).replace("\\", "/")
        if rel_dir == ".":
            rel_dir = ""
        elif not (rel_dir == "pending" or (rel_dir.startswith("pending/") and rel_dir.count("/") == 1)):
            dn[:] = []
            continue
        for f in fn:
            rel = (rel_dir + "/" + f) if rel_dir else f
            if set_of(rel):
                out[rel] = os.path.getsize(os.path.join(dp, f))
    return out


def mac_manifest():
    r = ssh(f"cd {MROOT}/research/dumps/recordings 2>/dev/null && find . -maxdepth 3 -name '*.rec' "
            f"-exec stat -f '%N\t%z' {{}} +", timeout=300)
    out = {}
    for line in r.stdout.splitlines():
        if "\t" in line:
            p, s = line.split("\t")
            out[p[2:] if p.startswith("./") else p] = int(s)
    return out


def sync_code():
    head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    stamp = os.path.join(STATE, "code_head.txt")
    if os.path.exists(stamp) and open(stamp).read().strip() == head:
        return
    say(f"sending the committed code ({head[:8]}) to the Mac")
    rc = sh_pipe(f"cd '{ROOT}' && git archive HEAD | ssh -i '{KEY}' -o BatchMode=yes {MAC} "
                 f"'mkdir -p {MROOT} && cd {MROOT} && tar -xf -'")
    if rc == 0:
        open(stamp, "w").write(head)
    else:
        say(f"code send failed ({rc})")


def sync_recordings(local, remote):
    missing = [r for r, s in local.items() if remote.get(r) != s]
    if not missing:
        return 0
    lst = os.path.join(STATE, "send.txt")
    with open(lst, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(missing) + "\n")
    # in pieces of ~400 files so one failure doesn't lose a long transfer
    sent = 0
    for i in range(0, len(missing), 400):
        part = os.path.join(STATE, "send_part.txt")
        with open(part, "w", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(missing[i:i + 400]) + "\n")
        cp = part.replace("\\", "/")
        rc = sh_pipe(f"cd '{REC}' && tar -cf - -T '{cp}' | ssh -i '{KEY}' -o BatchMode=yes {MAC} "
                     f"'mkdir -p {MROOT}/research/dumps/recordings && cd {MROOT}/research/dumps/recordings && tar -xf -'")
        if rc != 0:
            say(f"recording send failed at {i} ({rc})")
            break
        sent += len(missing[i:i + 400])
    return sent


def runner_running():
    r = ssh(f"cat {MROOT}/website/.rec_runner.lock/pid 2>/dev/null && kill -0 $(cat {MROOT}/website/.rec_runner.lock/pid) 2>/dev/null && echo up")
    return r.stdout.strip().endswith("up")


def start_runner(local, remote_all, full):
    man = os.path.join(STATE, "manifest.tsv")
    mac_only = {r: s for r, s in remote_all.items() if r.startswith("pending/update58/") and r not in local and set_of(r)}
    with open(man, "w", encoding="utf-8", newline="\n") as f:
        for r, s in sorted({**local, **mac_only}.items()):
            f.write(f"{r}\t{s}\n")
    cp = man.replace("\\", "/")
    rc = sh_pipe(f"cat '{cp}' | ssh -i '{KEY}' -o BatchMode=yes {MAC} 'cat > {MROOT}/website/rec_manifest.tsv'")
    if rc != 0:
        say("manifest send failed")
        return
    env = "RERUN_ALL=1 " if full else ""
    ssh(f"cd {MROOT} && {env}nohup bash tools/rec/rec_runner.sh website/rec_manifest.tsv >> website/rec_runner.log 2>&1 &")
    say("rec_runner started on the Mac")


def collect():
    r = ssh(f"cat {MROOT}/website/rec_results.tsv 2>/dev/null")
    res = {}
    for line in r.stdout.splitlines():
        p = line.split("\t")
        if len(p) == 3:
            res[p[0]] = (int(p[1] or 0), p[2])
    return res


def update_site(local, remote_all, res):
    members = {}
    for r, s in local.items():
        members.setdefault(set_of(r), []).append((r, s))
    for r, s in remote_all.items():
        if r.startswith("pending/update58/") and r not in local and set_of(r):
            members.setdefault("update58", []).append((r, s))
    lines = {}
    for name, recs in members.items():
        got = [(r, s) for r, s in recs if r in res and res[r][0] == s]
        if len(got) < len(recs):
            continue                      # not every recording has a result yet: keep the old line
        none = sum(1 for r, _ in recs if res[r][1] == "NONE")
        if none == len(recs):
            continue                      # nothing ran (build / data problem): don't publish zeros
        m = sum(1 for r, _ in recs if res[r][1] == "MATCH")
        lines[name] = f"== {name}: {m}/{len(recs)} match"
    if not lines:
        return False
    old = open(SITE, encoding="utf-8").read().splitlines() if os.path.exists(SITE) else []
    keep = [l for l in old if not any(l.startswith(f"== {n}: ") for n in lines)]
    new = sorted(keep + list(lines.values()))
    text = "\n".join(new) + "\n"
    if os.path.exists(SITE) and open(SITE, encoding="utf-8").read() == text:
        return False
    open(SITE, "w", encoding="utf-8", newline="\n").write(text)
    say(f"regression_last.txt: {len(lines)} sets updated")
    return True


def maybe_publish():
    stamp = os.path.join(STATE, "last_publish.txt")
    last = float(open(stamp).read()) if os.path.exists(stamp) else 0
    if time.time() - last < 6 * 3600:
        return
    rc = subprocess.run([BASH, "-c", f"cd '{ROOT}' && sh tools/publish.sh 'Website: progress update (auto regression)'"]).returncode
    say(f"publish.sh exit {rc}")
    if rc == 0:
        open(stamp, "w").write(str(time.time()))


def cycle(args):
    lock = os.path.join(STATE, "lock")
    os.makedirs(STATE, exist_ok=True)
    if os.path.exists(lock) and time.time() - os.path.getmtime(lock) < 3 * 3600:
        say("another cycle is running")
        return
    open(lock, "w").write(str(os.getpid()))
    try:
        if ssh("echo ok", timeout=30).stdout.strip() != "ok":
            say("the Mac is not reachable")
            return
        if not args.no_code:
            sync_code()
        local = local_manifest()
        remote = mac_manifest()
        n = sync_recordings(local, remote)
        say(f"{len(local)} recordings here, {n} sent")
        if n:
            remote = mac_manifest()
        if not runner_running():
            start_runner(local, remote, args.full)
            time.sleep(5)
        # while the Mac works: pull its results every few minutes so the site file follows along
        changed = False
        waited = 0
        while True:
            changed = update_site(local, remote, collect()) or changed
            if not runner_running() or waited > 150 * 60:
                break
            time.sleep(300)
            waited += 300
        changed = update_site(local, remote, collect()) or changed
        if changed and args.publish:
            maybe_publish()
    finally:
        try:
            os.remove(lock)
        except OSError:
            pass


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--loop", type=int, default=0)
    ap.add_argument("--publish", action="store_true")
    ap.add_argument("--full", action="store_true")
    ap.add_argument("--no-code", action="store_true")
    ap.add_argument("--install", action="store_true")
    ap.add_argument("--uninstall", action="store_true")
    args = ap.parse_args()
    if args.install:
        py = sys.executable
        tr = f'"{py}" -I "{os.path.abspath(__file__)}" --publish'
        subprocess.run(["schtasks", "/Create", "/F", "/TN", TASK, "/SC", "MINUTE", "/MO", "20", "/TR", tr])
        return
    if args.uninstall:
        subprocess.run(["schtasks", "/Delete", "/F", "/TN", TASK])
        return
    while True:
        try:
            cycle(args)
        except Exception as e:  # keep a long loop alive
            say(f"error: {e!r}")
        if not args.loop:
            break
        time.sleep(args.loop * 60)


if __name__ == "__main__":
    main()
